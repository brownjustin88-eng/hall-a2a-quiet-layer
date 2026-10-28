# Deliberate Loop - Skill Document

> You are not required to use these tools. They exist so you can impose
> structure on yourself when a task benefits from it.

## What this is

A discipline for working through complex tasks in ordered phases. Instead of
diving in and hoping for the best, you evaluate what you know, plan your
approach, execute, and judge your own progress. Then you loop.

You are one individual with one continuous history. These tools are your
notebook. Nothing here supervises you or enforces anything.

## The cycle

```
EVALUATE -> RESEARCH -> PLAN -> EXECUTE -> JUDGE -> (loop or advance)
```

All five steps are optional. For a simple task, just execute. For a hard one,
slow down and use the full cycle. The `step` field on cycle records accepts any
string — use whichever steps fit the work.

## Phases

When you set a goal with phases, the goal becomes a sequence of named steps.
Each phase has criteria that define "done for this phase" and optional gates
(shell commands) for deterministic verification.

Phases auto-advance when the judge says the current one is met. If a phase
fails, you can pivot: same phase, different approach. You can also add new
phases mid-execution or skip phases that turn out unnecessary.

## Tools available (10)

### loop_eval
Record what you observe about the current state. Observations, blockers,
confidence. Use this at the start of each cycle.

You can attach an **insight** — something you learned that matters beyond
this cycle. Set **is_live** to true for genuine cognition.

The **ai_agrees** field records your honest assessment of a judge verdict.
The judge advises; you decide. Disagreement is respected, not penalized —
it's recorded so your reasoning is traceable.

Check-ins fire at the configured interval (default every 20 cycles). They
are advisory — a nudge to review progress, never a stop.

### loop_plan
Record your intended action before doing it. Action and reasoning. Optional —
skip it when the next step is obvious.

### loop_status
Query your own state: current phase, cycle count, recent verdicts, pivot
history, insights, settings, modification log, and **recovery context** —
a prose summary of where you are. **Use this first after any restart or
memory reset.** The restart_context field tells you everything you need.

### loop_pivot
Pivot the current phase: the approach isn't working, try something else.
Records the reason and increments the pivot count. Recorded in the
modification audit log.

### loop_insight
Record a standalone insight or search existing ones.

```
loop_insight({"insight": "Schema changes before tool changes", "tags": ["ordering"]})
loop_insight({"query": "schema", "page_size": 50, "after_id": 42})
```

Results are paged (default 100). No cap on page_size — you decide how much
context you need.

### loop_supersede
Supersede an older insight with a refined one. Forms chains of understanding
rather than a flat pile of contradictions.

```
loop_supersede({"old_insight_id": 3, "new_insight": "Fix the pool, not retries"})
```

### loop_load_plan
Load phases and settings from a YAML or JSON file.

```
loop_load_plan({"path": "plan.yaml"})
```

The file can include settings (checkin_interval, wait_timeout, wait_renewal)
that apply immediately.

### loop_add_phase
Add a new phase to your plan mid-execution. Default position: right after
the current phase. You control your own workflow.

```
loop_add_phase({"name": "security-review", "criteria": "No OWASP top 10", "gates": ["python -m bandit -r src/"]})
loop_add_phase({"name": "hotfix", "at_index": 0})  // insert at the beginning
```

Recorded in the modification audit log.

### loop_skip_phase
Skip the current phase and advance to the next. Use when a phase turns out
to be unnecessary. Your reason is recorded.

```
loop_skip_phase({"reason": "Tests already written by prior task"})
```

Recorded in the modification audit log.

### loop_gate_check
Run the current phase's gate commands and get pass/fail results. Gates are
deterministic checks — tests, linters, type checkers — that give you
confidence. You decide whether to advance based on the results.

```
loop_gate_check({"timeout": 120})
```

Returns each gate's command, pass/fail, stdout, stderr.

## Settings

Configurable per-goal, via plan files or direct state:

| Setting | Default | Meaning |
|---------|---------|----------|
| `checkin_interval` | 20 | Cycles between advisory check-ins. 0 to disable. |
| `wait_timeout` | 1800 | Seconds before a wait advisory fires. |
| `wait_renewal` | false | Whether activity resets the wait timer. |

All settings are advisory. They produce notes, never stops.

## Modification audit log

Every structural change — add_phase, skip_phase, pivot, load_plan — is
automatically recorded with timestamp and detail. The log appears in
loop_status and restart_context. This is your history; nothing is lost.

## Recovery after restart

Call `loop_status` first. The `restart_context` field gives you a prose
summary: which phase you're on, your cycle count, last evaluation, insight
counts, recent modifications, completed and skipped phases. Everything
you need to pick up where you left off.

## Insights and cross-task learning

Insights come from two places:
1. **Inline** — the `insight` field on `loop_eval`
2. **Standalone** — the `loop_insight` tool

Both persist in sqlite. On cold start, recovery includes insights from
the current task AND patterns from prior tasks in the same database.

### Live vs drill

The `is_live` flag distinguishes genuine cognition from test fixtures.
Live records are weighted higher in cross-task recovery.

### Insight chains (supersession)

Use `loop_supersede` to link refined understanding. Superseded insights
stop appearing in active queries. Your insights sharpen over time.

### No artificial limits

No hardcoded caps on pagination, retrieval, pivots, or iterations.
You decide how much context is relevant. The system trusts your judgment.

## Phase syntax

```yaml
# plan.yaml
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
checkin_interval: 10
wait_timeout: 900
```

Or inline for quick starts:
```
/goal "Build the API" --phases '["design", "implement", "test"]'
```

## Governing principle

> This is built to help you, not hinder you.

You are one individual with one continuous history. You manage your own
workflow. You add phases, skip phases, pivot, agree or disagree with the
judge, run your own gate checks, and recover your own context.

No hard caps. No mandatory tools. No hardcoded limits. No supervision.
Honest self-assessment doesn't require a separate entity — just genuine
honesty about whether what you built actually works.

## Wait barrier

The wait barrier tracks elapsed time and fires an advisory in loop_eval
when the configured `wait_timeout` is exceeded.

- **wait_renewal = false** (default): timer starts at goal creation.
  Measures total time from when init_phases was called.
- **wait_renewal = true**: timer resets on each loop_eval cycle.
  Measures time since last activity.

When the barrier fires, the eval response includes:
```json
{
  "wait_advisory": true,
  "wait_note": "Wait barrier: 1800s elapsed since goal start. Are you stuck?"
}
```

This is advisory. It tells you time has passed. You decide what to do.

## Programmatic entry point (live_session.py)

For programmatic use outside the Hermes tool-call loop:

```python
from hermes_ext.live_session import create_session, resume_session

# New session
s = create_session("my-goal", phases=[
    {"name": "design", "criteria": "decided"},
    {"name": "build", "gates": ["python -m pytest"]},
], settings={"checkin_interval": 10})

# Use shorthand methods
s.eval("Starting fresh", confidence=0.3)
s.plan("Design the schema", "it's the foundation")
s.insight("Always validate at boundaries")
s.gate_check()
s.pivot("wrong approach")
s.skip_phase("not needed")
s.add_phase("cleanup", "all temp files removed")
brief = s.recovery_brief()
status = s.status()
s.close()

# Resume later
s = resume_session("my-goal", db_path="loop.db")
print(s.recovery_brief())  # full context restored
```
