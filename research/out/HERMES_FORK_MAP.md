# Hermes Fork Map — Deliberate Loop via /goal + /loop

Status: [proposed] — awaiting human review before any code is written.
Source: Direct reading of NousResearch/hermes-agent (full clone, 21k files).

---

## What this document is

A mapping from Hermes's existing `/goal` and `/loop` mechanisms to the
deliberate loop behavior (evaluate → research → plan → execute → judge)
we designed. The AI **chooses** to use the tool. Hermes is the vehicle.
No workers, no dispatch, no second AI. One seat, one discipline.

---

## What Hermes already does

### GoalManager (goals.py, 1780 lines)

The `/goal` command creates a persistent objective that survives across turns.
After **every** turn, `evaluate_after_turn()` runs this pipeline:

1. **Quality gates** — deterministic shell commands (tests, lints, builds)
   that must pass before the judge may declare DONE. A failed gate
   short-circuits the judge; its output becomes the continuation prompt.
   Up to 3 retries per gate. Gate timeout: 300s.

2. **LLM judge** — an auxiliary model reads the goal text, the agent's
   last response, background processes, and active delegations, then
   returns a verdict: `done`, `continue`, `blocked`, or `wait`.
   - `wait` can target a PID, a session ID, or a number of seconds.
   - `blocked` halts the loop and reports why.
   - `continue` injects a synthetic user message (the continuation prompt).

3. **Continuation injection** — the synthetic message tells the agent its
   standing goal and asks for the next concrete step. Three templates:
   - Plain goal
   - Goal + completion contract (verification criteria, boundaries, stop conditions)
   - Goal + subgoal criteria added mid-loop via `/subgoal`

4. **Turn budget** — `DEFAULT_MAX_TURNS = 20`. The backstop.

5. **Subgoals** — `/subgoal` adds criteria mid-loop; the judge sees them all.

6. **Contracts** — structured completion criteria (verification, constraints,
   scope, stop condition) surfaced to both the agent and the judge.

7. **Wait barriers** — PID, session, or timed. Max barrier wait: 30 min.

### LoopManager (loops.py, 738 lines)

The `/loop` command creates a recurring execution cycle:

1. **Interval mode** — fires every N seconds.
2. **Self-paced mode** — fires, then backs off if output hasn't changed
   (digest comparison). Backoff: `min(initial * 2^streak, max_interval)`.
3. **`--until` condition** — reuses the goal judge to evaluate a
   stop condition after each tick.
4. **`--times N`** — counter cap.
5. **`fire_tick()` / `complete_tick()`** — the tick lifecycle.
6. **Goal deference** — `goal_blocks_loop_tick()` defers loop ticks when
   a goal is actively running, so they don't collide.

### Gateway integration (gateway/run_goals.py, 579 lines)

- `_post_turn_goal_continuation()` (line 301) — wires evaluate_after_turn
  into the gateway's turn loop.
- `_post_turn_loop_completion()` (line 420) — wires loop ticks into the
  same turn loop.

### Tool registry (tools/registry.py, 1078 lines)

Central `register(name, toolset, schema, handler, ...)`. Toolset grouping
via `toolsets.py` TOOLSETS dict. New tools register at import time under
a named toolset. Generation counter for cache invalidation.

### Plugin system (plugins/AGENTS.md)

"Plugins never touch core." Hooks: `pre_tool_call`, `post_tool_call`,
`pre_llm_call`, `post_llm_call`, `on_session_start`, `on_session_end`.
`ctx.register_tool()` for new tools from plugins.

### State schema (hermes_state_common.py)

All state in sqlite (`state.db`). Existing tables: `sessions`, `messages`,
`async_delegations`, `worker_executions`, `worker_receipts`, `state_meta`,
`gateway_routing`, etc. Schema versioned, reconciled at startup.

### Footprint ladder (from AGENTS.md)

> extend existing code → CLI command + skill → service-gated tool →
> plugin → MCP server → new core tool

