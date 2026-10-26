"""Four loop_engine tools — Hermes registry compatible.

In a real fork: this file goes to tools/loop_engine.py and registers
via tools/registry.py at import time. The toolset entry goes in toolsets.py.

Tool schemas follow Hermes JSON Schema convention. Handlers take (args, **kw).
"""

from __future__ import annotations
import json
import time
from typing import Callable

TOOLSET_ENTRY = {
    "loop_engine": {
        "description": "Deliberate execution loop tools",
        "tools": ["loop_eval", "loop_plan", "loop_status", "loop_pivot"],
    }
}

LOOP_EVAL_SCHEMA = {
    "name": "loop_eval",
    "description": (
        "Record structured observations about the current state. "
        "Use this at the start of a work cycle to document what you see, "
        "what's blocking progress, and your confidence level. "
        "The record persists across restarts."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "observations": {
                "type": "string",
                "description": "What you observe about the current state.",
            },
            "blockers": {
                "type": "string",
                "description": "What's preventing progress, if anything.",
                "default": "",
            },
            "confidence": {
                "type": "number",
                "description": "Your confidence in the path forward (0.0 to 1.0).",
                "minimum": 0.0,
                "maximum": 1.0,
                "default": 0.5,
            },
        },
        "required": ["observations"],
    },
}

LOOP_PLAN_SCHEMA = {
    "name": "loop_plan",
    "description": (
        "Record your intended action before executing it. "
        "This creates a structured record of your reasoning. "
        "Optional — skip it when the action is obvious."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "description": "What you plan to do next.",
            },
            "reasoning": {
                "type": "string",
                "description": "Why this action, and what alternatives you considered.",
            },
            "phase": {
                "type": "string",
                "description": "Which phase this action serves (auto-filled if phases are active).",
                "default": "",
            },
        },
        "required": ["action", "reasoning"],
    },
}

LOOP_STATUS_SCHEMA = {
    "name": "loop_status",
    "description": (
        "Query your own loop state: current phase, cycle count, "
        "recent verdicts, and pivot history. Use this after a restart "
        "or memory reset to recover context."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "goal_id": {
                "type": "string",
                "description": "The goal to query. Defaults to the active goal.",
                "default": "",
            },
            "include_cycles": {
                "type": "boolean",
                "description": "Include recent cycle records in the response.",
                "default": True,
            },
        },
        "required": [],
    },
}

LOOP_PIVOT_SCHEMA = {
    "name": "loop_pivot",
    "description": (
        "Request a phase pivot: the current approach isn't working, "
        "try a different one. Records the reason and resets the phase "
        "for another attempt. The pivot count is visible to the judge."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "reason": {
                "type": "string",
                "description": "Why the current approach failed and what to try instead.",
            },
        },
        "required": ["reason"],
    },
}

ALL_SCHEMAS = [LOOP_EVAL_SCHEMA, LOOP_PLAN_SCHEMA, LOOP_STATUS_SCHEMA, LOOP_PIVOT_SCHEMA]


def make_handlers(phase_manager, get_active_goal_state):
    """Create tool handlers bound to a PhaseManager and goal state accessor.

    get_active_goal_state() should return (goal_id, PhasedGoalState) or (None, None).

    In the real fork, these bind to GoalManager.active_goal and the session's
    PhaseManager instance.
    """
    from .goal_phases import CycleRecord

    def handle_loop_eval(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        phase_idx = state.current_phase_index if state.has_phases else 0
        state.cycle_count += 1
        record = CycleRecord(
            goal_id=goal_id,
            phase_index=phase_idx,
            cycle_num=state.cycle_count,
            step="evaluate",
            eval_json=json.dumps({
                "observations": args["observations"],
                "blockers": args.get("blockers", ""),
                "confidence": args.get("confidence", 0.5),
            }),
        )
        phase_manager.record_cycle(record)
        current = state.current_phase
        return {
            "recorded": True,
            "cycle": state.cycle_count,
            "phase": current.name if current else "none",
            "phase_criteria": current.criteria if current else "",
        }

    def handle_loop_plan(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        phase_idx = state.current_phase_index if state.has_phases else 0
        record = CycleRecord(
            goal_id=goal_id,
            phase_index=phase_idx,
            cycle_num=state.cycle_count,
            step="plan",
            plan_json=json.dumps({
                "action": args["action"],
                "reasoning": args["reasoning"],
                "phase": args.get("phase", state.current_phase.name if state.current_phase else ""),
            }),
        )
        phase_manager.record_cycle(record)
        return {
            "recorded": True,
            "cycle": state.cycle_count,
            "action": args["action"],
        }

    def handle_loop_status(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        status = phase_manager.get_status(goal_id, state)
        if not args.get("include_cycles", True):
            status.pop("recent_cycles", None)
        return status

    def handle_loop_pivot(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        phase_manager.pivot_phase(goal_id, state, args["reason"])
        return {
            "pivoted": True,
            "phase": state.current_phase.name if state.current_phase else "none",
            "pivot_count": state.pivot_count,
            "reason": args["reason"],
        }

    return {
        "loop_eval": handle_loop_eval,
        "loop_plan": handle_loop_plan,
        "loop_status": handle_loop_status,
        "loop_pivot": handle_loop_pivot,
    }


def register_tools(registry, phase_manager, get_active_goal_state):
    """Register all four tools with a Hermes-compatible registry.

    In the real fork:
        from tools.registry import registry
        register_tools(registry, phase_manager, get_active_goal_state)
    """
    handlers = make_handlers(phase_manager, get_active_goal_state)
    for schema in ALL_SCHEMAS:
        registry.register(
            name=schema["name"],
            toolset="loop_engine",
            schema=schema,
            handler=handlers[schema["name"]],
            emoji="🔄",
        )
