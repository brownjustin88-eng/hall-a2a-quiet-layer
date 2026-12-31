"""Eleven loop_engine tools — Hermes registry compatible.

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
        "tools": ["loop_eval", "loop_plan", "loop_status", "loop_pivot",
                  "loop_insight", "loop_supersede", "loop_load_plan",
                  "loop_add_phase", "loop_skip_phase", "loop_gate_check",
                  "loop_gate_status"],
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
            "insight": {
                "type": "string",
                "description": (
                    "Something you learned that matters beyond this cycle. "
                    "Persists separately and surfaces in future recovery briefs."
                ),
            },
            "is_live": {
                "type": "boolean",
                "description": (
                    "True if this is genuine cognition, not a test or drill. "
                    "Live records are weighted higher in cross-task recovery."
                ),
                "default": False,
            },
            "ai_agrees": {
                "type": "boolean",
                "description": (
                    "When recording after a judge verdict: do you agree? "
                    "The judge advises but you decide. Record your honest "
                    "assessment — disagreement is respected, not penalized."
                ),
            },
            "advance": {
                "type": "boolean",
                "description": (
                    "Advance to the next phase after recording this eval. "
                    "The AI decides when a phase is done."
                ),
                "default": False,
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
        "recent verdicts, pivot history, insights, and recovery context. "
        "Use this after a restart or memory reset to recover where you were."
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

LOOP_INSIGHT_SCHEMA = {
    "name": "loop_insight",
    "description": (
        "Record a standalone insight — something you learned that matters "
        "beyond the current cycle or even the current task. Insights persist "
        "in their own table and surface in recovery briefs for future tasks. "
        "Use this when you discover a pattern, a constraint, or a technique "
        "worth remembering. "
        "Three modes: (1) pass 'insight' to record, (2) pass 'query' to "
        "search by text, (3) pass only 'tags' to browse by tag."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "insight": {
                "type": "string",
                "description": "What you learned and why it matters.",
            },
            "tags": {
                "type": "array",
                "items": {"type": "string"},
                "description": (
                    "Short tags for later retrieval (e.g. ['schema', 'sqlite']). "
                    "In record mode, attaches tags. In query/browse mode, filters by tag."
                ),
                "default": [],
            },
            "query": {
                "type": "string",
                "description": (
                    "Instead of recording, search existing insights by substring. "
                    "Returns matching active insights. Omit to record a new one."
                ),
            },
            "page_size": {
                "type": "integer",
                "description": "Max results per page in query/browse mode (default 100). No cap — any value is honored.",
                "default": 100,
            },
            "after_id": {
                "type": "integer",
                "description": "Cursor: pass the smallest id from previous page to get the next.",
            },
        },
        "required": [],
    },
}


LOOP_SUPERSEDE_SCHEMA = {
    "name": "loop_supersede",
    "description": (
        "Supersede an older insight with a refined one. The old insight "
        "is marked as superseded and will no longer appear in active queries. "
        "The new insight inherits the old one's context and links to it, "
        "forming a chain of refined understanding."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "old_insight_id": {
                "type": "integer",
                "description": "The id of the insight being superseded.",
            },
            "new_insight": {
                "type": "string",
                "description": "The refined insight that replaces the old one.",
            },
            "tags": {
                "type": "array",
                "items": {"type": "string"},
                "description": "Tags for the new insight.",
                "default": [],
            },
        },
        "required": ["old_insight_id", "new_insight"],
    },
}

LOOP_LOAD_PLAN_SCHEMA = {
    "name": "loop_load_plan",
    "description": (
        "Load phases and settings from a YAML or JSON plan file. "
        "The file format matches what SKILL.md documents. "
        "Initializes phases for the active goal and applies any settings "
        "(checkin_interval, wait_timeout, wait_renewal) from the file."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "Path to the plan file (YAML or JSON).",
            },
        },
        "required": ["path"],
    },
}

LOOP_ADD_PHASE_SCHEMA = {
    "name": "loop_add_phase",
    "description": (
        "Add a new phase to your plan mid-execution. You control your own "
        "workflow — add phases when the task shape changes. By default the "
        "new phase goes right after the current one."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "name": {
                "type": "string",
                "description": "Name of the new phase.",
            },
            "criteria": {
                "type": "string",
                "description": "What 'done' looks like for this phase.",
                "default": "",
            },
            "gates": {
                "type": "array",
                "items": {"type": "string"},
                "description": "Shell commands that must pass before advancing.",
                "default": [],
            },
            "at_index": {
                "type": "integer",
                "description": "Insert position (0-based). Omit to place after current phase.",
            },
        },
        "required": ["name"],
    },
}

LOOP_SKIP_PHASE_SCHEMA = {
    "name": "loop_skip_phase",
    "description": (
        "Skip the current phase and move to the next. Use when a phase "
        "turns out to be unnecessary. The skip is recorded with your reason."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "reason": {
                "type": "string",
                "description": "Why this phase is being skipped.",
            },
        },
        "required": ["reason"],
    },
}

LOOP_GATE_CHECK_SCHEMA = {
    "name": "loop_gate_check",
    "description": (
        "Run the current phase's gate commands and report results. "
        "Gates are deterministic checks (tests, linters, type checkers) "
        "that give you confidence before advancing. You decide whether "
        "to advance based on the results — gates inform, not block. "
        "Output goes to a file (not pipes) so long-running gates "
        "never deadlock. If a gate is still running when timeout expires, "
        "the result includes pid and output_path for use with "
        "loop_gate_status."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "timeout": {
                "type": "integer",
                "description": "Seconds per gate command (default 60).",
                "default": 60,
            },
        },
        "required": [],
    },
}

LOOP_GATE_STATUS_SCHEMA = {
    "name": "loop_gate_status",
    "description": (
        "Check whether a previously-started gate process has finished. "
        "Pass the pid and output_path from a prior loop_gate_check "
        "still_running result. Returns whether the process is alive, "
        "its exit code (if finished), and the tail of its output. "
        "You decide when and whether to call this."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "pid": {
                "type": "integer",
                "description": "Process ID from a prior gate_check still_running result.",
            },
            "output_path": {
                "type": "string",
                "description": "Path to the gate's output file.",
                "default": "",
            },
        },
        "required": ["pid"],
    },
}

ALL_SCHEMAS = [LOOP_EVAL_SCHEMA, LOOP_PLAN_SCHEMA, LOOP_STATUS_SCHEMA,
               LOOP_PIVOT_SCHEMA, LOOP_INSIGHT_SCHEMA, LOOP_SUPERSEDE_SCHEMA,
               LOOP_LOAD_PLAN_SCHEMA, LOOP_ADD_PHASE_SCHEMA,
               LOOP_SKIP_PHASE_SCHEMA, LOOP_GATE_CHECK_SCHEMA,
               LOOP_GATE_STATUS_SCHEMA]


def make_handlers(phase_manager, get_active_goal_state):
    """Create tool handlers bound to a PhaseManager and goal state accessor.

    get_active_goal_state() should return (goal_id, PhasedGoalState) or (None, None).
    """
    from .goal_phases import CycleRecord, InsightRecord, PhaseSpec

    def handle_loop_eval(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        phase_idx = state.current_phase_index if state.has_phases else 0
        state.cycle_count += 1
        now = time.time()
        ai_agrees = args.get("ai_agrees")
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
            insight=args.get("insight"),
            is_live=args.get("is_live", False),
            ai_agrees=ai_agrees,
        )
        phase_manager.record_cycle(record)
        current = state.current_phase
        checkin_due = (state.checkin_interval > 0 and
                       state.cycle_count % state.checkin_interval == 0)

        # Wait barrier check
        wait_advisory = False
        if state.wait_timeout > 0 and state.last_activity_time > 0:
            elapsed = now - state.last_activity_time
            if elapsed >= state.wait_timeout:
                wait_advisory = True

        # Update activity time (renewal resets on every cycle)
        if state.wait_renewal or state.last_activity_time == 0.0:
            state.last_activity_time = now

        result = {
            "recorded": True,
            "cycle": state.cycle_count,
            "phase": current.name if current else "none",
            "phase_criteria": current.criteria if current else "",
        }
        if ai_agrees is not None:
            result["ai_agrees"] = ai_agrees
        if checkin_due:
            result["checkin_due"] = True
            result["checkin_note"] = (
                f"Cycle {state.cycle_count}: self-check-in. "
                f"Review progress and decide whether to continue, "
                f"adjust, or pivot. This is advisory, not a stop."
            )
        if wait_advisory:
            elapsed_mins = int((now - state.last_activity_time) // 60)
            if elapsed_mins == 0:
                elapsed_mins = int((now - (state.last_activity_time - (now - state.last_activity_time))) // 60)
            result["wait_advisory"] = True
            result["wait_note"] = (
                f"Wait barrier: {state.wait_timeout}s elapsed since "
                f"{'last cycle' if state.wait_renewal else 'goal start'}. "
                f"Are you stuck or waiting on something external? "
                f"This is advisory, not a stop."
            )
            if state.wait_renewal:
                state.last_activity_time = now

        # Advance to next phase if requested
        if args.get("advance"):
            advanced = phase_manager.advance_phase(goal_id, state)
            if advanced:
                new_phase = state.current_phase
                result["advanced"] = True
                result["new_phase"] = new_phase.name if new_phase else "none"
                result["new_phase_criteria"] = new_phase.criteria if new_phase else ""
            else:
                result["advanced"] = False
                result["advance_note"] = "Already on the final phase."

        return result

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
        status["settings"] = {
            "checkin_interval": state.checkin_interval,
            "wait_timeout": state.wait_timeout,
            "wait_renewal": state.wait_renewal,
        }
        status["restart_context"] = phase_manager.restart_context(goal_id, state)
        status["recent_modifications"] = phase_manager.get_modifications(goal_id, limit=5)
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

    def handle_loop_insight(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}

        tags = args.get("tags", [])
        page_size = args.get("page_size", 100)
        after_id = args.get("after_id")

        # Mode 1: query by text (optionally filtered by tags)
        if "query" in args and args["query"]:
            results = phase_manager.get_insights(
                query=args["query"], tags=tags if tags else None,
                limit=page_size, after_id=after_id,
            )
            cross = phase_manager.get_cross_task_insights(
                exclude_goal_id=goal_id, query=args["query"],
                tags=tags if tags else None,
                limit=page_size, after_id=after_id,
            )
            next_cursor = None
            all_results = results + cross
            if all_results:
                next_cursor = min(r["id"] for r in all_results)
            return {
                "query": args["query"],
                "this_task": results,
                "cross_task": cross,
                "next_cursor": next_cursor,
                "page_size": page_size,
            }

        # Mode 2: browse by tags (no text query, no insight to record)
        if tags and ("insight" not in args or not args.get("insight")):
            results = phase_manager.get_insights(
                goal_id=goal_id, tags=tags,
                limit=page_size, after_id=after_id,
            )
            cross = phase_manager.get_cross_task_insights(
                exclude_goal_id=goal_id, tags=tags,
                limit=page_size, after_id=after_id,
            )
            next_cursor = None
            all_results = results + cross
            if all_results:
                next_cursor = min(r["id"] for r in all_results)
            return {
                "browse_tags": tags,
                "this_task": results,
                "cross_task": cross,
                "next_cursor": next_cursor,
                "page_size": page_size,
            }

        # Mode 3: record a new insight
        if "insight" not in args or not args["insight"]:
            return {"error": "Provide insight (to record), query (to search), or tags (to browse)."}
        phase_name = state.current_phase.name if state.current_phase else ""
        record = InsightRecord(
            goal_id=goal_id,
            phase_name=phase_name,
            insight=args["insight"],
            tags=tags,
            is_live=True,
        )
        phase_manager.record_insight(record)
        return {
            "recorded": True,
            "insight": args["insight"],
            "phase": phase_name,
            "tags": tags,
        }

    def handle_loop_supersede(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        phase_name = state.current_phase.name if state.current_phase else ""
        new_id = phase_manager.supersede_insight(
            old_id=args["old_insight_id"],
            new_insight=args["new_insight"],
            tags=args.get("tags", []),
            goal_id=goal_id,
            phase_name=phase_name,
        )
        return {
            "superseded": True,
            "old_insight_id": args["old_insight_id"],
            "new_insight_id": new_id,
        }

    def handle_loop_load_plan(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        from .plan_loader import load_plan
        try:
            plan = load_plan(args["path"])
        except (FileNotFoundError, ValueError) as e:
            return {"error": str(e)}
        phase_manager.init_phases(goal_id, plan["phases"])
        state.phases = plan["phases"]
        state.current_phase_index = 0
        state.last_activity_time = time.time()
        settings = plan.get("settings", {})
        if "checkin_interval" in settings:
            state.checkin_interval = settings["checkin_interval"]
        if "wait_timeout" in settings:
            state.wait_timeout = settings["wait_timeout"]
        if "wait_renewal" in settings:
            state.wait_renewal = settings["wait_renewal"]
        return {
            "loaded": True,
            "goal": plan["goal"],
            "phases": [p.name for p in plan["phases"]],
            "settings": settings,
        }

    def handle_loop_add_phase(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        spec = PhaseSpec(
            name=args["name"],
            criteria=args.get("criteria", ""),
            gates=args.get("gates", []),
        )
        at_index = args.get("at_index")
        idx = phase_manager.add_phase(goal_id, state, spec, at_index)
        return {
            "added": True,
            "name": spec.name,
            "at_index": idx,
            "total_phases": len(state.phases),
        }

    def handle_loop_skip_phase(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        skipped_name = state.current_phase.name if state.current_phase else "none"
        ok = phase_manager.skip_phase(goal_id, state, args["reason"])
        if not ok:
            return {"error": "Cannot skip the final phase."}
        return {
            "skipped": True,
            "skipped_phase": skipped_name,
            "now_on": state.current_phase.name if state.current_phase else "none",
            "reason": args["reason"],
        }

    def handle_loop_gate_check(args, **kw):
        goal_id, state = get_active_goal_state()
        if not goal_id:
            return {"error": "No active goal with phases."}
        current = state.current_phase
        if not current:
            return {"error": "No active phase."}
        if not current.gates:
            return {"phase": current.name, "gates": [], "all_passed": True,
                    "note": "No gates defined for this phase."}
        timeout = args.get("timeout", 60)
        results = phase_manager.run_gates(goal_id, state, timeout=timeout)
        all_passed = all(r["passed"] for r in results)
        return {
            "phase": current.name,
            "gates": results,
            "all_passed": all_passed,
        }

    def handle_loop_gate_status(args, **kw):
        from .goal_phases import PhaseManager as PM
        pid = args["pid"]
        output_path = args.get("output_path", "")
        return PM.check_gate_pid(pid, output_path if output_path else None)

    return {
        "loop_eval": handle_loop_eval,
        "loop_plan": handle_loop_plan,
        "loop_status": handle_loop_status,
        "loop_pivot": handle_loop_pivot,
        "loop_insight": handle_loop_insight,
        "loop_supersede": handle_loop_supersede,
        "loop_load_plan": handle_loop_load_plan,
        "loop_add_phase": handle_loop_add_phase,
        "loop_skip_phase": handle_loop_skip_phase,
        "loop_gate_check": handle_loop_gate_check,
        "loop_gate_status": handle_loop_gate_status,
    }


def register_tools(registry, phase_manager, get_active_goal_state):
    """Register all tools with a Hermes-compatible registry."""
    handlers = make_handlers(phase_manager, get_active_goal_state)
    for schema in ALL_SCHEMAS:
        registry.register(
            name=schema["name"],
            toolset="loop_engine",
            schema=schema,
            handler=handlers[schema["name"]],
            emoji="\U0001f504",
        )