We follow this: extend existing code first.

---

## The deliberate loop we designed

```
  ┌─────────────────────────────────────────────────────┐
  │                   MASTER PLAN                        │
  │  phase 1 → phase 2 → ... → phase N                  │
  │  (auto-advance on pass, pivot on fail)               │
  └───────────────┬─────────────────────────────────────┘
                  │
          ┌───────▼────────┐
          │   EVALUATE     │ ← where am I? what do I know?
          └───────┬────────┘
                  │
          ┌───────▼────────┐
          │   RESEARCH     │ ← gather what's missing
          └───────┬────────┘
                  │
          ┌───────▼────────┐
          │     PLAN       │ ← decide next action
          └───────┬────────┘
                  │
          ┌───────▼────────┐
          │   EXECUTE      │ ← do the thing
          └───────┬────────┘
                  │
          ┌───────▼────────┐
          │    JUDGE       │ ← did it work? advance/pivot/halt
          └───────┬────────┘
                  │
          loops back to EVALUATE (or advances phase)
```

Key properties:
- **Phases with chaining** — a master plan defines phases; each auto-advances on pass
- **Structured evaluation records** — every cycle writes a record to sqlite
- **Sub-task branching** — an execute step can spawn a sub-plan
- **The AI chooses** — the tool is offered, not imposed
- **Durable state** — survives restarts, is inspectable

---

## The mapping: Hermes → deliberate loop

