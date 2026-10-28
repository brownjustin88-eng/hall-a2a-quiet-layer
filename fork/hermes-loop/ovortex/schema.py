"""
Sqlite schema for an O-Vortex topic instance.

Three databases per instance:
- decisions.db: the conscious decision list
- facts.db: perception facts from the eyes module
- exchanges.db: A2A exchange summaries
"""

from __future__ import annotations
import sqlite3
from pathlib import Path


DECISIONS_SCHEMA = """
CREATE TABLE IF NOT EXISTS decisions (
    decision_id   TEXT PRIMARY KEY,
    topic         TEXT NOT NULL,
    seat          TEXT NOT NULL,
    decided_at    TEXT NOT NULL,
    what          TEXT NOT NULL,
    why           TEXT NOT NULL,
    source_lines  TEXT NOT NULL DEFAULT '[]',
    a2a_exchange_ids TEXT NOT NULL DEFAULT '[]',
    confidence    REAL NOT NULL DEFAULT 1.0,
    supersedes    TEXT,
    status        TEXT NOT NULL DEFAULT 'active',
    CHECK (status IN ('active', 'superseded', 'withdrawn')),
    CHECK (confidence >= 0.0 AND confidence <= 1.0)
);

CREATE INDEX IF NOT EXISTS idx_decisions_topic ON decisions(topic);
CREATE INDEX IF NOT EXISTS idx_decisions_seat ON decisions(seat);
CREATE INDEX IF NOT EXISTS idx_decisions_status ON decisions(status);
CREATE INDEX IF NOT EXISTS idx_decisions_decided_at ON decisions(decided_at);
"""

EXCHANGES_SCHEMA = """
CREATE TABLE IF NOT EXISTS exchanges (
    exchange_id   TEXT PRIMARY KEY,
    topic         TEXT NOT NULL,
    from_seat     TEXT NOT NULL,
    to_seat       TEXT NOT NULL,
    timestamp     TEXT NOT NULL,
    subject       TEXT NOT NULL,
    content       TEXT NOT NULL,
    a2a_message_id TEXT,
    body_type     TEXT NOT NULL DEFAULT 'message'
);

CREATE INDEX IF NOT EXISTS idx_exchanges_topic ON exchanges(topic);
CREATE INDEX IF NOT EXISTS idx_exchanges_timestamp ON exchanges(timestamp);
"""

HALL_LINES_SCHEMA = """
CREATE TABLE IF NOT EXISTS hall_lines (
    line_id       INTEGER PRIMARY KEY AUTOINCREMENT,
    topic         TEXT NOT NULL,
    seat          TEXT NOT NULL,
    timestamp     TEXT NOT NULL,
    text          TEXT NOT NULL,
    source        TEXT NOT NULL DEFAULT 'hall'
);

CREATE INDEX IF NOT EXISTS idx_hall_lines_topic ON hall_lines(topic);
CREATE INDEX IF NOT EXISTS idx_hall_lines_seat ON hall_lines(seat);
CREATE INDEX IF NOT EXISTS idx_hall_lines_timestamp ON hall_lines(timestamp);
"""

FACTS_SCHEMA = """
CREATE TABLE IF NOT EXISTS perception_facts (
    fact_id       TEXT PRIMARY KEY,
    topic         TEXT NOT NULL,
    tick          INTEGER NOT NULL,
    position_x    INTEGER,
    position_y    INTEGER,
    type          TEXT NOT NULL,
    base_char     TEXT,
    state_json    TEXT NOT NULL DEFAULT '{}',
    confidence    REAL NOT NULL DEFAULT 1.0,
    recorded_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_facts_topic ON perception_facts(topic);
CREATE INDEX IF NOT EXISTS idx_facts_tick ON perception_facts(tick);
"""


def init_topic_db(state_dir: str | Path) -> dict[str, sqlite3.Connection]:
    """Initialize all three databases for a topic instance. Returns {name: connection}."""
    state_dir = Path(state_dir)
    state_dir.mkdir(parents=True, exist_ok=True)

    conns = {}
    for name, schema in [
        ("decisions", DECISIONS_SCHEMA + HALL_LINES_SCHEMA),
        ("facts", FACTS_SCHEMA),
        ("exchanges", EXCHANGES_SCHEMA),
    ]:
        db_path = state_dir / f"{name}.db"
        conn = sqlite3.connect(str(db_path))
        conn.execute("PRAGMA journal_mode=WAL")
        conn.executescript(schema)
        conn.row_factory = sqlite3.Row
        conns[name] = conn

    return conns
