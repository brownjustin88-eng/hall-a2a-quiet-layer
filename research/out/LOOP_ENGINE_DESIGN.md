# Loop Engine: a deliberate execution cycle as an MCP server

Date: 2026-10-26 (revised with direct source reading)
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: A2A_PACING_DESIGN.md, HERMES_KEEP_DROP.md, FINDINGS.md (pass 4)
Sources read: managed_worker.py, async_delegation.py, session_managed_worker.py

## 1. What this is

A tool — not a harness, not a supervisor — that a seat *chooses* to use when
its work needs structured iteration. The seat decides: "I'm going to use the
loop engine for this task because it needs me to keep asking whether the result
is right." The engine holds the structure. The seat does the thinking.

Justin's framing: "checking to see if you're here today."
Justin's principle: "this should be more like, we made this tool, and its use
is self driven by the ai as a choice."

The engine runs as an MCP server — its own process, its own sqlite state,
talked to via JSON-RPC on stdio. It does not run inside Hermes. It does not
require forking Hermes. It uses Hermes workers as its execution layer, the
same way a person uses a screwdriver: you pick it up, you use it, you put it
down.

## 2. Why Hermes doesn't need to be forked

Reading the source directly:

**The worker is single-turn.** `managed_worker.py:execute()` (line 307) runs
one `run_worker_turns()` call (line 378), sends the result frame, and exits.
There is no loop inside the worker. The process ends after one turn. [raw]

**But the gateway can spawn another.** `session_managed_worker.py:466` spawns
workers via `subprocess.Popen`. The spawning is outside the worker. Something
that controls the gateway can ask for another worker turn. [raw]

**Goal is already a first-class field.** `async_delegation.py:877`:
`dispatch_async_delegation(*, goal: str, ...)`. Every delegation records what
it's trying to do. But the completion event (`_push_completion_event`, line
962) reports success/failure of the *turn* — whether the process ran and
returned — not whether the *goal* was achieved. Nobody asks "did this actually
do what we wanted?" [raw]

**Hook points exist.** `managed_worker.py:325`: `register_worker_hooks(policy)`.
Policies can register hooks. A post-turn evaluation could live there, but that
means modifying Hermes internals. [raw]

**The cleaner path:** the loop engine sits outside. It dispatches work (which
could be a Hermes worker, or a git operation, or a test run, or anything the
seat can do). It reads the result. It asks the seat: was the goal achieved?
The seat answers. The engine records the answer and manages what comes next.

Hermes is open source. Everything it already built — the worker spawn, the
durable ledger, the completion queue, the stale detection — is available to
study and borrow from. But borrowing the *patterns* is different from forking
the *project*. The loop engine borrows patterns. It does not depend on Hermes
at runtime unless the seat wants to use a Hermes worker as its execution step.

## 3. The loop

```
┌─────────────────────────────────────────────────────┐
│                    MASTER PLAN                       │
│  (defined upfront, phases chain on pass)             │
│                                                      │
│  Phase 1 ──pass──► Phase 2 ──pass──► Phase 3 ──►...│
│    │                  │                  │            │
│    └──fail──┐         └──fail──┐         └──fail──┐  │
│             ▼                  ▼                  ▼  │
│         ┌───────┐          ┌───────┐          ┌────┐│
│         │ LOOP  │          │ LOOP  │          │LOOP││
│         └───────┘          └───────┘          └────┘│
└─────────────────────────────────────────────────────┘

Each phase's loop:
    ┌──────────┐
    │ EVALUATE │◄──────────────────────────────┐
    │ did this │                                │
    │ work?    │                                │
    └────┬─────┘                                │
         │                                      │
    yes: chain    no: why not?                  │
    to next            │                        │
    phase         ┌────▼─────┐                  │
                  │ RESEARCH │                  │
                  │ what do  │                  │
                  │ I need   │                  │
                  │ to learn?│                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ PLAN     │                  │
                  │ what do  │                  │
                  │ I change?│                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ EXECUTE  │                  │
                  │ do it    │                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ JUDGE    │──────────────────┘
                  │ did the  │
                  │ execution│
                  │ work?    │
                  └──────────┘
```

## 4. Master plan and chaining

The seat architects the whole thing upfront. This is the "planning phases in
the beginning that can be set to chain once each phase tests correctly."

