"""
Loop engine tools — the four tools the AI calls by choice.

In a full Hermes fork, these register via tools/registry.py under the
"loop_engine" toolset. Here they're plain functions that can also be
called from an MCP server or a test harness.

Tool schemas follow the Hermes pattern: JSON schema for parameters,
handler function, toolset membership.
"""

from __future__ import annotations
from typing import Optional
from .manager import LoopManager


# ── Tool schemas (Hermes registry format) ─────────────────────

TOOL_SCHEMAS = {
    "loop_eval": {
        "name": "loop_eval",
        "description": (
            "Record structured observations about your current state in the "
            "deliberate loop. Use this when you want to step back and assess: "
            "what do I know? what's blocking me? what's my confidence level? "
            "This is optional — you choose when structure helps."
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "plan_id": {
                    "type": "string",
                    "description": "The plan to evaluate. Use loop_status to find it.",
                },
                "observations": {
                    "type": "string",
                    "description": "What you observe about the current state.",
                },
                "blockers": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Anything blocking progress. Empty if nothing.",
                },
                "confidence": {
                    "type": "number",
                    "minimum": 0.0,
                    "maximum": 1.0,
                    "description": "Your confidence in the current approach (0-1).",
                },
            },
            "required": ["plan_id", "observations"],
        },
    },
    "loop_plan": {
        "name": "loop_plan",
        "description": (
            "Record your intended action before executing it. This gives you "
            "a record of what you planned vs what happened — useful for "
            "debugging why something didn't work. Optional."
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "plan_id": {
                    "type": "string",
                    "description": "The plan this action belongs to.",
                },
                "action": {
                    "type": "string",
                    "description": "What you intend to do next.",
                },
                "reasoning": {
                    "type": "string",
                    "description": "Why this action, given what you observed.",
                },
                "success_criterion": {
                    "type": "string",
                    "description": "How you'll know this action worked.",
                },
            },
            "required": ["plan_id", "action", "reasoning"],
        },
    },
    "loop_status": {
        "name": "loop_status",
        "description": (
            "Where am I? Shows your current plan, phase, iteration count, "
            "pivot count, and pass criteria. Works cold — reads from sqlite, "
            "not memory. Call this after a restart to pick up where you left off."
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "plan_id": {
                    "type": "string",
                    "description": "A specific plan to check. Omit to see all active plans.",
                },
            },
        },
    },
    "loop_pivot": {
        "name": "loop_pivot",
        "description": (
            "Change approach on the current phase. Records why the old approach "
            "isn't working and what you'll try instead. Resets the iteration "
            "counter. No cap on pivots — the count is shown so you can decide."
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "plan_id": {
                    "type": "string",
                    "description": "The plan to pivot in.",
                },
                "reason": {
                    "type": "string",
                    "description": "Why the current approach isn't working.",
                },
                "new_approach": {
                    "type": "string",
                    "description": "What you'll try instead.",
                },
            },
            "required": ["plan_id", "reason"],
        },
    },
}


# ── Tool handlers ─────────────────────────────────────────────

def loop_eval(mgr: LoopManager, plan_id: str, observations: str,
              blockers: Optional[list[str]] = None,
              confidence: Optional[float] = None) -> dict:
    return mgr.eval(plan_id, observations, blockers, confidence)


def loop_plan(mgr: LoopManager, plan_id: str, action: str,
              reasoning: str,
              success_criterion: Optional[str] = None) -> dict:
    return mgr.plan(plan_id, action, reasoning, success_criterion)


def loop_status(mgr: LoopManager,
                plan_id: Optional[str] = None) -> dict:
    return mgr.status(plan_id)


def loop_pivot(mgr: LoopManager, plan_id: str, reason: str,
               new_approach: Optional[str] = None) -> dict:
    return mgr.pivot(plan_id, reason, new_approach)


# ── Toolset registration (Hermes pattern) ─────────────────────

TOOLSET = {
    "loop_engine": {
        "description": "Deliberate execution loop — optional tools for structured iteration",
        "tools": list(TOOL_SCHEMAS.keys()),
    },
}
