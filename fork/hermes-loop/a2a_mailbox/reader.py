"""
A2A mailbox reader — read, filter, and expire messages.

The reader scans a seat's JSONL mailbox file and returns messages
that match the requested filters. Expired messages (past TTL) are
skipped. An optional purge removes expired messages from the file.
"""

from __future__ import annotations
import fcntl
import json
import time
from pathlib import Path
from typing import Optional

from .message import A2AMessage


def read_mailbox(
    seat: str,
    mailbox_dir: str | Path,
    *,
    unread_only: bool = False,
    since: Optional[float] = None,
    from_seat: Optional[str] = None,
    subject_contains: Optional[str] = None,
    limit: int = 50,
    purge_expired: bool = True,
    mark_read: bool = True,
) -> dict:
    """
    Read messages from a seat's mailbox.

    Returns a dict with messages (list of dicts), count, and metadata.
    """
    mailbox_dir = Path(mailbox_dir)
    mailbox_file = mailbox_dir / f"{seat}.jsonl"
    read_tracking_file = mailbox_dir / f".{seat}.read"

    if not mailbox_file.exists():
        return {"messages": [], "count": 0, "mailbox": str(mailbox_file)}

    read_ids: set[str] = set()
    if read_tracking_file.exists():
        read_ids = set(read_tracking_file.read_text().strip().split("\n"))
        read_ids.discard("")

    now = time.time()
    messages: list[A2AMessage] = []
    kept_lines: list[str] = []
    expired_count = 0

    with open(mailbox_file, "r") as f:
        fcntl.flock(f.fileno(), fcntl.LOCK_SH)
        try:
            raw_lines = f.readlines()
        finally:
            fcntl.flock(f.fileno(), fcntl.LOCK_UN)

    for line in raw_lines:
        line = line.strip()
        if not line:
            continue
        try:
            msg = A2AMessage.from_json(line)
        except (json.JSONDecodeError, KeyError):
            kept_lines.append(line)
            continue

        age = now - msg.timestamp
        if msg.pacing.ttl_seconds > 0 and age > msg.pacing.ttl_seconds:
            expired_count += 1
            continue

        kept_lines.append(line)

        if unread_only and msg.id in read_ids:
            continue
        if since and msg.timestamp < since:
            continue
        if from_seat and msg.from_seat != from_seat:
            continue
        if subject_contains and subject_contains.lower() not in msg.subject.lower():
            continue

        messages.append(msg)
        if len(messages) >= limit:
            break

    if purge_expired and expired_count > 0:
        with open(mailbox_file, "w") as f:
            fcntl.flock(f.fileno(), fcntl.LOCK_EX)
            try:
                f.write("\n".join(kept_lines) + "\n" if kept_lines else "")
            finally:
                fcntl.flock(f.fileno(), fcntl.LOCK_UN)

    if mark_read and messages:
        new_read_ids = read_ids | {m.id for m in messages}
        read_tracking_file.write_text("\n".join(sorted(new_read_ids)) + "\n")

    return {
        "messages": [json.loads(m.to_json()) for m in messages],
        "count": len(messages),
        "expired_purged": expired_count,
        "mailbox": str(mailbox_file),
    }


def peek_mailbox(
    seat: str,
    mailbox_dir: str | Path,
) -> dict:
    """Quick count of pending messages without reading them."""
    mailbox_dir = Path(mailbox_dir)
    mailbox_file = mailbox_dir / f"{seat}.jsonl"

    if not mailbox_file.exists():
        return {"seat": seat, "pending": 0}

    now = time.time()
    pending = 0
    with open(mailbox_file, "r") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                msg = A2AMessage.from_json(line)
                age = now - msg.timestamp
                if msg.pacing.ttl_seconds <= 0 or age <= msg.pacing.ttl_seconds:
                    pending += 1
            except (json.JSONDecodeError, KeyError):
                continue

    return {"seat": seat, "pending": pending}
