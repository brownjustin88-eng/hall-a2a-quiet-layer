"""Phase-aware GoalManager extensions.

In a real Hermes fork, these become methods on GoalManager in goals.py.
Here they operate on GoalState-compatible dicts and the loop schema tables.

The AI chooses to use phases. A goal without phases works exactly as before.
One individual, one continuous history. Nothing here supervises or enforces.
"""

from __future__ import annotations
import json
import os
import subprocess
import tempfile
import time
import sqlite3
from dataclasses import dataclass, field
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
    ai_agrees: Optional[bool] = None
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
class ModificationRecord:
    goal_id: str
    kind: str
    detail_json: str = "{}"
    phase_index: int | None = None
    individual: str = ""
    reason: str = ""
    timestamp: float = 0.0


@dataclass
class PhasedGoalState:
    """Extension fields that sit alongside Hermes GoalState."""
    phases: list[PhaseSpec] = field(default_factory=list)
    current_phase_index: int = 0
    pivot_count: int = 0
    cycle_count: int = 0
    checkin_interval: int = 20
    wait_timeout: int = 1800
    wait_renewal: bool = False
    last_activity_time: float = 0.0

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
            "last_activity_time": self.last_activity_time,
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
            last_activity_time=d.get("last_activity_time", 0.0),
        )


