# Deliberate Loop — Skill Document

> You are not required to use these tools. They exist so you can impose
> structure on yourself when a task benefits from it.

## What this is

A discipline for working through complex tasks in ordered phases. Instead of
diving in and hoping for the best, you evaluate what you know, plan your
approach, execute, and let the judge assess your progress. Then you loop.

## The cycle

```
EVALUATE → RESEARCH → PLAN → EXECUTE → JUDGE → (loop or advance)
```

Each step is optional. For a simple task, just execute. For a hard one,
slow down and use the full cycle.

## Phases

When you set a goal with `--phases`, the goal becomes a sequence of named
phases. Each phase has criteria that define "done for this phase." The judge
evaluates against the current phase's criteria, not the whole goal.

Phases auto-advance when the judge says the current one is met. If a phase
fails, you can pivot: same phase, different approach.

## Tools available

### loop_eval
Record what you observe about the current state. Observations, blockers,
confidence. Use this at the start of each cycle. The record persists across
restarts — if your memory resets, your evaluation history is in sqlite.

### loop_plan
Record your intended action before doing it. Action and reasoning. Optional —
skip it when the next step is obvious. Useful when you're choosing between
multiple approaches and want to document why.

### loop_status
Query your own state: current phase, cycle count, recent verdicts, pivot
history. **Use this first after any restart or memory reset.** It's your
recovery mechanism.

### loop_pivot
Request a phase pivot. The current approach failed — try something else.
Records the reason and increments the pivot count. The judge sees your pivot
count and can advise accordingly, but the decision to pivot is yours.

## When to use the full cycle

- Multi-step implementation with distinct phases (design → build → test)
- Research tasks where you might need to change approach
- Tasks where you need to recover from restarts
- Tasks where the judge's phase-aware feedback helps

## When to skip it

- Quick one-shot tasks
- Tasks where phases would be artificial
- When you already know exactly what to do

## Phase syntax

```yaml
# plan.yaml — the AI writes and edits this
goal: "Build the API endpoint with tests"
phases:
  - name: design
    criteria: "Route shape and data model decided"
  - name: implement
    criteria: "Endpoint code written and type-checks"
    gates: ["python -m mypy endpoint.py"]
  - name: test
    criteria: "Integration tests written and passing"
    gates: ["python -m pytest tests/test_endpoint.py"]
  - name: review
    criteria: "Self-reviewed against style guide"
```

Or inline for quick starts:
```
/goal "Build the API endpoint" --phases '["design", "implement", "test"]'
```

## Governing principle

This is built to help you, not hinder you. Every design decision was made
to give you choice rather than impose rules. No hard caps on pivots. No
mandatory tools. The judge advises; you decide. Phase gates run deterministic
checks that give you confidence, not gatekeeping.
