"""Entry point for a live deliberate-loop session.

Wires PhaseManager + tool handlers to a sqlite DB and provides
a programmatic API. In a real Hermes fork this wiring happens in
the session startup code; here it's standalone.

Usage:
    session = create_session("my-goal", db_path="loop.db")
    session.run_tool("loop_eval", {"observations": "starting fresh", "confidence": 0.3})
    session.run_tool("loop_status", {})

Or load from a plan file:
    session = create_session("my-goal", plan_path="plan.yaml")
"""

from __future__ import annotations
import json
import os
from dataclasses import dataclass, field
from typing import Optional

from .schema import init_loop_db
from .goal_phases import PhaseSpec, PhasedGoalState, PhaseManager
from .tools import make_handlers, ALL_SCHEMAS, TOOLSET_ENTRY


@dataclass
class LiveSession:
    """A live loop session bound to a goal and a database."""
    goal_id: str
    db_path: str
    pm: PhaseManager = field(repr=False)
    state: PhasedGoalState = field(repr=False)
    handlers: dict = field(repr=False)

    def run_tool(self, tool_name: str, args: dict) -> dict:
        """Run a loop tool by name. Returns the tool's result dict."""
        if tool_name not in self.handlers:
            return {"error": f"Unknown tool: {tool_name}",
                    "available": list(self.handlers.keys())}
        return self.handlers[tool_name](args)

    def status(self) -> dict:
        """Shorthand for loop_status."""
        return self.run_tool("loop_status", {})

    def eval(self, observations: str, **kw) -> dict:
        """Shorthand for loop_eval."""
        kw["observations"] = observations
        return self.run_tool("loop_eval", kw)

    def plan(self, action: str, reasoning: str, **kw) -> dict:
        """Shorthand for loop_plan."""
        kw["action"] = action
        kw["reasoning"] = reasoning
        return self.run_tool("loop_plan", kw)

    def insight(self, text: str = None, query: str = None, **kw) -> dict:
        """Record or search insights."""
        if query:
            kw["query"] = query
        elif text:
            kw["insight"] = text
        return self.run_tool("loop_insight", kw)

    def pivot(self, reason: str) -> dict:
        """Shorthand for loop_pivot."""
        return self.run_tool("loop_pivot", {"reason": reason})

    def add_phase(self, name: str, criteria: str = "", **kw) -> dict:
        """Shorthand for loop_add_phase."""
        kw["name"] = name
        kw["criteria"] = criteria
        return self.run_tool("loop_add_phase", kw)

    def skip_phase(self, reason: str) -> dict:
        """Shorthand for loop_skip_phase."""
        return self.run_tool("loop_skip_phase", {"reason": reason})

    def gate_check(self, timeout: int = 60) -> dict:
        """Shorthand for loop_gate_check."""
        return self.run_tool("loop_gate_check", {"timeout": timeout})

    def recovery_brief(self) -> str:
        """Get the restart recovery prose."""
        return self.pm.restart_context(self.goal_id, self.state)

    @property
    def current_phase(self) -> Optional[str]:
        p = self.state.current_phase
        return p.name if p else None

    @property
    def cycle_count(self) -> int:
        return self.state.cycle_count

    @property
    def tools(self) -> list[str]:
        return list(self.handlers.keys())

    def close(self):
        """Close the database connection."""
        self.pm.conn.close()


def create_session(
    goal_id: str,
    db_path: str = "loop.db",
    phases: list[dict | PhaseSpec] | None = None,
    plan_path: str | None = None,
    settings: dict | None = None,
) -> LiveSession:
    """Create a new live session.

    Args:
        goal_id: Unique identifier for this goal.
        db_path: Path to sqlite database (created if needed).
        phases: List of phase dicts or PhaseSpec objects.
        plan_path: Path to a YAML/JSON plan file (alternative to phases).
        settings: Optional dict with checkin_interval, wait_timeout, wait_renewal.

    Returns:
        A LiveSession ready to use.
    """
    conn = init_loop_db(db_path)
    pm = PhaseManager(conn)

    if plan_path:
        from .plan_loader import load_plan
        plan = load_plan(plan_path)
        specs = plan["phases"]
        plan_settings = plan.get("settings", {})
        if settings:
            plan_settings.update(settings)
        settings = plan_settings
    elif phases:
        specs = []
        for p in phases:
            if isinstance(p, PhaseSpec):
                specs.append(p)
            elif isinstance(p, dict):
                specs.append(PhaseSpec(**p))
            elif isinstance(p, str):
                specs.append(PhaseSpec(name=p))
            else:
                raise ValueError(f"Invalid phase: {p}")
    else:
        specs = [PhaseSpec("main")]

    state = pm.init_phases(goal_id, specs)

    if settings:
        if "checkin_interval" in settings:
            state.checkin_interval = settings["checkin_interval"]
        if "wait_timeout" in settings:
            state.wait_timeout = settings["wait_timeout"]
        if "wait_renewal" in settings:
            state.wait_renewal = settings["wait_renewal"]

    handlers = make_handlers(pm, lambda: (goal_id, state))

    return LiveSession(
        goal_id=goal_id,
        db_path=db_path,
        pm=pm,
        state=state,
        handlers=handlers,
    )


def resume_session(
    goal_id: str,
    db_path: str = "loop.db",
) -> LiveSession:
    """Resume an existing session from its database.

    Reconstructs PhasedGoalState from the database tables.
    Call session.recovery_brief() to get the prose summary.
    """
    conn = init_loop_db(db_path)
    pm = PhaseManager(conn)

    phases_db = pm.get_phases(goal_id)
    if not phases_db:
        raise ValueError(f"No phases found for goal '{goal_id}' in {db_path}")

    specs = [PhaseSpec(name=p.name, criteria=p.criteria, gates=p.gates)
             for p in phases_db]

    current_idx = 0
    for p in phases_db:
        if p.status == "active":
            current_idx = p.phase_index
            break

    cycles = pm.get_cycles(goal_id, limit=1)
    cycle_count = cycles[0]["cycle_num"] if cycles else 0

    pivot_rows = conn.execute(
        "SELECT COUNT(*) FROM loop_cycles WHERE goal_id = ? AND step = 'pivot'",
        (goal_id,),
    ).fetchone()
    pivot_count = pivot_rows[0] if pivot_rows else 0

    last_ts = cycles[0]["timestamp"] if cycles else 0.0

    state = PhasedGoalState(
        phases=specs,
        current_phase_index=current_idx,
        pivot_count=pivot_count,
        cycle_count=cycle_count,
        last_activity_time=last_ts,
    )

    handlers = make_handlers(pm, lambda: (goal_id, state))

    return LiveSession(
        goal_id=goal_id,
        db_path=db_path,
        pm=pm,
        state=state,
        handlers=handlers,
    )
