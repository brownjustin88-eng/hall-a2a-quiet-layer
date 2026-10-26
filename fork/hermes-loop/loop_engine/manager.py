"""
LoopManager: the deliberate loop state machine.

Follows Hermes GoalManager patterns (goals.py) — extends rather than replaces.
The AI calls these methods through the four loop_engine tools.
The manager writes to sqlite and advances the state machine.
"""

from __future__ import annotations
import json
import sqlite3
import subprocess
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Optional

from .schema import init_db
from .state import (
    LoopState, Phase, CycleRecord, VerdictRecord, PlanFile,
    PlanStatus, PhaseStatus, CycleStep, Verdict, _uid, _now,
)


class LoopManager:
    """Manages one plan's lifecycle. One instance per plan."""

    def __init__(self, db_path: str | Path):
        self.db = init_db(db_path)
        self._db_path = str(db_path)

    def close(self):
        self.db.close()

    # ── Plan lifecycle ────────────────────────────────────────────

    def create_plan(self, goal: str, phases: list[dict],
                    plan_file: Optional[str] = None) -> LoopState:
        """Create a new plan with ordered phases. Returns the initial state."""
        plan_id = f"plan-{_uid()}"
        now = _now()

        self.db.execute(
            "INSERT INTO loop_plans (plan_id, goal, plan_file, status, created_at, updated_at) "
            "VALUES (?, ?, ?, 'active', ?, ?)",
            (plan_id, goal, plan_file, now, now),
        )

        phase_objs = []
        for i, ph_dict in enumerate(phases):
            phase = Phase(
                plan_id=plan_id,
                name=ph_dict["name"],
                goal=ph_dict.get("goal", ph_dict["name"]),
                pass_criteria=ph_dict.get("pass_criteria", []),
                gates=ph_dict.get("gates", []),
                sequence=i,
                status=PhaseStatus.ACTIVE if i == 0 else PhaseStatus.PENDING,
                created_at=now,
                updated_at=now,
            )
            row = phase.to_row()
            cols = ", ".join(row.keys())
            placeholders = ", ".join(["?"] * len(row))
            self.db.execute(
                f"INSERT INTO loop_phases ({cols}) VALUES ({placeholders})",
                list(row.values()),
            )
            phase_objs.append(phase)

        self.db.commit()

        return LoopState(
            plan_id=plan_id,
            goal=goal,
            plan_file=plan_file,
            status=PlanStatus.ACTIVE,
            phases=phase_objs,
            current_phase=phase_objs[0] if phase_objs else None,
            total_iterations=0,
            created_at=now,
            updated_at=now,
        )

    def create_plan_from_file(self, plan_path: str) -> LoopState:
        """Create a plan from a YAML plan file."""
        text = Path(plan_path).read_text()
        pf = PlanFile.from_yaml(text)
        return self.create_plan(
            goal=pf.goal,
            phases=pf.phases,
            plan_file=plan_path,
        )

    # ── The four tools ────────────────────────────────────────────

    def eval(self, plan_id: str, observations: str,
             blockers: Optional[list[str]] = None,
             confidence: Optional[float] = None) -> dict:
        """
        loop_eval: AI records structured observations about current state.
        Returns the current phase context for the AI to use.
        """
        phase = self._current_phase(plan_id)
        if not phase:
            return {"error": "no active phase", "plan_id": plan_id}

        record = CycleRecord(
            plan_id=plan_id,
            phase_id=phase.phase_id,
            iteration=phase.iteration,
            step=CycleStep.EVALUATE,
            content={
                "observations": observations,
                "blockers": blockers or [],
            },
            confidence=confidence,
            tag="raw",
        )
        self._write_cycle(record)

        return {
            "recorded": True,
            "phase": phase.name,
            "phase_goal": phase.goal,
            "iteration": phase.iteration,
            "pivot_count": phase.pivot_count,
            "pass_criteria": phase.pass_criteria,
            "blockers": blockers or [],
            "observations": observations,
        }

    def plan(self, plan_id: str, action: str,
             reasoning: str,
             success_criterion: Optional[str] = None) -> dict:
        """
        loop_plan: AI records its intended action before executing.
        Optional — the AI uses it when structure helps.
        """
        phase = self._current_phase(plan_id)
        if not phase:
            return {"error": "no active phase", "plan_id": plan_id}

        record = CycleRecord(
            plan_id=plan_id,
            phase_id=phase.phase_id,
            iteration=phase.iteration,
            step=CycleStep.PLAN,
            content={
                "action": action,
                "reasoning": reasoning,
                "success_criterion": success_criterion,
            },
            tag="proposed",
        )
        self._write_cycle(record)

        return {
            "recorded": True,
            "phase": phase.name,
            "planned_action": action,
            "success_criterion": success_criterion,
        }

    def status(self, plan_id: Optional[str] = None) -> dict:
        """
        loop_status: Where am I? Works cold — reads sqlite, not memory.
        This is the restart recovery entry point.
        """
        if plan_id:
            return self._plan_status(plan_id)

        # No plan_id: return all active plans
        rows = self.db.execute(
            "SELECT plan_id, goal, status, created_at, updated_at "
            "FROM loop_plans WHERE status = 'active' ORDER BY updated_at DESC"
        ).fetchall()

        if not rows:
            return {"active_plans": [], "message": "No active plans."}

        plans = []
        for row in rows:
            plans.append({
                "plan_id": row["plan_id"],
                "goal": row["goal"],
                "status": row["status"],
                "age_minutes": round((_now() - row["created_at"]) / 60, 1),
            })
        return {"active_plans": plans}

    def pivot(self, plan_id: str, reason: str,
              new_approach: Optional[str] = None) -> dict:
        """
        loop_pivot: AI requests a phase pivot with reasoning.
        Resets the phase iteration counter and records the pivot.
        """
        phase = self._current_phase(plan_id)
        if not phase:
            return {"error": "no active phase", "plan_id": plan_id}

        phase.pivot_count += 1
        phase.iteration = 0
        phase.pivot_reason = reason
        phase.updated_at = _now()

        self.db.execute(
            "UPDATE loop_phases SET pivot_count=?, iteration=0, "
            "pivot_reason=?, updated_at=? WHERE phase_id=?",
            (phase.pivot_count, reason, phase.updated_at, phase.phase_id),
        )

        self._write_modification(plan_id, phase.phase_id, "pivot", reason, {
            "new_approach": new_approach,
            "pivot_number": phase.pivot_count,
        })

        record = CycleRecord(
            plan_id=plan_id,
            phase_id=phase.phase_id,
            iteration=0,
            step=CycleStep.EVALUATE,
            content={
                "observations": f"Pivot #{phase.pivot_count}: {reason}",
                "blockers": [],
                "new_approach": new_approach,
            },
            tag="proposed",
        )
        self._write_cycle(record)

        self.db.commit()

        return {
            "pivoted": True,
            "phase": phase.name,
            "pivot_count": phase.pivot_count,
            "reason": reason,
            "new_approach": new_approach,
            "message": f"Phase '{phase.name}' pivoted (pivot #{phase.pivot_count}). "
                       f"Iteration reset to 0. No cap — you decide when to stop.",
        }

    # ── Judge integration ─────────────────────────────────────────

    def record_verdict(self, plan_id: str, verdict: str, reasoning: str,
                       gate_results: Optional[dict] = None,
                       ai_agrees: Optional[bool] = None,
                       ai_disagreement: Optional[str] = None) -> dict:
        """
        Record a verdict on the current phase. Called by the judge integration.
        The AI can disagree — its reasoning is saved alongside the judge's.
        """
        phase = self._current_phase(plan_id)
        if not phase:
            return {"error": "no active phase"}

        v = Verdict(verdict)
        vr = VerdictRecord(
            plan_id=plan_id,
            phase_id=phase.phase_id,
            iteration=phase.iteration,
            verdict=v,
            reasoning=reasoning,
            ai_agrees=ai_agrees,
            ai_disagreement=ai_disagreement,
            gate_results=gate_results,
        )
        row = vr.to_row()
        cols = ", ".join(row.keys())
        placeholders = ", ".join(["?"] * len(row))
        self.db.execute(
            f"INSERT INTO loop_verdicts ({cols}) VALUES ({placeholders})",
            list(row.values()),
        )

        result = {"verdict": verdict, "reasoning": reasoning, "phase": phase.name}

        if v == Verdict.ADVANCE:
            result.update(self._advance_phase(plan_id, phase))
        elif v == Verdict.CONTINUE:
            phase.iteration += 1
            phase.updated_at = _now()
            self.db.execute(
                "UPDATE loop_phases SET iteration=?, updated_at=? WHERE phase_id=?",
                (phase.iteration, phase.updated_at, phase.phase_id),
            )
            result["next_iteration"] = phase.iteration
        elif v == Verdict.PIVOT:
            result.update(self.pivot(plan_id, reasoning))
        elif v == Verdict.BLOCKED:
            result["blocked"] = True
            result["message"] = "Phase blocked. AI should decide: pivot, skip, or pause."

        self.db.commit()
        return result

    def run_gates(self, plan_id: str) -> dict:
        """Run deterministic gates for the current phase. Returns pass/fail per gate."""
        phase = self._current_phase(plan_id)
        if not phase or not phase.gates:
            return {"gates": [], "all_passed": True}

        results = []
        all_passed = True
        for gate_cmd in phase.gates:
            try:
                proc = subprocess.run(
                    gate_cmd, shell=True, capture_output=True, text=True, timeout=300,
                )
                passed = proc.returncode == 0
                results.append({
                    "command": gate_cmd,
                    "passed": passed,
                    "stdout": proc.stdout[:2000] if proc.stdout else "",
                    "stderr": proc.stderr[:2000] if proc.stderr else "",
                    "returncode": proc.returncode,
                })
                if not passed:
                    all_passed = False
            except subprocess.TimeoutExpired:
                results.append({
                    "command": gate_cmd,
                    "passed": False,
                    "error": "timeout (300s)",
                })
                all_passed = False
            except Exception as e:
                results.append({
                    "command": gate_cmd,
                    "passed": False,
                    "error": str(e),
                })
                all_passed = False

        return {"gates": results, "all_passed": all_passed}

    # ── Plan management ───────────────────────────────────────────

    def add_phase(self, plan_id: str, name: str, goal: str,
                  pass_criteria: list[str], gates: Optional[list[str]] = None,
                  after_phase: Optional[str] = None, reason: str = "") -> dict:
        """Add a phase to an existing plan."""
        phases = self._get_phases(plan_id)
        seq = len(phases)
        if after_phase:
            for i, ph in enumerate(phases):
                if ph.phase_id == after_phase:
                    seq = i + 1
                    break

        phase = Phase(
            plan_id=plan_id,
            name=name,
            goal=goal,
            pass_criteria=pass_criteria,
            gates=gates or [],
            sequence=seq,
        )
        row = phase.to_row()
        cols = ", ".join(row.keys())
        placeholders = ", ".join(["?"] * len(row))
        self.db.execute(
            f"INSERT INTO loop_phases ({cols}) VALUES ({placeholders})",
            list(row.values()),
        )
        self._write_modification(plan_id, phase.phase_id, "add_phase", reason, {
            "name": name, "goal": goal,
        })
        self.db.commit()
        return {"added": True, "phase_id": phase.phase_id, "name": name, "sequence": seq}

    def skip_phase(self, plan_id: str, phase_id: str, reason: str) -> dict:
        """Skip a phase with a reason."""
        self.db.execute(
            "UPDATE loop_phases SET status='skipped', skip_reason=?, updated_at=? "
            "WHERE phase_id=?",
            (reason, _now(), phase_id),
        )
        self._write_modification(plan_id, phase_id, "skip", reason, {})
        self.db.commit()
        return {"skipped": True, "phase_id": phase_id, "reason": reason}

    def pause_plan(self, plan_id: str, reason: str = "") -> dict:
        self.db.execute(
            "UPDATE loop_plans SET status='paused', updated_at=? WHERE plan_id=?",
            (_now(), plan_id),
        )
        self.db.commit()
        return {"paused": True, "plan_id": plan_id}

    def resume_plan(self, plan_id: str) -> dict:
        self.db.execute(
            "UPDATE loop_plans SET status='active', updated_at=? WHERE plan_id=?",
            (_now(), plan_id),
        )
        self.db.commit()
        return self._plan_status(plan_id)

    def complete_plan(self, plan_id: str, reason: str = "all phases passed") -> dict:
        self.db.execute(
            "UPDATE loop_plans SET status='completed', closed_reason=?, updated_at=? "
            "WHERE plan_id=?",
            (reason, _now(), plan_id),
        )
        self.db.commit()
        return {"completed": True, "plan_id": plan_id, "reason": reason}

    def abandon_plan(self, plan_id: str, reason: str) -> dict:
        self.db.execute(
            "UPDATE loop_plans SET status='abandoned', closed_reason=?, updated_at=? "
            "WHERE plan_id=?",
            (reason, _now(), plan_id),
        )
        self.db.commit()
        return {"abandoned": True, "plan_id": plan_id, "reason": reason}

    # ── History and inspection ────────────────────────────────────

    def history(self, plan_id: str, phase_id: Optional[str] = None,
                limit: int = 50) -> list[dict]:
        """Full cycle history, optionally filtered by phase."""
        if phase_id:
            rows = self.db.execute(
                "SELECT * FROM loop_cycles WHERE plan_id=? AND phase_id=? "
                "ORDER BY created_at DESC LIMIT ?",
                (plan_id, phase_id, limit),
            ).fetchall()
        else:
            rows = self.db.execute(
                "SELECT * FROM loop_cycles WHERE plan_id=? "
                "ORDER BY created_at DESC LIMIT ?",
                (plan_id, limit),
            ).fetchall()
        return [dict(r) for r in rows]

    def verdicts(self, plan_id: str, phase_id: Optional[str] = None,
                 limit: int = 20) -> list[dict]:
        """Verdict history with judge reasoning and AI responses."""
        if phase_id:
            rows = self.db.execute(
                "SELECT * FROM loop_verdicts WHERE plan_id=? AND phase_id=? "
                "ORDER BY created_at DESC LIMIT ?",
                (plan_id, phase_id, limit),
            ).fetchall()
        else:
            rows = self.db.execute(
                "SELECT * FROM loop_verdicts WHERE plan_id=? "
                "ORDER BY created_at DESC LIMIT ?",
                (plan_id, limit),
            ).fetchall()
        return [dict(r) for r in rows]

    def restart_context(self, plan_id: str) -> str:
        """
        Restart recovery: produce a full "where was I" context string.
        This is what the AI reads after a restart or memory reset.
        """
        state = self._plan_status(plan_id)
        lines = [
            "=== RESTART RECOVERY — Loop Engine State ===",
            "",
            state.get("summary", ""),
            "",
        ]

        # Last 5 cycle records
        recent = self.history(plan_id, limit=5)
        if recent:
            lines.append("--- Last 5 recorded steps ---")
            for r in reversed(recent):
                ts = datetime.fromtimestamp(r["created_at"], tz=timezone.utc).strftime("%H:%M:%S")
                content = json.loads(r["content"]) if isinstance(r["content"], str) else r["content"]
                lines.append(f"  [{ts}] {r['step']}: {json.dumps(content, indent=None)[:200]}")
            lines.append("")

        # Last verdict
        recent_verdicts = self.verdicts(plan_id, limit=1)
        if recent_verdicts:
            v = recent_verdicts[0]
            lines.append("--- Last verdict ---")
            lines.append(f"  Verdict: {v['verdict']}")
            lines.append(f"  Reasoning: {v['reasoning'][:300]}")
            if v.get("ai_disagreement"):
                lines.append(f"  AI disagreed: {v['ai_disagreement'][:300]}")
            lines.append("")

        lines.append("=== END RESTART RECOVERY ===")
        return "\n".join(lines)

    # ── Internal helpers ──────────────────────────────────────────

    def _current_phase(self, plan_id: str) -> Optional[Phase]:
        row = self.db.execute(
            "SELECT * FROM loop_phases WHERE plan_id=? AND status='active' "
            "ORDER BY sequence LIMIT 1",
            (plan_id,),
        ).fetchone()
        return Phase.from_row(dict(row)) if row else None

    def _get_phases(self, plan_id: str) -> list[Phase]:
        rows = self.db.execute(
            "SELECT * FROM loop_phases WHERE plan_id=? ORDER BY sequence",
            (plan_id,),
        ).fetchall()
        return [Phase.from_row(dict(r)) for r in rows]

    def _advance_phase(self, plan_id: str, current: Phase) -> dict:
        """Advance to the next phase. Returns info about the transition."""
        current.status = PhaseStatus.PASSED
        current.updated_at = _now()
        self.db.execute(
            "UPDATE loop_phases SET status='passed', updated_at=? WHERE phase_id=?",
            (current.updated_at, current.phase_id),
        )

        # Find next pending phase
        next_row = self.db.execute(
            "SELECT * FROM loop_phases WHERE plan_id=? AND status='pending' "
            "ORDER BY sequence LIMIT 1",
            (plan_id,),
        ).fetchone()

        if next_row:
            next_phase = Phase.from_row(dict(next_row))
            next_phase.status = PhaseStatus.ACTIVE
            next_phase.updated_at = _now()
            self.db.execute(
                "UPDATE loop_phases SET status='active', updated_at=? WHERE phase_id=?",
                (next_phase.updated_at, next_phase.phase_id),
            )
            self.db.execute(
                "UPDATE loop_plans SET updated_at=? WHERE plan_id=?",
                (_now(), plan_id),
            )
            self.db.commit()
            return {
                "advanced": True,
                "from_phase": current.name,
                "to_phase": next_phase.name,
                "to_phase_goal": next_phase.goal,
                "to_phase_criteria": next_phase.pass_criteria,
                "remaining_phases": self.db.execute(
                    "SELECT COUNT(*) FROM loop_phases WHERE plan_id=? AND status='pending'",
                    (plan_id,),
                ).fetchone()[0],
            }
        else:
            # All phases done — complete the plan
            self.complete_plan(plan_id, "all phases passed")
            return {
                "advanced": False,
                "plan_completed": True,
                "message": "All phases passed. Plan complete.",
            }

    def _write_cycle(self, record: CycleRecord):
        row = record.to_row()
        cols = ", ".join(row.keys())
        placeholders = ", ".join(["?"] * len(row))
        self.db.execute(
            f"INSERT INTO loop_cycles ({cols}) VALUES ({placeholders})",
            list(row.values()),
        )
        self.db.commit()

    def _write_modification(self, plan_id: str, phase_id: Optional[str],
                            action: str, reason: str, detail: dict):
        self.db.execute(
            "INSERT INTO loop_modifications "
            "(mod_id, plan_id, phase_id, action, reason, detail, created_at) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (f"mod-{_uid()}", plan_id, phase_id, action, reason,
             json.dumps(detail), _now()),
        )

    def _plan_status(self, plan_id: str) -> dict:
        plan_row = self.db.execute(
            "SELECT * FROM loop_plans WHERE plan_id=?", (plan_id,)
        ).fetchone()
        if not plan_row:
            return {"error": f"plan {plan_id} not found"}

        phases = self._get_phases(plan_id)
        current = next((p for p in phases if p.status == PhaseStatus.ACTIVE), None)

        total_iters = sum(p.iteration for p in phases)

        state = LoopState(
            plan_id=plan_id,
            goal=plan_row["goal"],
            plan_file=plan_row["plan_file"],
            status=PlanStatus(plan_row["status"]),
            phases=phases,
            current_phase=current,
            total_iterations=total_iters,
            created_at=plan_row["created_at"],
            updated_at=plan_row["updated_at"],
        )

        return {
            "plan_id": plan_id,
            "goal": state.goal,
            "status": state.status.value,
            "total_iterations": total_iters,
            "phase_count": len(phases),
            "phases_passed": sum(1 for p in phases if p.status == PhaseStatus.PASSED),
            "phases_remaining": sum(1 for p in phases if p.status in (PhaseStatus.PENDING, PhaseStatus.ACTIVE)),
            "current_phase": {
                "name": current.name,
                "goal": current.goal,
                "iteration": current.iteration,
                "pivot_count": current.pivot_count,
                "pass_criteria": current.pass_criteria,
                "gates": current.gates,
            } if current else None,
            "summary": state.summary(),
        }
