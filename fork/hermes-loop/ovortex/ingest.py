"""
Ingest functions for O-Vortex topic instance.

Handles Hall lines, A2A exchanges, and perception facts.
"""

from __future__ import annotations
import json
import uuid
from datetime import datetime, timezone
from typing import Optional


def ingest_hall_lines(
    conn,
    topic: str,
    lines: list[dict],
) -> int:
    """
    Ingest Hall room lines into the topic's hall_lines table.
    Each line: {seat, text, timestamp?}
    Returns count of lines ingested.
    """
    now = datetime.now(timezone.utc).isoformat()
    count = 0
    for line in lines:
        conn.execute(
            "INSERT INTO hall_lines (topic, seat, timestamp, text) VALUES (?, ?, ?, ?)",
            (
                topic,
                line["seat"],
                line.get("timestamp", now),
                line["text"],
            ),
        )
        count += 1
    conn.commit()
    return count


def ingest_a2a_exchange(
    conn,
    topic: str,
    exchange: dict,
) -> str:
    """
    Ingest an A2A exchange summary into the exchanges table.
    Returns the exchange_id.
    """
    exchange_id = exchange.get("id", uuid.uuid4().hex[:12])
    now = datetime.now(timezone.utc).isoformat()

    conn.execute(
        """INSERT OR REPLACE INTO exchanges
           (exchange_id, topic, from_seat, to_seat, timestamp,
            subject, content, a2a_message_id, body_type)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)""",
        (
            exchange_id,
            topic,
            exchange["from_seat"],
            exchange["to_seat"],
            exchange.get("timestamp", now),
            exchange.get("subject", ""),
            exchange.get("content", ""),
            exchange.get("a2a_message_id"),
            exchange.get("body_type", "message"),
        ),
    )
    conn.commit()
    return exchange_id


def ingest_perception_facts(
    facts_conn,
    topic: str,
    facts: list[dict],
    tick: int = 0,
) -> int:
    """
    Ingest perception facts from the eyes module into facts.db.
    Returns count of facts ingested.
    """
    now = datetime.now(timezone.utc).isoformat()
    count = 0
    for fact in facts:
        fact_id = fact.get("id", uuid.uuid4().hex[:12])
        pos = fact.get("position", [0, 0])
        facts_conn.execute(
            """INSERT OR REPLACE INTO perception_facts
               (fact_id, topic, tick, position_x, position_y, type,
                base_char, state_json, confidence, recorded_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                fact_id,
                topic,
                tick,
                pos[0] if len(pos) > 0 else 0,
                pos[1] if len(pos) > 1 else 0,
                fact.get("type", "unknown"),
                fact.get("base_char", ""),
                json.dumps(fact.get("state", {})),
                fact.get("confidence", 1.0),
                now,
            ),
        )
        count += 1
    facts_conn.commit()
    return count
