"""Phase-aware continuation system with automatic cold-start recovery.

In Hermes, _post_turn_goal_continuation() in gateway/run_goals.py generates
the synthetic message that keeps the agent working on its goal. This module
extends that with:

1. Automatic recovery detection - knows when context is fresh
2. Recovery brief injection - the first prompt after a cold start includes
   the full RecoveryBrief so the AI wakes up oriented
3. Phase-aware continuation - ongoing prompts include phase context
4. Cross-task insight injection - fresh starts see patterns from prior work

The AI never calls a tool to recover. It just reads its continuation prompt
and knows where it was.
"""

from __future__ import annotations
import json
import time
import sqlite3
from dataclasses import dataclass, field
from typing import Optional

from .auto_recover import RecoveryBrief, auto_recover
from .goal_phases import PhaseManager, PhasedGoalState, PhaseSpec
from .judge_prompts import (
    format_continuation_prompt,
    format_advance_prompt,
    format_pivot_prompt,
    format_restart_prompt,
)


@dataclass
class ContinuationState:
    """Tracks whether the current session has continuity or needs recovery.

    In Hermes, this would be a field on the gateway session. Here it's
    standalone so we can test the logic independently.
    """
    goal_id: str
    db_path: str
    goal_text: str = ""
    has_continuity: bool = False
    turns_this_session: int = 0
    last_verdict: str = ""
    last_reason: str = ""
    _recovery_brief: Optional[RecoveryBrief] = field(default=None, repr=False)

    def mark_turn_completed(self):
        self.turns_this_session += 1
        self.has_continuity = True

    def record_verdict(self, verdict: str, reason: str):
        self.last_verdict = verdict
        self.last_reason = reason

    @property
    def needs_recovery(self) -> bool:
        return not self.has_continuity and self.turns_this_session == 0

    @property
    def recovery_brief(self) -> Optional[RecoveryBrief]:
        if self._recovery_brief is None and self.needs_recovery:
            self._recovery_brief = auto_recover(
                self.db_path, self.goal_id, self.goal_text
            )
        return self._recovery_brief


def generate_continuation(
    cont_state: ContinuationState,
    phased_state: PhasedGoalState,
    phase_manager: PhaseManager,
) -> Optional[str]:
    """Generate the next continuation prompt, with automatic recovery.

    This is the function that replaces Hermes's next_continuation_prompt().
    It handles four cases:

    1. Cold start (needs_recovery=True) -> inject the full recovery brief
    2. Phase advance -> tell the AI it moved to a new phase
    3. Pivot -> tell the AI to try a different approach
    4. Normal continuation -> phase-aware "keep going" prompt

    Returns None if no continuation is needed (goal done or no phases).
    """
    if not phased_state.has_phases:
        return None

    current = phased_state.current_phase
    if current is None:
        return None

    # Case 1: Cold start - the AI has no context, inject recovery
    if cont_state.needs_recovery:
        brief = cont_state.recovery_brief
        if brief and brief.cycle_count > 0:
            # There's real history to recover
            prompt = brief.to_prompt()
            cont_state.mark_turn_completed()
            return prompt
        else:
            # Fresh goal, no history yet - normal start
            cont_state.mark_turn_completed()
            return _format_fresh_start(
                cont_state.goal_text, phased_state, phase_manager, cont_state.goal_id
            )

    # Case 2: Phase just advanced
    if cont_state.last_verdict == "advance_phase":
        prev_idx = phased_state.current_phase_index - 1
        prev_name = phased_state.phases[prev_idx].name if prev_idx >= 0 else "?"
        cont_state.mark_turn_completed()
        return format_advance_prompt(
            goal=cont_state.goal_text,
            prev_phase_name=prev_name,
            prev_phase_index=prev_idx,
            phase_name=current.name,
            phase_index=phased_state.current_phase_index,
            total_phases=len(phased_state.phases),
            phase_criteria=current.criteria,
        )

    # Case 3: Pivot
    if cont_state.last_verdict == "pivot":
        cont_state.mark_turn_completed()
        return format_pivot_prompt(
            goal=cont_state.goal_text,
            phase_name=current.name,
            phase_index=phased_state.current_phase_index,
            phase_criteria=current.criteria,
            pivot_reason=cont_state.last_reason,
            pivot_count=phased_state.pivot_count,
        )

    # Case 4: Normal continuation
    cont_state.mark_turn_completed()

    # Include recent eval context if available
    cycles = phase_manager.get_cycles(
        cont_state.goal_id,
        phase_index=phased_state.current_phase_index,
        limit=3,
    )
    eval_context = ""
    for c in cycles:
        if c.get("eval_json"):
            try:
                ev = json.loads(c["eval_json"])
                obs = ev.get("observations", "")
                if obs:
                    eval_context = f"Your recent observation: {obs}"
                    break
            except (json.JSONDecodeError, TypeError):
                pass

    return format_continuation_prompt(
        goal=cont_state.goal_text,
        phase_name=current.name,
        phase_index=phased_state.current_phase_index,
        total_phases=len(phased_state.phases),
        phase_criteria=current.criteria,
        verdict=cont_state.last_verdict or "continue",
        reason=cont_state.last_reason or "keep working",
        eval_context=eval_context,
    )


def _format_fresh_start(goal: str, state: PhasedGoalState,
                        phase_manager: PhaseManager = None,
                        goal_id: str = None) -> str:
    """First prompt for a brand new phased goal.

    If cross-task insights are available, includes them as prior experience.
    """
    current = state.current_phase
    lines = [
        f"Your goal: {goal}",
        "",
        f"This goal has {len(state.phases)} phases:",
    ]
    for i, phase in enumerate(state.phases):
        marker = chr(0x2192) if i == state.current_phase_index else " "
        lines.append(f"  {marker} {i+1}. {phase.name}: {phase.criteria}")

    # Cross-task insights from prior work
    if phase_manager and goal_id:
        cross = phase_manager.get_cross_task_insights(
            exclude_goal_id=goal_id, live_only=True, limit=5
        )
        if cross:
            lines.append("")
            lines.append("Prior experience (from earlier tasks):")
            for ins in cross:
                lines.append(f"  - {ins['insight']}")

    lines.append("")
    lines.append(f"Starting with phase 1: **{current.name}**")
    if current.criteria:
        lines.append(f"Criteria: {current.criteria}")
    lines.append("")
    lines.append("Begin by evaluating what you know and what you need.")
    return chr(10).join(lines)
