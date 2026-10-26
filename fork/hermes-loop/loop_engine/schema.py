"""
Sqlite schema for the deliberate loop engine.

Follows Hermes patterns: WAL mode, schema versioning, all state durable.
Based on hermes_state_common.py patterns from NousResearch/hermes-agent.
"""

import sqlite3
import os
from pathlib import Path

SCHEMA_VERSION = 1

SCHEMA_SQL = """
-- Plans: the master plan the AI defines upfront
CREATE TABLE IF NOT EXISTS loop_plans (
    plan_id         TEXT PRIMARY KEY,
    goal            TEXT NOT NULL,
    plan_file       TEXT,              -- path to YAML/markdown plan file
    status          TEXT NOT NULL DEFAULT 'active',
                    -- active | paused | completed | abandoned
    created_at      REAL NOT NULL,
    updated_at      REAL NOT NULL,
    closed_reason   TEXT,
    meta            TEXT               -- JSON: arbitrary metadata
);

-- Phases: ordered steps within a plan, auto-chain on pass
CREATE TABLE IF NOT EXISTS loop_phases (
    phase_id        TEXT PRIMARY KEY,
    plan_id         TEXT NOT NULL REFERENCES loop_plans(plan_id),
    parent_phase    TEXT REFERENCES loop_phases(phase_id),
    name            TEXT NOT NULL,
    goal            TEXT NOT NULL,
    pass_criteria   TEXT NOT NULL,      -- JSON array of criteria strings
    gates           TEXT,               -- JSON array of shell commands
    sequence        INTEGER NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending',
                    -- pending | active | passed | pivoted | skipped
    iteration       INTEGER NOT NULL DEFAULT 0,
    pivot_count     INTEGER NOT NULL DEFAULT 0,
    created_at      REAL NOT NULL,
    updated_at      REAL NOT NULL,
    skip_reason     TEXT,
    pivot_reason    TEXT                -- last pivot reason
);

-- Cycle records: one row per evaluate-research-plan-execute-judge cycle
CREATE TABLE IF NOT EXISTS loop_cycles (
    cycle_id        TEXT PRIMARY KEY,
    plan_id         TEXT NOT NULL REFERENCES loop_plans(plan_id),
    phase_id        TEXT NOT NULL REFERENCES loop_phases(phase_id),
    iteration       INTEGER NOT NULL,
    step            TEXT NOT NULL,
                    -- evaluate | research | plan | execute | judge
    content         TEXT NOT NULL,      -- JSON: what happened at this step
    confidence      REAL,               -- 0.0-1.0, optional
    tag             TEXT,               -- raw | summary | unverified | proposed | untested
    created_at      REAL NOT NULL
);

-- Verdicts: the judge's reasoning, saved verbatim
CREATE TABLE IF NOT EXISTS loop_verdicts (
    verdict_id      TEXT PRIMARY KEY,
    plan_id         TEXT NOT NULL REFERENCES loop_plans(plan_id),
    phase_id        TEXT NOT NULL REFERENCES loop_phases(phase_id),
    iteration       INTEGER NOT NULL,
    verdict         TEXT NOT NULL,      -- advance | continue | pivot | blocked
    reasoning       TEXT NOT NULL,      -- judge's reasoning, verbatim
    ai_agrees       BOOLEAN,           -- NULL if not yet responded
    ai_disagreement TEXT,              -- AI's reasoning if it disagrees
    gate_results    TEXT,               -- JSON: deterministic gate outputs
    created_at      REAL NOT NULL
);

-- Modifications: every change to the plan, with reason
CREATE TABLE IF NOT EXISTS loop_modifications (
    mod_id          TEXT PRIMARY KEY,
    plan_id         TEXT NOT NULL REFERENCES loop_plans(plan_id),
    phase_id        TEXT REFERENCES loop_phases(phase_id),
    action          TEXT NOT NULL,
                    -- add_phase | remove_phase | reorder | update_criteria
                    -- | skip | pivot | update_goal | pause | resume
    reason          TEXT NOT NULL,
    detail          TEXT,               -- JSON: what changed
    created_at      REAL NOT NULL
);

-- Schema version tracking
CREATE TABLE IF NOT EXISTS loop_schema_version (
    version         INTEGER NOT NULL,
    applied_at      REAL NOT NULL
);

-- Indexes for common queries
CREATE INDEX IF NOT EXISTS idx_phases_plan ON loop_phases(plan_id, sequence);
CREATE INDEX IF NOT EXISTS idx_cycles_phase ON loop_cycles(phase_id, iteration, step);
CREATE INDEX IF NOT EXISTS idx_verdicts_phase ON loop_verdicts(phase_id, iteration);
CREATE INDEX IF NOT EXISTS idx_mods_plan ON loop_modifications(plan_id, created_at);
"""


def init_db(db_path: str | Path) -> sqlite3.Connection:
    """Initialize the loop engine database. Idempotent."""
    db_path = Path(db_path)
    db_path.parent.mkdir(parents=True, exist_ok=True)

    conn = sqlite3.connect(str(db_path))
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA foreign_keys=ON")
    conn.execute("PRAGMA busy_timeout=5000")

    conn.executescript(SCHEMA_SQL)

    # Check/set schema version
    rows = conn.execute("SELECT version FROM loop_schema_version ORDER BY version DESC LIMIT 1").fetchall()
    if not rows:
        import time
        conn.execute("INSERT INTO loop_schema_version (version, applied_at) VALUES (?, ?)",
                     (SCHEMA_VERSION, time.time()))
        conn.commit()

    return conn
