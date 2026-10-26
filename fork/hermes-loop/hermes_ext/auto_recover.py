"""Automatic cold-start recovery.

After a context reset, the AI shouldn't need to remember to call loop_status.
This module reads the sqlite state and composes a brief that answers:
  - Where was I?
  - What was I doing?
  - Did anything go wrong?
  - What should I do next?

In a Hermes fork, the continuation system calls auto_recover() before
generating the first continuation prompt after a restart.
"""

from __future__ import annotations
import json
import sqlite3
import time
from dataclasses import dataclass, field
from typing import Optional


@dataclass
class RecoveryBrief:
    goal: str
    goal_id: str
    phase_name: str
    phase_index: int
    total_phases: int
    phase_criteria: str
    last_observation: str = ""
    last_plan: str = ""
    last_plan_reasoning: str = ""
    pivot_count: int = 0
    last_pivot_reason: str = ""
    cycle_count: int = 0
    seconds_since_last: float = 0.0
    phases_completed: list[str] = field(default_factory=list)
    is_recovered: bool = True

    @classmethod
    def from_db(cls, conn: sqlite3.Connection, goal_id: str,
                goal_text: str = "") -> Optional["RecoveryBrief"]:
        conn.row_factory = sqlite3.Row

        phases = conn.execute(
            "SELECT * FROM loop_phases WHERE goal_id = ? ORDER BY phase_index",
            (goal_id,),
        ).fetchall()

        if not phases:
            return None

        active = next((p for p in phases if p["status"] == "active"), phases[-1])
        completed = [p["name"] for p in phases if p["status"] == "completed"]

        cycles = conn.execute(
            "SELECT * FROM loop_cycles WHERE goal_id = ? "
            "ORDER BY timestamp DESC LIMIT 20",
            (goal_id,),
        ).fetchall()

        last_obs = ""
        last_plan = ""
        last_plan_reasoning = ""
        last_pivot_reason = ""
        pivot_count = 0
        cycle_count = 0
        last_timestamp = 0.0

        for c in cycles:
            ts = c["timestamp"] or 0.0
            if ts > last_timestamp:
                last_timestamp = ts
            cn = c["cycle_num"] or 0
            if cn > cycle_count:
                cycle_count = cn

            if c["step"] == "evaluate" and not last_obs and c["eval_json"]:
                try:
                    ev = json.loads(c["eval_json"])
                    last_obs = ev.get("observations", "")
                except (json.JSONDecodeError, TypeError):
                    pass

            if c["step"] == "plan" and not last_plan and c["plan_json"]:
                try:
                    pl = json.loads(c["plan_json"])
                    last_plan = pl.get("action", "")
                    last_plan_reasoning = pl.get("reasoning", "")
                except (json.JSONDecodeError, TypeError):
                    pass

            if c["verdict"] == "pivot":
                pivot_count += 1
                if not last_pivot_reason and c["result_json"]:
                    try:
                        pv = json.loads(c["result_json"])
                        last_pivot_reason = pv.get("reason", "")
                    except (json.JSONDecodeError, TypeError):
                        pass

        return cls(
            goal=goal_text or goal_id,
            goal_id=goal_id,
            phase_name=active["name"],
            phase_index=active["phase_index"],
            total_phases=len(phases),
            phase_criteria=active["criteria"],
            last_observation=last_obs,
            last_plan=last_plan,
            last_plan_reasoning=last_plan_reasoning,
            pivot_count=pivot_count,
            last_pivot_reason=last_pivot_reason,
            cycle_count=cycle_count,
            seconds_since_last=time.time() - last_timestamp if last_timestamp else 0.0,
            phases_completed=completed,
        )

    def to_prompt(self) -> str:
        lines = []
        lines.append(f"You are resuming work on: {self.goal}")
        lines.append("")

        if self.phases_completed:
            lines.append(f"Completed phases: {', '.join(self.phases_completed)}")

        lines.append(
            f"Current phase ({self.phase_index + 1}/{self.total_phases}): "
            f"**{self.phase_name}**"
        )
        if self.phase_criteria:
            lines.append(f"Phase criteria: {self.phase_criteria}")
        lines.append("")

        if self.last_observation:
            lines.append(f"Your last observation: {self.last_observation}")

        if self.last_plan:
            lines.append(f"Your last plan: {self.last_plan}")
            if self.last_plan_reasoning:
                lines.append(f"Your reasoning: {self.last_plan_reasoning}")

        if self.pivot_count > 0:
            lines.append(f"\nPivots on this phase: {self.pivot_count}")
            if self.last_pivot_reason:
                lines.append(f"Last pivot reason: {self.last_pivot_reason}")

        lines.append(f"\nCycles completed: {self.cycle_count}")

        if self.seconds_since_last > 0:
            mins = self.seconds_since_last / 60
            if mins < 60:
                lines.append(f"Time since last activity: {mins:.0f} minutes")
            else:
                lines.append(f"Time since last activity: {mins/60:.1f} hours")

        lines.append("")
        lines.append("Pick up where you left off.")

        return "\n".join(lines)

    def to_dict(self) -> dict:
        return {
            "goal": self.goal,
            "goal_id": self.goal_id,
            "phase_name": self.phase_name,
            "phase_index": self.phase_index,
            "total_phases": self.total_phases,
            "phase_criteria": self.phase_criteria,
            "last_observation": self.last_observation,
            "last_plan": self.last_plan,
            "last_plan_reasoning": self.last_plan_reasoning,
            "pivot_count": self.pivot_count,
            "last_pivot_reason": self.last_pivot_reason,
            "cycle_count": self.cycle_count,
            "seconds_since_last": self.seconds_since_last,
            "phases_completed": self.phases_completed,
        }


def auto_recover(db_path: str, goal_id: str,
                 goal_text: str = "") -> Optional[RecoveryBrief]:
    """One-call recovery: open db, read state, return brief.

    In a Hermes fork, the continuation system calls this before generating
    the first prompt after a restart. If it returns a brief, the prompt
    includes the recovery context. If it returns None, this goal has no
    loop state and recovery isn't needed.
    """
    try:
        conn = sqlite3.connect(db_path)
        conn.row_factory = sqlite3.Row
        brief = RecoveryBrief.from_db(conn, goal_id, goal_text)
        conn.close()
        return brief
    except Exception:
        return None
