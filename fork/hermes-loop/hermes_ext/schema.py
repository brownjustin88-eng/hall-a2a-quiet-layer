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
    insight      TEXT,
    is_live      INTEGER NOT NULL DEFAULT 0,
    ai_agrees    INTEGER,
    timestamp    REAL    NOT NULL,
    UNIQUE (goal_id, phase_index, cycle_num, step)
);

CREATE TABLE IF NOT EXISTS loop_insights (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id      TEXT    NOT NULL,
    phase_name   TEXT    NOT NULL DEFAULT '',
    insight      TEXT    NOT NULL,
    tags         TEXT    NOT NULL DEFAULT '[]',
    is_live      INTEGER NOT NULL DEFAULT 0,
    superseded_by   INTEGER,
    timestamp    REAL    NOT NULL
);

CREATE TABLE IF NOT EXISTS loop_modifications (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id      TEXT    NOT NULL,
    phase_index  INTEGER,
    kind         TEXT    NOT NULL,
    detail_json  TEXT    NOT NULL DEFAULT '{}',
    individual   TEXT    NOT NULL DEFAULT '',
    reason       TEXT    NOT NULL DEFAULT '',
    timestamp    REAL    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_loop_cycles_goal
    ON loop_cycles(goal_id, phase_index, cycle_num);

CREATE INDEX IF NOT EXISTS idx_loop_phases_goal
    ON loop_phases(goal_id);

CREATE INDEX IF NOT EXISTS idx_loop_insights_goal
    ON loop_insights(goal_id);

CREATE INDEX IF NOT EXISTS idx_loop_insights_tags
    ON loop_insights(tags);

CREATE INDEX IF NOT EXISTS idx_loop_insights_active
    ON loop_insights(superseded_by) WHERE superseded_by IS NULL;

CREATE INDEX IF NOT EXISTS idx_loop_modifications_goal
    ON loop_modifications(goal_id);
"""

LOOP_SCHEMA_MIGRATIONS = [
    "ALTER TABLE loop_cycles ADD COLUMN insight TEXT",
    "ALTER TABLE loop_cycles ADD COLUMN is_live INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE loop_insights ADD COLUMN superseded_by INTEGER",
    "ALTER TABLE loop_cycles ADD COLUMN ai_agrees INTEGER",
    "ALTER TABLE loop_insights ADD COLUMN embedding BLOB",
    "ALTER TABLE loop_modifications ADD COLUMN individual TEXT NOT NULL DEFAULT ''",
    "ALTER TABLE loop_modifications ADD COLUMN reason TEXT NOT NULL DEFAULT ''",
]


def init_loop_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(LOOP_SCHEMA_SQL)
    for migration in LOOP_SCHEMA_MIGRATIONS:
        try:
            conn.execute(migration)
        except sqlite3.OperationalError:
            pass


def init_loop_db(path: str) -> sqlite3.Connection:
    conn = sqlite3.connect(path)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA foreign_keys=ON")
    conn.row_factory = sqlite3.Row
    init_loop_schema(conn)
    return conn
