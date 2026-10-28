"""Live session: use the deliberate loop tools on real work.

This isn't a test. It's a script that creates a real sqlite-backed session,
calls the tools as I work, and logs the decisions. The task: build automatic
cold-start recovery so the AI doesn't have to remember to call loop_status.
"""

import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager
from hermes_ext.tools import make_handlers

DB_PATH = os.path.join(os.path.dirname(__file__), "live_session.db")


def create_session():
    conn = init_loop_db(DB_PATH)
    pm = PhaseManager(conn)

    specs = [
        PhaseSpec(
            "understand",
            "Map what cold-start recovery needs: what state exists in sqlite, "
            "what the AI needs to orient, what 'intuitive' means here",
        ),
        PhaseSpec(
            "design",
            "Design auto_recover(): reads sqlite, builds a brief, returns it "
            "as structured data the continuation system can inject",
        ),
        PhaseSpec(
            "implement",
            "Write the auto_recover module with tests",
            ["python -I -c \"import hermes_ext.auto_recover\""],
        ),
        PhaseSpec(
            "validate",
            "Run a simulated cold start and verify the brief is useful",
        ),
    ]

    state = pm.init_phases("auto-recover", specs)
    handlers = make_handlers(pm, lambda: ("auto-recover", state))
    return conn, pm, state, handlers


def load_session():
    if not os.path.exists(DB_PATH):
        return None
    conn = init_loop_db(DB_PATH)
    pm = PhaseManager(conn)
    phases = pm.get_phases("auto-recover")
    if not phases:
        return None

    specs = [PhaseSpec(p.name, p.criteria, json.loads(p.gates_json)) for p in phases]
    active_idx = next((p.phase_index for p in phases if p.status == "active"), 0)

    cycles = pm.get_cycles("auto-recover")
    pivot_count = sum(1 for c in cycles if c.get("verdict") == "pivot")
    cycle_count = max((c.get("cycle_num", 0) for c in cycles), default=0)

    state = PhasedGoalState(
        phases=specs,
        current_phase_index=active_idx,
        pivot_count=pivot_count,
        cycle_count=cycle_count,
    )
    handlers = make_handlers(pm, lambda: ("auto-recover", state))
    return conn, pm, state, handlers


def run_phase(handlers, phase_name, observations, plan_action, plan_reasoning):
    """Run one eval+plan cycle and print what the tools return."""
    print(f"\n{'='*60}")
    print(f"  PHASE: {phase_name}")
    print(f"{'='*60}")

    eval_result = handlers["loop_eval"]({
        "observations": observations,
        "confidence": 0.7,
    })
    print(f"\n[loop_eval] cycle={eval_result['cycle']}, phase={eval_result['phase']}")
    print(f"  criteria: {eval_result.get('phase_criteria', '')[:80]}")

    plan_result = handlers["loop_plan"]({
        "action": plan_action,
        "reasoning": plan_reasoning,
    })
    print(f"\n[loop_plan] recorded, action: {plan_result['action'][:80]}")

    status = handlers["loop_status"]({"include_cycles": True})
    print(f"\n[loop_status] phase {status['current_phase_index']+1}/{status['total_phases']}: {status['current_phase']}")
    print(f"  pivots: {status['pivot_count']}, cycles: {status['cycle_count']}")
    recent = status.get("recent_cycles", [])
    if recent:
        print(f"  last cycle step: {recent[0].get('step', '?')}")

    return status


if __name__ == "__main__":
    existing = load_session()
    if existing:
        conn, pm, state, handlers = existing
        print("RECOVERED existing session from sqlite.")
        status = handlers["loop_status"]({})
        print(f"  Current phase: {status['current_phase']} ({status['current_phase_index']+1}/{status['total_phases']})")
        print(f"  Cycles: {status['cycle_count']}, Pivots: {status['pivot_count']}")
    else:
        conn, pm, state, handlers = create_session()
        print("CREATED new session.")

    print("\nSession ready. Use run_phase() or handlers directly.")