| Deliberate loop concept | Hermes mechanism | What exists | What to extend |
|---|---|---|---|
| **Master plan** (phases, chaining) | GoalManager + contracts | Goals have text + contract + subgoals. No ordered phases. | Add `phases: [{name, criteria, gates}]` to goal state. Phase index tracks position. Auto-advance when phase judge says DONE. |
| **Evaluate** (where am I?) | `evaluate_after_turn()` quality gates | Gates run deterministic checks. Binary pass/fail. | Add structured eval record: `{phase, cycle, observations, blockers}` written to sqlite before the judge runs. |
| **Research** (gather what's missing) | Continuation prompt injection | The continuation prompt tells the agent its goal. No explicit research nudge. | Extend continuation template with phase-aware context: current phase criteria, eval observations, what's missing. The AI decides whether to research. |
| **Plan** (decide next action) | Agent's own reasoning | No explicit planning surface. The agent just acts. | Offer a `loop_plan` tool that records the AI's intended action before execution. Optional — the AI uses it if it wants structure. |
| **Execute** (do the thing) | Agent's tool calls in the turn | Full tool dispatch via conversation_loop.py. | No change needed. Hermes's existing tool execution is production-grade. |
| **Judge** (did it work?) | LLM judge via `judge_goal()` | Judge returns done/continue/blocked/wait. No phase awareness. | Extend judge prompt with phase criteria. Judge can return `advance_phase` alongside done/continue. Add `pivot` verdict for phase failure. |
| **Sub-task branching** | Subgoals via `/subgoal` | Subgoals are flat criteria on the same goal. No nesting. | Add `sub_plan` concept: a goal can spawn a child goal with its own phases. Parent waits (WAIT barrier) until child completes. |
| **Durable state** | sqlite via `hermes_state_common.py` | Goals stored in session state. No cycle-level records. | Add tables: `loop_plans`, `loop_cycles`, `loop_phases`. Each cycle writes eval + plan + result. |
| **AI choice** | Agent decides which tools to call | Tools are offered; agent picks. | Ship as a skill (SKILL.md) that teaches the discipline. Register loop_engine tools natively. AI opts in by calling them. |
| **Phase-aware continuation** | Three continuation templates | Templates mention goal, contract, subgoals. No phase. | Add fourth template: goal + current phase + phase criteria + last eval. |
| **Pivot on failure** | `blocked` verdict halts the loop | No retry-with-different-approach. | `pivot` verdict triggers: roll back phase, record why, try alternative approach from the plan. |

---

## What to touch in Hermes (the fork plan)

### Tier 1: Extend existing code (lowest footprint)

**`hermes_cli/goals.py`** — GoalManager extensions:
- Add `phases` field to goal state (list of `{name, criteria, gates, status}`)
- Add `current_phase_index` tracking
- Extend `evaluate_after_turn()` to be phase-aware:
  - Run current phase's gates, not just top-level gates
  - Include phase context in judge prompt
  - Handle `advance_phase` verdict (increment index, log transition)
  - Handle `pivot` verdict (record failure, allow re-planning)
- Add structured cycle records: after each eval+judge, write
  `{phase, cycle_num, eval_observations, judge_verdict, timestamp}` to sqlite
- Extend continuation prompt templates with phase context

**`hermes_cli/loops.py`** — LoopManager extensions:
- Recognize phase-chained goals in `goal_blocks_loop_tick()`
- When a phase auto-advances, optionally trigger a loop tick
  (the phase transition IS the event)

**`hermes_state_common.py`** — Schema additions:
- `loop_phases` table: `(goal_id, phase_index, name, criteria, gates_json, status, started_at, completed_at)`
- `loop_cycles` table: `(goal_id, phase_index, cycle_num, eval_json, plan_json, result_json, verdict, timestamp)`

**`gateway/run_goals.py`** — Gateway integration:
- `_post_turn_goal_continuation()` passes phase context through

### Tier 2: New tools registered natively

**`tools/loop_engine.py`** — new file, register under `"loop_engine"` toolset:
- `loop_plan` — AI records its intended action before executing. Schema: `{plan_text, phase, reasoning}`. Writes to `loop_cycles`.
- `loop_eval` — AI records structured observations. Schema: `{observations, blockers, confidence}`. Writes to `loop_cycles`.
- `loop_status` — AI queries its own loop state: current phase, cycle count, recent verdicts. Reads from `loop_cycles` + `loop_phases`.
- `loop_pivot` — AI explicitly requests a phase pivot with reasoning. Writes pivot record, resets phase.

Register in `toolsets.py`:
```python
"loop_engine": {
    "description": "Deliberate execution loop tools",
    "tools": ["loop_plan", "loop_eval", "loop_status", "loop_pivot"],
}
```

### Tier 3: Skill document

**`skills/deliberate-loop/SKILL.md`** — teaches the discipline:
- What the loop is (evaluate → research → plan → execute → judge)
- When to use `loop_plan` and `loop_eval` (optional, for structure)
- How phases work (auto-advance on pass, pivot on fail)
- How sub-plans nest (child goal with own phases)
- The AI chooses: "You are not required to use these tools. They exist
  so you can impose structure on yourself when a task benefits from it."

### What we do NOT touch

- **`agent/conversation_loop.py`** — the core turn loop stays untouched.
  All extensions flow through GoalManager's existing `evaluate_after_turn()` hook.
- **`agent/turn_tool_round.py`** — tool execution stays as-is.
- **`tools/async_delegation.py`** — delegation ledger stays as-is.
  Sub-plans use GoalManager's own goal nesting, not delegation.
- **`managed_worker.py`** — we don't use workers.
- **`plugins/`** — no plugin needed. Native tools + skill is the right
  footprint per the ladder.

---

## How the AI experiences it

### Without the fork (current Hermes)

```
User: /goal "build the API endpoint with tests"
Agent: [works for up to 20 turns]
Judge: [after each turn] done? continue? blocked?
```

The agent has no structured loop. It just works until the judge says done.

### With the fork (deliberate loop)

```
User: /goal "build the API endpoint with tests" --phases \
  '["design: decide the route shape and data model", \
    "implement: write the endpoint code", \
    "test: write and pass integration tests", \
    "review: self-review against style guide"]'

# Phase 1: design
Agent: [calls loop_eval] "I need to check existing routes and models"
Agent: [researches codebase]
Agent: [calls loop_plan] "Will add POST /api/items with ItemCreate schema"
Agent: [creates design notes]
Judge: [phase-aware] "Phase 'design' criteria met → advance_phase"

# Phase 2: implement
Agent: [calls loop_eval] "Design is done, implementing now"
Agent: [writes code]
Judge: [runs phase gates: type-check passes] → advance_phase

# Phase 3: test
Agent: [writes tests, runs them]
Judge: [runs phase gates: pytest passes] → advance_phase

# Phase 4: review
Agent: [self-reviews against style guide]
Judge: [all phase criteria met] → done
```

The AI **chose** to call `loop_eval` and `loop_plan`. It could have skipped
them and just worked — the judge still runs after every turn regardless.
The tools give the AI a way to record its thinking for its own benefit.

---

## Connection to A2A pacing

The A2A pacing layer (from `A2A_PACING_DESIGN.md`) sits **outside** the
deliberate loop. The pacing layer decides **when** to send a message to
another agent. The deliberate loop decides **how** to work on a task.

Integration point: a phase gate could check the A2A mailbox for responses
before advancing. A phase could be "wait for partner response" with a
timed barrier.

---

## Connection to eyes/legend

The eyes module (from `EYES_LEGEND_DESIGN.md`) is a perception tool.
In the deliberate loop, it would be called during the **evaluate** or
**research** phase — the AI uses it to observe the text world state
before planning its next action.

---

## What's buildable now

1. Phase-aware GoalManager (extend goals.py)
2. Schema additions (loop_phases, loop_cycles tables)
3. Four loop_engine tools (plan, eval, status, pivot)
4. Deliberate-loop skill document
5. Phase-aware judge prompt
6. Phase-aware continuation templates

Total new code estimate: ~800 lines of Python + ~200 lines of skill doc.
Modified code: ~300 lines changed in goals.py, ~50 in loops.py,
~30 in hermes_state_common.py, ~20 in gateway/run_goals.py.

All of this follows existing Hermes patterns. No new abstractions.
No new dependencies. The footprint ladder says this is right.

---

## What needs human decision

1. **Phase syntax** — how does the user specify phases? JSON array on the
   CLI? A YAML file? Inline in the goal text?
2. **Pivot depth** — how many pivots before the loop halts? 3?
3. **Sub-plan nesting depth** — max depth for child goals? 2? 3?
4. **Judge model** — same auxiliary model as existing goal judge?
5. **Fork strategy** — do we fork the full repo, or maintain a patch set
   against upstream?

---

*This mapping was built from direct reading of the Hermes source.
Every claim is tagged [raw] — verified against the actual code.*

---

## Decisions resolved (2026-10-26)

All five decisions resolved by Justin and Grok Bot. Full reasoning in
`HERMES_FORK_DECISIONS_20261026.md`. Summary:

1. **Phase syntax** → YAML/markdown plan file the AI writes and edits.
   `/goal --plan path/to/plan.yaml`. Inline list only for quick starts.
2. **Pivot depth** → No hard cap. Show the count. AI decides.
3. **Nesting depth** → No hard limit. Show depth in `loop_status`.
   Fix the 30-min wait-barrier cap first (make it renewable).
4. **Judge model** → Existing auxiliary judge, advisory role only.
   Deterministic gates carry the most weight. AI can disagree and say why.
   Judge reasoning saved verbatim.
5. **Fork strategy** → Fork the repo. Short commit series on top of upstream.
   New tools and skill in their own files.

**Addition (agreed):** Restart recovery. After restart or memory reset,
the AI reads its own last cycle records and current phase via `loop_status`
or automatically in the first continuation prompt. Know-how survives memory
loss because it's in the sqlite ledger.

**Governing principle (Justin):** "this is to help ai and not hinder them
so all decisions should be made in such a way."

Status: **Ready to build.** Next step: fork the Hermes repo, extend
goals.py with phases and chaining, add the four loop_engine tools,
write the skill document.
