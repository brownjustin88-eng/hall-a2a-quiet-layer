"""
Decision record CRUD for the conscious decision list.
"""

from __future__ import annotations
import json
import uuid
from datetime import datetime, timezone
from typing import Optional


def record_decision(
    conn,
    topic: str,
    seat: str,
    what: str,
    why: str,
    *,
    source_lines: Optional[list[dict]] = None,
    a2a_exchange_ids: Optional[list[str]] = None,
    confidence: float = 1.0,
    supersedes: Optional[str] = None,
) -> str:
    """Record a new decision. Returns the decision_id."""
    decision_id = uuid.uuid4().hex[:12]
    now = datetime.now(timezone.utc).isoformat()

    if supersedes:
        conn.execute(
            "UPDATE decisions SET status = 'superseded' WHERE decision_id = ?",
            (supersedes,),
        )

    conn.execute(
        """INSERT INTO decisions
           (decision_id, topic, seat, decided_at, what, why,
            source_lines, a2a_exchange_ids, confidence, supersedes, status)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active')""",
        (
            decision_id,
            topic,
            seat,
            now,
            what,
            why,
            json.dumps(source_lines or []),
            json.dumps(a2a_exchange_ids or []),
            confidence,
            supersedes,
        ),
    )
    conn.commit()
    return decision_id


def query_decisions(
    conn,
    topic: str,
    *,
    seat: Optional[str] = None,
    status: str = "active",
    limit: int = 50,
) -> list[dict]:
    """Query decisions for a topic."""
    sql = "SELECT * FROM decisions WHERE topic = ?"
    params: list = [topic]

    if seat:
        sql += " AND seat = ?"
        params.append(seat)
    if status:
        sql += " AND status = ?"
        params.append(status)

    sql += " ORDER BY decided_at DESC LIMIT ?"
    params.append(limit)

    rows = conn.execute(sql, params).fetchall()
    return [_row_to_dict(r) for r in rows]


def get_decision(conn, decision_id: str) -> Optional[dict]:
    """Get a single decision by ID."""
    row = conn.execute(
        "SELECT * FROM decisions WHERE decision_id = ?", (decision_id,)
    ).fetchone()
    return _row_to_dict(row) if row else None


def withdraw_decision(conn, decision_id: str) -> bool:
    """Withdraw a decision."""
    cursor = conn.execute(
        "UPDATE decisions SET status = 'withdrawn' WHERE decision_id = ? AND status = 'active'",
        (decision_id,),
    )
    conn.commit()
    return cursor.rowcount > 0


def _row_to_dict(row) -> dict:
    d = dict(row)
    d["source_lines"] = json.loads(d["source_lines"])
    d["a2a_exchange_ids"] = json.loads(d["a2a_exchange_ids"])
    return d
