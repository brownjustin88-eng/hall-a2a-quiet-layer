"""
A2A mailbox deposit — append-only JSONL storage.

Each mailbox is a JSONL file named by the recipient seat.
Messages are appended atomically (one line per message).
Loop guard checks prevent runaway ping-pong exchanges.
"""

from __future__ import annotations
import fcntl
import json
import os
import time
from pathlib import Path
from typing import Optional

from .message import A2AMessage


def deposit_message(
    msg: A2AMessage,
    mailbox_dir: str | Path,
    *,
    enforce_loop_guard: bool = True,
) -> dict:
    """
    Deposit a message into the recipient's mailbox.

    Returns a receipt dict with id, timestamp, mailbox_path, and any warnings.
    Raises ValueError on validation failure or loop guard violation.
    """
    errors = msg.validate()
    if errors:
        raise ValueError(f"invalid message: {'; '.join(errors)}")

    mailbox_dir = Path(mailbox_dir)
    mailbox_dir.mkdir(parents=True, exist_ok=True)

    if enforce_loop_guard and msg.loop_guard.would_exceed_cap():
        raise ValueError(
            f"loop guard: exchange count {msg.loop_guard.prior_exchange_count} "
            f"exceeds cap {msg.loop_guard.exchange_cap} — "
            f"refusing to deposit (prevents runaway ping-pong)"
        )

    mailbox_file = mailbox_dir / f"{msg.to_seat}.jsonl"
    line = msg.to_json() + "\n"

    with open(mailbox_file, "a") as f:
        fcntl.flock(f.fileno(), fcntl.LOCK_EX)
        try:
            f.write(line)
        finally:
            fcntl.flock(f.fileno(), fcntl.LOCK_UN)

    receipt = {
        "status": "deposited",
        "id": msg.id,
        "timestamp": msg.timestamp,
        "from_seat": msg.from_seat,
        "to_seat": msg.to_seat,
        "mailbox_path": str(mailbox_file),
    }

    warnings = []
    if msg.pacing.ttl_seconds < 60:
        warnings.append("very short TTL — message may expire before delivery")
    if msg.loop_guard.prior_exchange_count > 2:
        warnings.append(
            f"exchange count {msg.loop_guard.prior_exchange_count} is high — "
            f"approaching cap of {msg.loop_guard.exchange_cap}"
        )
    if warnings:
        receipt["warnings"] = warnings

    return receipt