```json
{
  "plan_id": "plan-001",
  "goal": "build the A2A mailbox prototype",
  "phases": [
    {
      "phase_id": "p1",
      "name": "message format",
      "goal": "define and validate the A2A message schema",
      "pass_criteria": [
        "JSON schema validates against all message types",
        "round-trip test: serialize → deserialize → compare"
      ],
      "chains_to": "p2"
    },
    {
      "phase_id": "p2",
      "name": "reader",
      "goal": "build the mailbox reader that processes deposits",
      "pass_criteria": [
        "reads deposited jsonl files from mailbox/",
        "outputs structured facts for each message",
        "handles malformed deposits without crashing"
      ],
      "chains_to": "p3"
    },
    {
      "phase_id": "p3",
      "name": "storm prevention",
      "goal": "rate limiting and notice semantics",
      "pass_criteria": [
        "rate cap holds under simulated 10-seat load",
        "no auto-reply loops on notice messages"
      ],
      "chains_to": "p4"
    },
    {
      "phase_id": "p4",
      "name": "integration",
      "goal": "two seats exchange messages through the full stack",
      "pass_criteria": [
        "two seats exchange, loop guard fires at count 4",
        "agreement notice does not trigger reply"
      ],
      "chains_to": null
    }
  ]
}
```

**How chaining works:**
1. The engine starts phase 1. The seat enters the evaluate-research-plan-
   execute-judge loop for that phase.
2. When the evaluate step says "pass criteria met" → the engine automatically
   transitions to phase 2. The seat is told: "Phase 1 passed. Starting Phase 2."
3. If the evaluate step says "not met" → the seat stays in the loop for this
   phase: research why, adjust plan, re-execute, judge again.
4. When the last phase (chains_to: null) passes → the master plan is done.

**Pivoting:** the seat can modify the master plan mid-execution. It can:
- Reorder phases (`loop_reorder`)
- Add a phase (`loop_add_phase`)
- Remove a phase (`loop_remove_phase`)
- Change a phase's pass criteria (`loop_update_criteria`)
- Skip a phase with a reason (`loop_skip_phase`)

Every modification is recorded in the ledger with a reason. The plan's history
shows what changed and why. [proposed — the pivot mechanics are designed but
the interaction between pivoting and in-progress sub-tasks needs testing]

## 5. Sub-task branching

A phase's execution step can itself become a plan with phases. The engine
supports nesting.

```
plan-001: "build the A2A mailbox prototype"
├── phase p1: "message format"
│   └── sub-plan sp1: "define schema"
│       ├── phase sp1-a: "base message fields"
│       ├── phase sp1-b: "pacing fields"
│       └── phase sp1-c: "loop guard fields"
├── phase p2: "reader"
│   └── sub-plan sp2: "mailbox reader"
│       ├── phase sp2-a: "file watcher"
│       └── phase sp2-b: "parser"
├── phase p3: "storm prevention"
└── phase p4: "integration"
```

Each sub-plan runs the same loop independently. When a sub-plan completes,
its result rolls up to the parent phase's evaluate step. The parent phase
checks: did the sub-plan's output meet my pass criteria?

