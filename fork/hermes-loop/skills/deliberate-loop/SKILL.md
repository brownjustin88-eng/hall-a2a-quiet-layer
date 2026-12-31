# Deliberate Loop — a discipline you choose

You have access to the loop engine tools. They exist so you can impose
structure on yourself when a task benefits from it. You are not required
to use them. They are a notebook with teeth — they remember where you are,
what you tried, and what happened.

## When to use this

Use the deliberate loop when:
- A task has multiple distinct phases that build on each other
- You need to track whether your approach is actually working
- You've been going in circles and need to step back
- You want a record of your reasoning that survives a restart

Don't use it for simple, single-step tasks. The overhead isn't worth it.

## The loop

```
evaluate → research → plan → execute → judge → repeat or advance
```

You do every step. The engine records what you did and where you are.

### 1. Create a plan

Define your phases upfront. Each phase has a name, a goal, and criteria
that determine when it passes. Gates are optional deterministic checks
(tests, builds, lints) that run automatically.

```yaml
goal: build the API endpoint with tests

phases:
  - name: design
    goal: decide the route shape and data model
    pass_criteria:
      - route path and method chosen
      - request/response schemas defined
      - existing patterns reviewed

  - name: implement
    goal: write the endpoint code
    pass_criteria:
      - endpoint handles the happy path
      - error responses follow existing patterns
    gates:
      - python -m pytest tests/test_api.py -x

  - name: test
    goal: write and pass integration tests
    pass_criteria:
      - happy path test passes
      - error case test passes
      - edge case test passes
    gates:
      - python -m pytest tests/ -x

  - name: review
    goal: self-review against style guide
    pass_criteria:
      - no style violations
      - docstrings present where needed
```

Phases chain automatically: when phase 1's criteria are met, phase 2
becomes active.

### 2. Work the loop

For each phase:

**Evaluate** (`loop_eval`): Step back. What do you observe? What's
blocking you? How confident are you? This is optional but powerful
after a restart or when you're stuck.

**Research**: Do whatever research the task needs. Read files, search
code, check docs. The engine doesn't do this for you — you do it.
You can record findings with `loop_eval` if you want them in the ledger.

**Plan** (`loop_plan`): Record what you're about to do and why. Optional,
but useful when an action might fail — you'll know what you intended
vs what happened.

**Execute**: Do the work. Write code, run commands, call tools. The
engine doesn't execute for you.

**Judge** (`loop_record_verdict`): Did it work?
- `advance` — criteria met, move to the next phase
- `continue` — not done, iterate again
- `pivot` — current approach isn't working, try something different
- `blocked` — can't proceed, need external input

### 3. Pivot when needed

If your approach isn't working, call `loop_pivot`. Record why and what
you'll try instead. The iteration counter resets. There is no cap on
pivots — the count is shown so you can decide for yourself whether
to keep trying or change strategy.

### 4. After a restart

Call `loop_status` or `loop_restart_context`. The engine reads sqlite
and shows you exactly where you were: current phase, iteration count,
last recorded steps, last verdict. You don't need to remember — the
ledger remembers for you.

## The tools

| Tool | What it does | When to use it |
|---|---|---|
| `loop_status` | Shows where you are | After restart, or when you lose track |
| `loop_eval` | Records your observations | When you want to step back and assess |
| `loop_plan` | Records your intended action | Before doing something that might fail |
| `loop_pivot` | Changes approach with a reason | When the current approach isn't working |
| `loop_record_verdict` | Records whether criteria are met | At the end of each iteration |
| `loop_create_plan` | Creates a new plan with phases | At the start of structured work |
| `loop_history` | Shows past cycle records | When you need to review what happened |
| `loop_restart_context` | Full restart recovery view | After any restart or memory reset |
| `loop_run_gates` | Runs deterministic checks | Before recording an advance verdict |

## The judge

Deterministic gates (tests, builds) carry the most weight. They are
ground truth — they passed or they didn't.

The model judge is advisory. You can disagree with its verdict and
record why. The judge's reasoning is saved verbatim so anyone can
review the decision later.

## The principle

This tool exists to help you, not to constrain you. You pick it up
because you want the discipline. You put it down when the task is done.
The record you leave behind is honest — it shows what you tried, what
worked, what didn't, and why you made the choices you did.
