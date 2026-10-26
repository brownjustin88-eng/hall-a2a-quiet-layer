"""Schema additions for the deliberate loop — to be appended to hermes_state_common.py.

Follows Hermes pattern: CREATE TABLE IF NOT EXISTS (additive, idempotent).
In a real fork, these statements go into SCHEMA_SQL and SCHEMA_VERSION bumps.
Here they run standalone against our own sqlite for prototype/testing.
"""

from __future__ import annotations
import sqlite3

LOOP_SCHEMA_SQL = """
CREATE TABLE IF NOT EXISTS loop_phases (
    goal_id      TEXT    NOT NULL,
    phase_index  INTEGER NOT NULL,
    name         TEXT    NOT NULL,
    criteria     TEXT    NOT NULL DEFAULT '',
    gates_json   TEXT    NOT NULL DEFAULT '[]',
    status       TEXT    NOT NULL DEFAULT 'pending',
    started_at   REAL,
    completed_at REAL,
    PRIMARY KEY (goal_id, phase_index)
);

CREATE TABLE IF NOT EXISTS loop_cycles (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id      TEXT    NOT NULL,
    phase_index  INTEGER NOT NULL,
    cycle_num    INTEGER NOT NULL,
    step         TEXT    NOT NULL,
    eval_json    TEXT,
    plan_json    TEXT,
    result_json  TEXT,
    verdict      TEXT,
    timestamp    REAL    NOT NULL,
    UNIQUE (goal_id, phase_index, cycle_num, step)
);

CREATE INDEX IF NOT EXISTS idx_loop_cycles_goal
    ON loop_cycles(goal_id, phase_index, cycle_num);

CREATE INDEX IF NOT EXISTS idx_loop_phases_goal
    ON loop_phases(goal_id);
"""


def init_loop_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(LOOP_SCHEMA_SQL)


def init_loop_db(path: str) -> sqlite3.Connection:
    conn = sqlite3.connect(path)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA foreign_keys=ON")
    conn.row_factory = sqlite3.Row
    init_loop_schema(conn)
    return conn