class PhaseManager:
    """Manages phase lifecycle, cycle records, and modifications in sqlite."""

    def __init__(self, conn: sqlite3.Connection, embedding_provider=None):
        self.conn = conn
        self.embedding_provider = embedding_provider

    # --- Phase lifecycle ---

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
        return PhasedGoalState(phases=specs, current_phase_index=0,
                               last_activity_time=now)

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

    def add_phase(self, goal_id: str, state: PhasedGoalState,
                  spec: PhaseSpec, at_index: int | None = None) -> int:
        """Insert a new phase. Default: after current phase."""
        if at_index is None:
            at_index = state.current_phase_index + 1
        at_index = max(0, min(at_index, len(state.phases)))
        for i in range(len(state.phases) - 1, at_index - 1, -1):
            self.conn.execute(
                "UPDATE loop_phases SET phase_index = ? "
                "WHERE goal_id = ? AND phase_index = ?",
                (i + 1, goal_id, i),
            )
        self.conn.execute(
            "INSERT INTO loop_phases "
            "(goal_id, phase_index, name, criteria, gates_json, status) "
            "VALUES (?, ?, ?, ?, ?, 'pending')",
            (goal_id, at_index, spec.name, spec.criteria, json.dumps(spec.gates)),
        )
        state.phases.insert(at_index, spec)
        if at_index <= state.current_phase_index:
            state.current_phase_index += 1
        self.record_modification(ModificationRecord(
            goal_id=goal_id, kind="add_phase", phase_index=at_index,
            detail_json=json.dumps({"name": spec.name, "criteria": spec.criteria}),
        ))
        self.conn.commit()
        return at_index

    def skip_phase(self, goal_id: str, state: PhasedGoalState,
                   reason: str) -> bool:
        """Skip the current phase. Returns False if on final phase."""
        if state.is_final_phase:
            return False
        now = time.time()
        skipped_index = state.current_phase_index
        self.conn.execute(
            "UPDATE loop_phases SET status = 'skipped', completed_at = ? "
            "WHERE goal_id = ? AND phase_index = ?",
            (now, goal_id, skipped_index),
        )
        state.current_phase_index += 1
        self.conn.execute(
            "UPDATE loop_phases SET status = 'active', started_at = ? "
            "WHERE goal_id = ? AND phase_index = ?",
            (now, goal_id, state.current_phase_index),
        )
        self.record_modification(ModificationRecord(
            goal_id=goal_id, kind="skip_phase", phase_index=skipped_index,
            detail_json=json.dumps({"reason": reason}),
        ))
        self.conn.commit()
        return True

    def pivot_phase(self, goal_id: str, state: PhasedGoalState, reason: str) -> None:
        now = time.time()
        state.pivot_count += 1
        state.cycle_count += 1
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
        self.record_modification(ModificationRecord(
            goal_id=goal_id, kind="pivot", phase_index=state.current_phase_index,
            detail_json=json.dumps({"reason": reason}),
        ))
        self.conn.commit()

    # --- Cycle records ---

    def record_cycle(self, record: CycleRecord) -> int:
        if record.timestamp == 0.0:
            record.timestamp = time.time()
        ai_agrees_val = None
        if record.ai_agrees is not None:
            ai_agrees_val = 1 if record.ai_agrees else 0
        cur = self.conn.execute(
            "INSERT INTO loop_cycles "
            "(goal_id, phase_index, cycle_num, step, eval_json, plan_json, "
            " result_json, verdict, insight, is_live, ai_agrees, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (record.goal_id, record.phase_index, record.cycle_num,
             record.step, record.eval_json, record.plan_json,
             record.result_json, record.verdict, record.insight,
             1 if record.is_live else 0, ai_agrees_val, record.timestamp),
        )
        self.conn.commit()
        return cur.lastrowid

    # --- Insights ---

    def record_insight(self, record: InsightRecord,
                       embedding_provider=None) -> int:
        if record.timestamp == 0.0:
            record.timestamp = time.time()
        provider = embedding_provider or self.embedding_provider
        embedding_blob = None
        if provider is not None:
            vec = provider.encode(record.insight)
            if vec is not None:
                from .embeddings import embedding_to_blob
                embedding_blob = embedding_to_blob(vec)
        cur = self.conn.execute(
            "INSERT INTO loop_insights "
            "(goal_id, phase_name, insight, tags, is_live, superseded_by, "
            " embedding, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            (record.goal_id, record.phase_name, record.insight,
             json.dumps(record.tags), 1 if record.is_live else 0,
             record.superseded_by, embedding_blob, record.timestamp),
        )
        self.conn.commit()
        return cur.lastrowid

    def _vector_search(self, rows: list[dict], query: str,
                       provider, limit: int = None) -> list[dict]:
        """Re-rank rows by cosine similarity to query embedding."""
        from .embeddings import cosine_similarity, blob_to_embedding
        query_vec = provider.encode(query)
        if query_vec is None:
            return rows
        scored = []
        for row in rows:
            emb = row.get("embedding")
            if emb is not None:
                row_vec = blob_to_embedding(emb)
                score = cosine_similarity(query_vec, row_vec)
            else:
                score = 0.0
            row_copy = dict(row)
            row_copy["similarity"] = score
            scored.append(row_copy)
        scored.sort(key=lambda r: r["similarity"], reverse=True)
        if limit is not None:
            scored = scored[:limit]
        return scored

    def get_insights(self, goal_id: str = None, tags: list[str] = None,
                     live_only: bool = False, active_only: bool = True,
                     query: str = None, limit: int = None,
                     after_id: int = None,
                     embedding_provider=None) -> list[dict]:
        provider = embedding_provider or self.embedding_provider
        use_vector = provider is not None and query is not None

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
                params.append('%"' + tag + '"%')
            clauses.append("(" + " OR ".join(tag_clauses) + ")")
        if query and not use_vector:
            clauses.append("insight LIKE ?")
            params.append(f"%{query}%")
        if after_id is not None:
            clauses.append("id < ?")
            params.append(after_id)
        where = "WHERE " + " AND ".join(clauses) if clauses else ""

        if use_vector:
            rows = self.conn.execute(
                f"SELECT * FROM loop_insights {where} ORDER BY id DESC",
                params,
            ).fetchall()
            rows = [dict(r) for r in rows]
            return self._vector_search(rows, query, provider, limit=limit)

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
                                query: str = None, tags: list[str] = None,
                                limit: int = None,
                                after_id: int = None,
                                embedding_provider=None) -> list[dict]:
        provider = embedding_provider or self.embedding_provider
        use_vector = provider is not None and query is not None

        clauses: list[str] = []
        params: list = []
        if exclude_goal_id:
            clauses.append("goal_id != ?")
            params.append(exclude_goal_id)
        if live_only:
            clauses.append("is_live = 1")
        if active_only:
            clauses.append("superseded_by IS NULL")
        if tags:
            tag_clauses = []
            for tag in tags:
                tag_clauses.append("tags LIKE ?")
                params.append('%"' + tag + '"%')
            clauses.append("(" + " OR ".join(tag_clauses) + ")")
        if query and not use_vector:
            clauses.append("insight LIKE ?")
            params.append(f"%{query}%")
        if after_id is not None:
            clauses.append("id < ?")
            params.append(after_id)
        where = "WHERE " + " AND ".join(clauses) if clauses else ""

        if use_vector:
            rows = self.conn.execute(
                f"SELECT * FROM loop_insights {where} ORDER BY id DESC",
                params,
            ).fetchall()
            rows = [dict(r) for r in rows]
            return self._vector_search(rows, query, provider, limit=limit)

        limit_sql = ""
        if limit is not None:
            limit_sql = " LIMIT ?"
            params.append(limit)
        rows = self.conn.execute(
            f"SELECT * FROM loop_insights {where} ORDER BY id DESC{limit_sql}",
            params,
        ).fetchall()
        return [dict(r) for r in rows]

    def supersede_insight(self, old_id: int, new_insight: str,
                         tags: list[str] = None, goal_id: str = "",
                         phase_name: str = "", is_live: bool = True) -> int:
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

    # --- Modifications audit log ---

    def record_modification(self, record: ModificationRecord) -> int:
        if record.timestamp == 0.0:
            record.timestamp = time.time()
        cur = self.conn.execute(
            "INSERT INTO loop_modifications "
            "(goal_id, phase_index, kind, detail_json, individual, reason, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (record.goal_id, record.phase_index, record.kind,
             record.detail_json, record.individual, record.reason,
             record.timestamp),
        )
        return cur.lastrowid

    def get_modifications(self, goal_id: str, limit: int = 20) -> list[dict]:
        rows = self.conn.execute(
            "SELECT * FROM loop_modifications WHERE goal_id = ? "
            "ORDER BY timestamp DESC LIMIT ?",
            (goal_id, limit),
        ).fetchall()
        return [dict(r) for r in rows]

    # --- Gate runner ---

    def run_gates(self, goal_id: str, state: PhasedGoalState,
                  timeout: int = 60, output_dir: str = None) -> list[dict]:
        """Run the current phase's gate commands and return results.

        Gates never kill a running process. When timeout is reached,
        the gate reports 'still_running' and lets the AI decide.
        This is a check-in, not a cancellation.

        Output goes to a file (not pipes) so long-running gates
        never deadlock on the 64KB pipe buffer.
        """
        current = state.current_phase
        if not current or not current.gates:
            return []
        if output_dir is None:
            output_dir = tempfile.gettempdir()
        os.makedirs(output_dir, exist_ok=True)
        results = []
        for gate_cmd in current.gates:
            out_path = os.path.join(
                output_dir,
                f"gate_{goal_id}_{int(time.time())}_{os.getpid()}.log",
            )
            out_file = open(out_path, "w")
            proc = subprocess.Popen(
                gate_cmd, shell=True,
                stdout=out_file, stderr=subprocess.STDOUT,
                text=True,
            )
            try:
                proc.wait(timeout=timeout)
                out_file.close()
                with open(out_path, "r") as f:
                    output = f.read()
                results.append({
                    "command": gate_cmd,
                    "passed": proc.returncode == 0,
                    "returncode": proc.returncode,
                    "output": output[-2000:] if output else "",
                    "output_path": out_path,
                })
            except subprocess.TimeoutExpired:
                out_file.close()
                results.append({
                    "command": gate_cmd,
                    "passed": False,
                    "still_running": True,
                    "pid": proc.pid,
                    "returncode": None,
                    "output_path": out_path,
                    "note": (
                        f"Gate still running after {timeout}s. "
                        f"Process {proc.pid} is alive. "
                        f"Output collecting at {out_path}. "
                        f"Use check_gate_pid({proc.pid}, '{out_path}') to check later."
                    ),
                })
        return results

    @staticmethod
    def check_gate_pid(pid: int, output_path: str = None,
                       tail_bytes: int = 4000) -> dict:
        """Check whether a previously-started gate process has finished.

        Returns pid, alive status, exit code (if finished), and
        the tail of the output file. The AI decides when to call this.
        """
        import signal
        alive = True
        returncode = None
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            alive = False
        except PermissionError:
            pass

        if not alive:
            try:
                _, status = os.waitpid(pid, os.WNOHANG)
                if os.WIFEXITED(status):
                    returncode = os.WEXITSTATUS(status)
            except ChildProcessError:
                returncode = None

        output_tail = ""
        if output_path and os.path.exists(output_path):
            try:
                size = os.path.getsize(output_path)
                with open(output_path, "r") as f:
                    if size > tail_bytes:
                        f.seek(size - tail_bytes)
                        f.readline()
                    output_tail = f.read()
            except OSError:
                output_tail = "(could not read output file)"

        result = {
            "pid": pid,
            "alive": alive,
            "returncode": returncode,
        }
        if output_path:
            result["output_path"] = output_path
            result["output_tail"] = output_tail[-2000:] if output_tail else ""
        if not alive and returncode is not None:
            result["passed"] = returncode == 0
        return result

    # --- Recovery ---

    def restart_context(self, goal_id: str, state: PhasedGoalState) -> str:
        """Generate prose continuation context for reconnection.

        This isn't recovery — it's continuation. The context tells the
        reconnecting session what phase it's on, what it was about to do,
        what it last observed, and what notes it left for itself.
        """
        parts = []
        current = state.current_phase
        if current:
            parts.append(
                f"Phase {state.current_phase_index + 1} of {len(state.phases)} "
                f"({current.name}), cycle {state.cycle_count}."
            )
            if current.criteria:
                parts.append(f"Criteria: {current.criteria}")
        else:
            parts.append(f"No phases active, cycle {state.cycle_count}.")

        if state.pivot_count > 0:
            parts.append(f"{state.pivot_count} pivot(s) so far.")

        cycles = self.get_cycles(goal_id, limit=3)
        if cycles:
            last = cycles[0]
            if last.get("eval_json"):
                try:
                    ev = json.loads(last["eval_json"])
                    obs = ev.get("observations", "")
                    conf = ev.get("confidence", "?")
                    parts.append(f'Last eval: "{obs[:200]}" (confidence {conf})')
                except (json.JSONDecodeError, TypeError):
                    pass
            if last.get("plan_json"):
                try:
                    pl = json.loads(last["plan_json"])
                    action = pl.get("action", "")
                    reasoning = pl.get("reasoning", "")
                    if action:
                        parts.append(f'Last plan: "{action[:200]}"')
                        if reasoning:
                            parts.append(f'(because: "{reasoning[:150]}")')
                except (json.JSONDecodeError, TypeError):
                    pass
            # Check if there's a more recent plan in the last few cycles
            for cyc in cycles[1:]:
                if cyc.get("plan_json") and not last.get("plan_json"):
                    try:
                        pl = json.loads(cyc["plan_json"])
                        action = pl.get("action", "")
                        if action:
                            parts.append(f'Previous plan: "{action[:200]}"')
                            break
                    except (json.JSONDecodeError, TypeError):
                        pass

        # Recent notes — the free-form context left for yourself
        notes = self.get_insights(goal_id=goal_id, tags=["note"], limit=3)
        if notes:
            note_texts = [n["insight"][:100] for n in notes]
            parts.append(f"Recent notes: {'; '.join(note_texts)}")

        insights = self.get_insights(goal_id=goal_id)
        cross = self.get_cross_task_insights(exclude_goal_id=goal_id)
        if insights or cross:
            parts.append(
                f"{len(insights)} insight(s) this task"
                + (f", {len(cross)} from prior tasks." if cross else ".")
            )

        mods = self.get_modifications(goal_id, limit=3)
        if mods:
            parts.append(f"Recent changes: {', '.join(m['kind'] for m in mods)}.")

        phases = self.get_phases(goal_id)
        completed = [p for p in phases if p.status == "completed"]
        skipped = [p for p in phases if p.status == "skipped"]
        if completed:
            parts.append(f"Completed: {', '.join(p.name for p in completed)}.")
        if skipped:
            parts.append(f"Skipped: {', '.join(p.name for p in skipped)}.")

        return " ".join(parts)

    # --- Cycles and status ---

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