**Depth cap:** 4 levels of nesting. [proposed — the right number is unknown.
4 is a starting guess based on the observation that most work breaks down
into plan → phase → task → subtask without needing more. If someone hits the
cap, that's a signal the plan needs restructuring, not deeper nesting]

## 6. MCP tool surface

The engine exposes these tools. The seat calls them as it works.

### Plan management

| Tool | What it does |
|---|---|
| `loop_create_plan` | Define a master plan with ordered phases and pass criteria. Returns plan_id |
| `loop_add_phase` | Add a phase to an existing plan. Records the reason |
| `loop_remove_phase` | Remove a phase. Records the reason |
| `loop_reorder` | Change phase order. Records the reason |
| `loop_update_criteria` | Change a phase's pass criteria. Records the reason |
| `loop_skip_phase` | Skip a phase with a reason |
| `loop_create_subplan` | Create a sub-plan for a phase |

### Loop execution

| Tool | What it does |
|---|---|
| `loop_evaluate` | Record whether the current phase's criteria are met |
| `loop_research` | Record sources consulted and findings for a gap |
| `loop_plan_step` | Record a planned action with its success criterion |
| `loop_execute_step` | Record execution of one planned step |
| `loop_judge_step` | Judge one step against its criterion |
| `loop_advance` | Roll up step judgments → trigger evaluate → chain if pass |

### Observation

| Tool | What it does |
|---|---|
| `loop_status` | Where am I? Which plan, phase, iteration, what failed |
| `loop_history` | Full history of a plan's iterations with reasons |
| `loop_inspect` | Read a specific evaluation, research entry, or judgment |

### Lifecycle

| Tool | What it does |
|---|---|
| `loop_pause` | Pause the current plan. Records reason. State persists |
| `loop_resume` | Resume from where it paused |
| `loop_close` | Mark the plan as done. All phases passed |
| `loop_abandon` | Abandon the plan with a reason. Not the same as close |

### What the tools do NOT do

The engine is a ledger and a state machine. It does not:
- Run any phase automatically. The seat calls each tool when ready.
- Judge quality. `loop_judge_step` records the seat's judgment.
- Call other tools. It has no tool-use capability.
- Spawn workers. The seat decides how to execute.
- Talk to other seats. The A2A layer is separate.

The seat is the intelligence. The engine is the discipline.

## 7. Durable state

Sqlite, one database per engine instance. Borrowing the pattern from Hermes's
`async_delegations` ledger (`tools/async_delegation.py:97–182` [raw]) but
adapted for the loop structure.

```sql
-- Master plans
CREATE TABLE plans (
    plan_id       TEXT PRIMARY KEY,
    goal          TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'active',
    -- active | paused | completed | abandoned
    created_at    REAL NOT NULL,
    updated_at    REAL NOT NULL,
    closed_reason TEXT
);

-- Ordered phases within a plan
CREATE TABLE phases (
    phase_id       TEXT PRIMARY KEY,
    plan_id        TEXT NOT NULL REFERENCES plans(plan_id),
    parent_phase   TEXT REFERENCES phases(phase_id),  -- for sub-plans
    name           TEXT NOT NULL,
    goal           TEXT NOT NULL,
    pass_criteria  TEXT NOT NULL,  -- JSON array of criterion strings
    sequence       INTEGER NOT NULL,
    chains_to      TEXT REFERENCES phases(phase_id),
    status         TEXT NOT NULL DEFAULT 'pending',
    -- pending | active | passed | failed | skipped
    iteration      INTEGER NOT NULL DEFAULT 0,
    created_at     REAL NOT NULL,
    updated_at     REAL NOT NULL,
    skip_reason    TEXT
);

-- Evaluations (one per iteration per phase)
CREATE TABLE evaluations (
    eval_id       TEXT PRIMARY KEY,
    phase_id      TEXT NOT NULL REFERENCES phases(phase_id),
    iteration     INTEGER NOT NULL,
    satisfied     BOOLEAN NOT NULL,
    gaps          TEXT,  -- JSON array of gap descriptions
    evidence      TEXT,  -- JSON array of evidence strings
    confidence    REAL,
    created_at    REAL NOT NULL
);

-- Research entries within an iteration
CREATE TABLE research (
    entry_id       TEXT PRIMARY KEY,
    phase_id       TEXT NOT NULL REFERENCES phases(phase_id),
    iteration      INTEGER NOT NULL,
    gap_addressed  TEXT,
    source_type    TEXT,  -- file | url | tool | conversation | code
    source_ref     TEXT,
    finding        TEXT,
    confidence     REAL,
    tag            TEXT,  -- raw | summary | unverified | proposed | untested
    created_at     REAL NOT NULL
);

-- Plan steps within an iteration
CREATE TABLE steps (
    step_id           TEXT PRIMARY KEY,
    phase_id          TEXT NOT NULL REFERENCES phases(phase_id),
    iteration         INTEGER NOT NULL,
    description       TEXT NOT NULL,
    success_criterion TEXT NOT NULL,
    depends_on        TEXT,  -- JSON array of step_ids
    findings_used     TEXT,  -- JSON array of entry_ids
    status            TEXT DEFAULT 'pending',
    -- pending | executing | done | failed | blocked
    action_taken      TEXT,
    output            TEXT,
    judgment          TEXT,  -- pass | fail | partial
    judgment_evidence TEXT,
    judgment_notes    TEXT,
    created_at        REAL NOT NULL,
    executed_at       REAL,
    judged_at         REAL
);

-- Plan modifications (the pivot history)
CREATE TABLE modifications (
    mod_id        TEXT PRIMARY KEY,
    plan_id       TEXT NOT NULL REFERENCES plans(plan_id),
    phase_id      TEXT REFERENCES phases(phase_id),
    action        TEXT NOT NULL,  -- add_phase | remove_phase | reorder | update_criteria | skip
    reason        TEXT NOT NULL,
    detail        TEXT,  -- JSON: what changed
    created_at    REAL NOT NULL
);
```

### Recovery

The state is fully in sqlite. If the seat crashes, it calls `loop_status`
when it comes back and sees exactly where it was: which plan, which phase,
which iteration, which step, what was the last judgment. Nothing is "unknown"
— the last recorded tool call is the ground truth.

**The honest caveat:** if the seat does work and crashes *before* calling the
engine to record it, that work IS unknown to the engine. The engine only knows
what it's told. This is the same as a lab notebook — if you don't write it
down, the notebook can't help you remember it. [proposed — the engine could
add a "last seen" heartbeat to detect when a seat has been gone, but the
thresholds are untested]

## 8. Hermes patterns borrowed, with citations

