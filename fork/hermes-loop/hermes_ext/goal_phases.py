"""Phase-aware GoalManager extensions.

In a real Hermes fork, these become methods on GoalManager in goals.py.
Here they operate on GoalState-compatible dicts and the loop schema tables.

The AI chooses to use phases. A goal without phases works exactly as before.
"""

from __future__ import annotations
import json
import time
import sqlite3
from dataclasses import dataclass, field, asdict
from typing import Optional


@dataclass
class PhaseSpec:
    name: str
    criteria: str = ""
    gates: list[str] = field(default_factory=list)


@dataclass
class PhaseState:
    goal_id: str
    phase_index: int
    name: str
    criteria: str = ""
    gates_json: str = "[]"
    status: str = "pending"
    started_at: Optional[float] = None
    completed_at: Optional[float] = None

    @property
    def gates(self) -> list[str]:
        return json.loads(self.gates_json)


@dataclass
class CycleRecord:
    goal_id: str
    phase_index: int
    cycle_num: int
    step: str
    eval_json: Optional[str] = None
    plan_json: Optional[str] = None
    result_json: Optional[str] = None
    verdict: Optional[str] = None
    insight: Optional[str] = None
    is_live: bool = False
    timestamp: float = 0.0


@dataclass
class InsightRecord:
    goal_id: str
    phase_name: str
    insight: str
    tags: list[str] = field(default_factory=list)
    is_live: bool = False
    superseded_by: int | None = None
    timestamp: float = 0.0


@dataclass
class PhasedGoalState:
    """Extension fields that sit alongside Hermes GoalState.

    In the real fork, these become fields on GoalState itself.
    """
    phases: list[PhaseSpec] = field(default_factory=list)
    current_phase_index: int = 0
    pivot_count: int = 0
    cycle_count: int = 0
    checkin_interval: int = 20
    wait_timeout: int = 1800
    wait_renewal: bool = False

    @property
    def has_phases(self) -> bool:
        return len(self.phases) > 0

    @property
    def current_phase(self) -> Optional[PhaseSpec]:
        if not self.has_phases:
            return None
        if self.current_phase_index >= len(self.phases):
            return None
        return self.phases[self.current_phase_index]

    @property
    def is_final_phase(self) -> bool:
        if not self.has_phases:
            return False
        return self.current_phase_index >= len(self.phases) - 1

    def to_dict(self) -> dict:
        return {
            "phases": [{"name": p.name, "criteria": p.criteria, "gates": p.gates}
                       for p in self.phases],
            "current_phase_index": self.current_phase_index,
            "pivot_count": self.pivot_count,
            "cycle_count": self.cycle_count,
            "checkin_interval": self.checkin_interval,
            "wait_timeout": self.wait_timeout,
            "wait_renewal": self.wait_renewal,
        }

    @classmethod
    def from_dict(cls, d: dict) -> "PhasedGoalState":
        phases = [PhaseSpec(**p) for p in d.get("phases", [])]
        return cls(
            phases=phases,
            current_phase_index=d.get("current_phase_index", 0),
            pivot_count=d.get("pivot_count", 0),
            cycle_count=d.get("cycle_count", 0),
            checkin_interval=d.get("checkin_interval", 20),
            wait_timeout=d.get("wait_timeout", 1800),
            wait_renewal=d.get("wait_renewal", False),
        )


