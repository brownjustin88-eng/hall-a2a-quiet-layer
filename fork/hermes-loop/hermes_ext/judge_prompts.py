"""Phase-aware judge and continuation prompt extensions.

In a real fork, these templates get added to goals.py alongside the
existing JUDGE_SYSTEM_PROMPT and CONTINUATION_PROMPT_TEMPLATE.

The judge gains two new verdicts: advance_phase and pivot.
"""

from __future__ import annotations

PHASE_JUDGE_SYSTEM_PROMPT = """\
You are evaluating your own progress on a phased goal. You are working
through ordered phases. Each phase has its own success criteria.
Be honest with yourself. No external judge is needed when you evaluate honestly.

You MUST return exactly one verdict:

- **done** — The ENTIRE goal (all phases) is complete.
- **advance_phase** — The CURRENT phase criteria are met. Move to the next phase.
- **continue** — The current phase is not yet complete. The agent should keep working.
- **pivot** — The current approach is failing. The agent should try a different approach
  to the same phase. Include specific reasoning about what failed.
- **blocked** — Something external prevents progress. Describe the blocker.
- **wait** — Waiting on a specific event (PID, session, time). Specify what.

When the agent is on the FINAL phase, use "done" instead of "advance_phase".

Return JSON: {"verdict": "...", "reason": "...", "wait_directive": null}
"""

PHASE_JUDGE_USER_TEMPLATE = """\
## Goal
{goal}

## Current Phase ({phase_index}/{total_phases}): {phase_name}
{phase_criteria}

## Phase Gates
{gates_summary}

## Cycle History (last {cycle_count} cycles)
{cycle_summary}

## Pivot Count
{pivot_count} pivots so far on this phase.

## Agent's Last Response
{last_response}

## Background Processes
{background}

Evaluate the agent's progress on the CURRENT PHASE and return your verdict.
"""

PHASE_CONTINUATION_TEMPLATE = """\
Your standing goal: {goal}

You are on phase {phase_index} of {total_phases}: **{phase_name}**
Phase criteria: {phase_criteria}

{eval_context}

The judge's last verdict: {verdict} — {reason}

What is your next concrete step for this phase?
"""

PHASE_CONTINUATION_AFTER_ADVANCE = """\
Your standing goal: {goal}

Phase {prev_phase_index} ("{prev_phase_name}") is COMPLETE.
You are now on phase {phase_index} of {total_phases}: **{phase_name}**
Phase criteria: {phase_criteria}

Start by evaluating what you need for this new phase.
"""

PHASE_CONTINUATION_AFTER_PIVOT = """\
Your standing goal: {goal}

PIVOT on phase {phase_index} ("{phase_name}"): {pivot_reason}

The previous approach did not work. You have pivoted {pivot_count} time(s)
on this phase. Try a different approach.

Phase criteria (unchanged): {phase_criteria}

Start by re-evaluating what you know and planning a new approach.
"""

RESTART_RECOVERY_TEMPLATE = """\
Your standing goal: {goal}

You are resuming after a restart. Here is your state:

Phase {phase_index} of {total_phases}: **{phase_name}**
Phase criteria: {phase_criteria}
Pivots on this phase: {pivot_count}
Total cycles completed: {cycle_count}

## Recent cycle records
{cycle_summary}

Pick up where you left off. Use loop_status for more detail if needed.
"""


def format_phase_judge_prompt(
    goal: str,
    phase_name: str,
    phase_index: int,
    total_phases: int,
    phase_criteria: str,
    gates: list[str],
    cycles: list[dict],
    pivot_count: int,
    last_response: str,
    background: str = "None",
) -> str:
    gates_summary = "\n".join(f"- `{g}`" for g in gates) if gates else "No gates defined."
    cycle_lines = []
    for c in cycles[-5:]:
        line = f"  Cycle {c.get('cycle_num', '?')} [{c.get('step', '?')}]"
        if c.get("verdict"):
            line += f" → {c['verdict']}"
        cycle_lines.append(line)
    cycle_summary = "\n".join(cycle_lines) if cycle_lines else "No cycles recorded yet."

    return PHASE_JUDGE_USER_TEMPLATE.format(
        goal=goal,
        phase_name=phase_name,
        phase_index=phase_index + 1,
        total_phases=total_phases,
        phase_criteria=phase_criteria or "(no specific criteria)",
        gates_summary=gates_summary,
        cycle_count=len(cycles),
        cycle_summary=cycle_summary,
        pivot_count=pivot_count,
        last_response=last_response[:2000],
        background=background,
    )


def format_continuation_prompt(
    goal: str,
    phase_name: str,
    phase_index: int,
    total_phases: int,
    phase_criteria: str,
    verdict: str,
    reason: str,
    eval_context: str = "",
) -> str:
    return PHASE_CONTINUATION_TEMPLATE.format(
        goal=goal,
        phase_name=phase_name,
        phase_index=phase_index + 1,
        total_phases=total_phases,
        phase_criteria=phase_criteria or "(no specific criteria)",
        verdict=verdict,
        reason=reason,
        eval_context=eval_context,
    )


def format_advance_prompt(
    goal: str,
    prev_phase_name: str,
    prev_phase_index: int,
    phase_name: str,
    phase_index: int,
    total_phases: int,
    phase_criteria: str,
) -> str:
    return PHASE_CONTINUATION_AFTER_ADVANCE.format(
        goal=goal,
        prev_phase_name=prev_phase_name,
        prev_phase_index=prev_phase_index + 1,
        phase_name=phase_name,
        phase_index=phase_index + 1,
        total_phases=total_phases,
        phase_criteria=phase_criteria or "(no specific criteria)",
    )


def format_pivot_prompt(
    goal: str,
    phase_name: str,
    phase_index: int,
    phase_criteria: str,
    pivot_reason: str,
    pivot_count: int,
) -> str:
    return PHASE_CONTINUATION_AFTER_PIVOT.format(
        goal=goal,
        phase_name=phase_name,
        phase_index=phase_index + 1,
        pivot_reason=pivot_reason,
        pivot_count=pivot_count,
        phase_criteria=phase_criteria or "(no specific criteria)",
    )


def format_restart_prompt(
    goal: str,
    phase_name: str,
    phase_index: int,
    total_phases: int,
    phase_criteria: str,
    pivot_count: int,
    cycle_count: int,
    cycles: list[dict],
) -> str:
    cycle_lines = []
    for c in cycles[-10:]:
        line = f"  Cycle {c.get('cycle_num', '?')} [{c.get('step', '?')}]"
        if c.get("eval_json"):
            line += f" eval: {c['eval_json'][:100]}"
        if c.get("verdict"):
            line += f" → {c['verdict']}"
        cycle_lines.append(line)
    cycle_summary = "\n".join(cycle_lines) if cycle_lines else "No cycles recorded."

    return RESTART_RECOVERY_TEMPLATE.format(
        goal=goal,
        phase_name=phase_name,
        phase_index=phase_index + 1,
        total_phases=total_phases,
        phase_criteria=phase_criteria or "(no specific criteria)",
        pivot_count=pivot_count,
        cycle_count=cycle_count,
        cycle_summary=cycle_summary,
    )