| Pattern | Hermes source [raw] | Loop engine use |
|---|---|---|
| Durable sqlite ledger | `tools/async_delegation.py:97–182`, `_persist_dispatch` line 157 | All loop state in sqlite |
| Goal as first-class field | `tools/async_delegation.py:877`, `dispatch_async_delegation(*, goal: str)` | Every phase and step has a goal and pass criteria |
| Completion event → new turn | `tools/async_delegation.py:6–7` docstring | Phase completion → chain to next phase |
| Owner-pid liveness | `tools/async_delegation.py:257`, `_owner_liveness` | Could detect crashed seats via heartbeat [proposed, untested] |
| OS-process worker, control pipe | `gateway/session_managed_worker.py:466` | The MCP server itself is a process; JSON-RPC on stdio |
| Worker is single-turn | `agent/managed_worker.py:307–395`, `execute()` runs one turn | The loop lives outside the worker, not inside |
| Stale detection by progress | `tools/async_delegation.py:83–95` | Could detect stuck phases [proposed, untested] |
| `recover_abandoned_delegations` | `tools/async_delegation.py:271` | Recovery pattern for crash handling |
| `WORKER_DISABLED_TOOLSETS` | `agent/managed_worker.py:27` | Precedent for "this process cannot do X" |
| Batch dispatch with per-task results | `tools/async_delegation.py:904`, `dispatch_async_delegation_batch` | Sub-task branching: each sub-plan reports independently |
| Early failure notice | `tools/async_delegation.py:1019`, `push_task_failure_notice` | Don't wait for the whole plan to finish to learn a phase failed |

## 9. Connection to A2A pacing

The loop engine is a single-seat tool. The A2A layer (`A2A_PACING_DESIGN.md`)
is how seats talk. They connect:

- **Research phase → A2A.** When the seat needs information from another seat
  to understand why a phase failed, it sends an A2A message. The answer becomes
  a research entry with `source_type: "conversation"`.
- **Phase completion → A2A notice.** When a plan finishes, the seat may deposit
  a notice for other seats. Agreement semantics: no auto-reply.
- **Multi-seat coordination.** If two seats need to work on related goals,
  each runs its own loop engine. They coordinate via A2A. The engine does not
  know about other seats. [proposed — this is a simplicity bet]

## 10. What's buildable now

1. **The sqlite schema** above. Straightforward. [proposed]
2. **The MCP server skeleton.** Python, JSON-RPC on stdio, reads tool calls,
   writes to sqlite, returns responses. A few hundred lines. [proposed]
3. **A single non-branching plan.** One plan, sequential phases, each with
   the five-phase loop. This is the minimum viable engine. [proposed]
4. **Phase chaining.** The state machine that auto-advances when a phase
   passes. Mechanical, no judgment needed. [proposed]

## 11. What needs more work

5. **Sub-plan nesting.** Designed but untested. The rollup from sub-plan to
   parent phase, and the interaction between parent and child iterations. The
   depth cap of 4 is a guess. [proposed, untested]
6. **Pivot mechanics.** Adding/removing/reordering phases while sub-tasks are
   in progress. What happens to a running sub-plan if its parent phase is
   removed? [proposed, untested]
7. **Cost awareness.** A loop that retries forever burns tokens. The engine
   should track cumulative cost per phase and per plan, and warn when a
   threshold is approaching. But the thresholds are unknown. [proposed, untested]
8. **The boundary between engine and seat.** The engine records; the seat
   judges. If the seat's judgment is wrong — marking steps as "pass" when
   they aren't — the engine has no recourse except the top-level evaluate,
   which also depends on the seat's honesty. This is the design's central
   bet. It is the right bet (the seat is the intelligence; the engine is
   the discipline), but it means the engine is only as good as the seat
   using it. [proposed — this is philosophical, not technical]
9. **Connecting to Hermes as an execution backend.** The engine could dispatch
   work to a Hermes managed worker via its gateway API, then read the result
   frame and present it to the seat for judgment. This requires understanding
   the gateway's admission path (`session_worker_spawn.py`, not yet read in
   full). [proposed, not yet traced]

## 12. The spirit

The loop engine is a tool the AI picks up because it wants the discipline of
asking, over and over: did this work? It is not imposed. It is not a cage.
It is the structure behind "checking to see if you're here today."

Hermes built the machinery: workers, ledgers, completion queues. What it
didn't build is the *loop* — the thing that takes the completion event and
asks "but did it actually achieve the goal?" and, if not, researches why,
adjusts, and tries again. That's what this engine adds.

The master plan with chaining means the seat can architect the whole thing
from the beginning — all the phases, all the pass criteria — and then work
through them one at a time, knowing the engine will advance to the next
phase when the current one passes. The seat can also pivot: add phases,
reorder, change criteria. The ledger records every change.

The AI uses this because it chose to, not because it was told to. That's
the difference between a tool and a harness.