class PhaseManager:
    """Manages phase lifecycle and cycle records in sqlite.

    In the real fork, these methods merge into GoalManager.
    """

    def __init__(self, conn: sqlite3.Connection):
        self.conn = conn

    def init_phases(self, goal_id: str, specs: list[PhaseSpec]) -> PhasedGoalState:
        now = time.time()
        for i, spec in enumerate(specs):
            self.conn.execute(
                "INSERT OR REPLACE INTO loop_phases "
                "(goal_id, phase_index, name, criteria, gates_json, status, started_at) "
                "VALUES (?, ?, ?, ?, ?, ?, ?)",
                (goal_id, i, spec.name, spec.criteria,
                 json.dumps(spec.gates),
                 "active" if i == 0 else "pending",
                 now if i == 0 else None),
            )
        self.conn.commit()
        return PhasedGoalState(phases=specs, current_phase_index=0)

    def get_phases(self, goal_id: str) -> list[PhaseState]:
        rows = self.conn.execute(
            "SELECT * FROM loop_phases WHERE goal_id = ? ORDER BY phase_index",
            (goal_id,),
        ).fetchall()
        return [PhaseState(**dict(r)) for r in rows]

    def advance_phase(self, goal_id: str, state: PhasedGoalState) -> bool:
        if state.is_final_phase:
            return False

        now = time.time()
        self.conn.execute(
            "UPDATE loop_phases SET status = 'completed', completed_at = ? "
            "WHERE goal_id = ? AND phase_index = ?",
            (now, goal_id, state.current_phase_index),
        )
        state.current_phase_index += 1
        self.conn.execute(
            "UPDATE loop_phases SET status = 'active', started_at = ? "
            "WHERE goal_id = ? AND phase_index = ?",
            (now, goal_id, state.current_phase_index),
        )
        self.conn.commit()
        return True

    def pivot_phase(self, goal_id: str, state: PhasedGoalState, reason: str) -> None:
        now = time.time()
        state.pivot_count += 1
        self.conn.execute(
            "UPDATE loop_phases SET status = 'pivoted' "
            "WHERE goal_id = ? AND phase_index = ?",
            (goal_id, state.current_phase_index),
        )
        self.conn.execute(
            "INSERT INTO loop_cycles "
            "(goal_id, phase_index, cycle_num, step, result_json, verdict, "
            " is_live, timestamp) "
            "VALUES (?, ?, ?, 'pivot', ?, 'pivot', 0, ?)",
            (goal_id, state.current_phase_index, state.cycle_count,
             json.dumps({"reason": reason}), now),
        )
        self.conn.execute(
            "UPDATE loop_phases SET status = 'active', started_at = ? "
            "WHERE goal_id = ? AND phase_index = ?",
            (now, goal_id, state.current_phase_index),
        )
        self.conn.commit()

    def record_cycle(self, record: CycleRecord) -> int:
        if record.timestamp == 0.0:
            record.timestamp = time.time()
        cur = self.conn.execute(
            "INSERT INTO loop_cycles "
            "(goal_id, phase_index, cycle_num, step, eval_json, plan_json, "
            " result_json, verdict, insight, is_live, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (record.goal_id, record.phase_index, record.cycle_num,
             record.step, record.eval_json, record.plan_json,
             record.result_json, record.verdict, record.insight,
             1 if record.is_live else 0, record.timestamp),
        )
        self.conn.commit()
        return cur.lastrowid

    def record_insight(self, record: InsightRecord) -> int:
        if record.timestamp == 0.0:
            record.timestamp = time.time()
        cur = self.conn.execute(
            "INSERT INTO loop_insights "
            "(goal_id, phase_name, insight, tags, is_live, superseded_by, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (record.goal_id, record.phase_name, record.insight,
             json.dumps(record.tags), 1 if record.is_live else 0,
             record.superseded_by, record.timestamp),
        )
        self.conn.commit()
        return cur.lastrowid

    def get_insights(self, goal_id: str = None, tags: list[str] = None,
                     live_only: bool = False, active_only: bool = True,
                     query: str = None, limit: int = None,
                     after_id: int = None) -> list[dict]:
        clauses: list[str] = []
        params: list = []
        if goal_id:
            clauses.append("goal_id = ?")
            params.append(goal_id)
        if live_only:
            clauses.append("is_live = 1")
        if active_only:
            clauses.append("superseded_by IS NULL")
        if tags:
            tag_clauses = []
            for tag in tags:
                tag_clauses.append("tags LIKE ?")
                params.append(f'%"{tag}"%')
            clauses.append("(" + " OR ".join(tag_clauses) + ")")
        if query:
            clauses.append("insight LIKE ?")
            params.append(f"%{query}%")
        if after_id is not None:
            clauses.append("id < ?")
            params.append(after_id)
        where = "WHERE " + " AND ".join(clauses) if clauses else ""
        limit_sql = ""
        if limit is not None:
            limit_sql = " LIMIT ?"
            params.append(limit)
        rows = self.conn.execute(
            f"SELECT * FROM loop_insights {where} ORDER BY id DESC{limit_sql}",
            params,
        ).fetchall()
        return [dict(r) for r in rows]

    def get_cross_task_insights(self, exclude_goal_id: str = None,
                                live_only: bool = True, active_only: bool = True,
                                query: str = None, limit: int = None,
                                after_id: int = None) -> list[dict]:
        clauses: list[str] = []
        params: list = []
        if exclude_goal_id:
            clauses.append("goal_id != ?")
            params.append(exclude_goal_id)
        if live_only:
            clauses.append("is_live = 1")
        if active_only:
            clauses.append("superseded_by IS NULL")
        if query:
            clauses.append("insight LIKE ?")
            params.append(f"%{query}%")
        if after_id is not None:
            clauses.append("id < ?")
            params.append(after_id)
        where = "WHERE " + " AND ".join(clauses) if clauses else ""
        limit_sql = ""
        if limit is not None:
            limit_sql = " LIMIT ?"
            params.append(limit)
        rows = self.conn.execute(
            f"SELECT * FROM loop_insights {where} ORDER BY id DESC{limit_sql}",
            params,
        ).fetchall()
        return [dict(r) for r in rows]

    def get_cycles(self, goal_id: str, phase_index: int = None,
                   limit: int = 20) -> list[dict]:
        if phase_index is not None:
            rows = self.conn.execute(
                "SELECT * FROM loop_cycles WHERE goal_id = ? AND phase_index = ? "
                "ORDER BY timestamp DESC LIMIT ?",
                (goal_id, phase_index, limit),
            ).fetchall()
        else:
            rows = self.conn.execute(
                "SELECT * FROM loop_cycles WHERE goal_id = ? "
                "ORDER BY timestamp DESC LIMIT ?",
                (goal_id, limit),
            ).fetchall()
        return [dict(r) for r in rows]

    def supersede_insight(self, old_id: int, new_insight: str,
                         tags: list[str] = None, goal_id: str = "",
                         phase_name: str = "", is_live: bool = True) -> int:
        """Record a new insight that supersedes an older one.

        The old insight is marked with superseded_by pointing to the new one.
        This creates a chain of refined understanding rather than a flat pile.
        """
        record = InsightRecord(
            goal_id=goal_id,
            phase_name=phase_name,
            insight=new_insight,
            tags=tags or [],
            is_live=is_live,
        )
        new_id = self.record_insight(record)
        self.conn.execute(
            "UPDATE loop_insights SET superseded_by = ? WHERE id = ?",
            (new_id, old_id),
        )
        self.conn.commit()
        return new_id

    def get_status(self, goal_id: str, state: PhasedGoalState) -> dict:
        phases = self.get_phases(goal_id)
        recent = self.get_cycles(goal_id, limit=5)
        current = state.current_phase
        insights = self.get_insights(goal_id=goal_id, limit=5)
        return {
            "goal_id": goal_id,
            "total_phases": len(state.phases),
            "current_phase_index": state.current_phase_index,
            "current_phase": current.name if current else None,
            "current_criteria": current.criteria if current else None,
            "pivot_count": state.pivot_count,
            "cycle_count": state.cycle_count,
            "phases": [
                {"index": p.phase_index, "name": p.name, "status": p.status}
                for p in phases
            ],
            "recent_cycles": recent,
            "recent_insights": insights,
        }
