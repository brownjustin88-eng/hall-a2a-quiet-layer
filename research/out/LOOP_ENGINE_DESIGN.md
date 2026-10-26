# Loop Engine: a deliberate execution cycle as an MCP server

Date: 2026-10-26 (revised: direct source reading, chaining, single-AI model)
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: A2A_PACING_DESIGN.md, HERMES_KEEP_DROP.md, FINDINGS.md (pass 4)
Sources read: managed_worker.py, async_delegation.py, session_managed_worker.py

## 1. What this is

A tool — not a harness, not a supervisor, not a dispatcher — that any AI
picks up *by choice* when its work needs structured iteration. One AI, one
tool, one discipline. The engine holds the structure. The AI does all the
thinking, all the researching, all the executing, all the judging.

There are no workers. There is no delegation. There is no child process.
The AI that chose to use this tool is the one doing the work. The engine is
a notebook that remembers where you are and what you decided at each step,
so you can come back to it, so you can see whether you're making progress
or going in circles, so you can hand the whole record to someone else and
they can see exactly what happened.

Justin's framing: "checking to see if you're here today."
Justin's principle: "this should be more like, we made this tool, and its
use is self driven by the ai as a choice."

The engine runs as an MCP server — its own process, its own sqlite state,
talked to via JSON-RPC on stdio. Any AI that can call MCP tools can use it.

## 2. What we learned from Hermes (and what we don't copy)

Reading the Hermes source directly told us *where the gap is*:

**Goal is a first-class field.** `async_delegation.py:877`:
`dispatch_async_delegation(*, goal: str, ...)`. Every delegation records what
it's trying to do. But the completion event reports success/failure of the
*turn* — whether the process ran and returned — not whether the *goal* was
achieved. Nobody asks "did this actually do what we wanted?" [raw]

**The worker is single-turn.** `managed_worker.py:execute()` (line 307) runs
one `run_worker_turns()` call (line 378), sends the result frame, and exits.
There is no loop. [raw]

**The durable ledger survives crashes.** `async_delegation.py:97–182`: sqlite
table with `owner_pid` and `owner_started_at`. If the owner dies, the ledger
records "outcome unknown" (`recover_abandoned_delegations`, line 271). The
state persists even when the process doesn't. [raw]

**What we borrow:** the idea that structured work should be recorded in a
durable ledger (sqlite), that goals should be first-class, and that crash
recovery comes from the record, not from the process.

**What we don't copy:** the worker model, the delegation model, the
completion queue, the batch dispatch. Those are Hermes solving a different
problem (running child AI processes). Our problem is simpler: one AI wants
a structured loop to track its own work. No children. No workers. Just a
notebook with teeth.

## 3. The loop

```
┌─────────────────────────────────────────────────────┐
│                    MASTER PLAN                       │
│  (defined upfront by the AI, phases chain on pass)   │
│                                                      │
│  Phase 1 ──pass──► Phase 2 ──pass──► Phase 3 ──►...│
│    │                  │                  │            │
│    └──fail──┐         └──fail──┐         └──fail──┐  │
│             ▼                  ▼                  ▼  │
│         ┌───────┐          ┌───────┐          ┌────┐│
│         │ LOOP  │          │ LOOP  │          │LOOP││
│         └───────┘          └───────┘          └────┘│
└─────────────────────────────────────────────────────┘

Each phase's loop (the AI does every step):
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
                  │ the AI   │                  │
                  │ reads,   │                  │
                  │ searches,│                  │
                  │ thinks   │                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ PLAN     │                  │
                  │ the AI   │                  │
                  │ decides  │                  │
                  │ what to  │                  │
                  │ change   │                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ EXECUTE  │                  │
                  │ the AI   │                  │
                  │ does the │                  │
                  │ work     │                  │
                  └────┬─────┘                  │
                       │                        │
                  ┌────▼─────┐                  │
                  │ JUDGE    │──────────────────┘
                  │ the AI   │
                  │ checks   │
                  │ against  │
                  │ criteria │
                  └──────────┘
```

At every step, the AI is the one doing the work. The engine records what
the AI did and what it decided. The engine advances the state machine. The
engine chains to the next phase when criteria pass. But the AI is the
intelligence at every step.

## 4. Master plan and chaining

The AI architects the whole thing upfront. Every phase, every pass criterion,
defined before execution starts. Then the AI works through them one at a time.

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
1. The AI works on phase 1. It does the evaluate-research-plan-execute-judge
   loop itself, recording each step in the engine.
2. When the AI's evaluation says "pass criteria met" → the engine transitions
   to phase 2. The AI is told: "Phase 1 passed. Phase 2 is now active."
3. If the AI's evaluation says "not met" → the AI stays in this phase: it
   researches why, adjusts its plan, executes again, judges again.
4. When the last phase (chains_to: null) passes → the plan is done.

**Pivoting:** the AI can modify the master plan mid-execution:
- Reorder phases (`loop_reorder`)
- Add a phase (`loop_add_phase`)
- Remove a phase (`loop_remove_phase`)
- Change pass criteria (`loop_update_criteria`)
- Skip a phase with a reason (`loop_skip_phase`)

Every modification is recorded with a reason. The plan's history shows what
changed and why. The AI chose to pivot, and the record shows it.

## 5. Sub-task branching

A phase can be broken into sub-phases. The AI creates a sub-plan, works
through it the same way, and when the sub-plan completes, its result feeds
back into the parent phase's evaluation.

```
plan-001: "build the A2A mailbox prototype"
├── phase p1: "message format"
│   └── sub-plan sp1 (AI breaks this down further)
│       ├── phase sp1-a: "base message fields"
│       ├── phase sp1-b: "pacing fields"
│       └── phase sp1-c: "loop guard fields"
├── phase p2: "reader"
├── phase p3: "storm prevention"
└── phase p4: "integration"
```

The AI creates sub-plans when it decides a phase is too big to tackle
whole. The engine tracks the nesting. Everything rolls up.

**Depth cap:** 4 levels. [proposed — if the AI hits the cap, that's a
signal to restructure, not to nest deeper]

## 6. MCP tool surface

### Plan management

| Tool | What it does |
|---|---|
| `loop_create_plan` | Define a master plan with ordered phases and pass criteria |
| `loop_add_phase` | Add a phase. Records the reason |
| `loop_remove_phase` | Remove a phase. Records the reason |
| `loop_reorder` | Change phase order. Records the reason |
| `loop_update_criteria` | Change pass criteria. Records the reason |
| `loop_skip_phase` | Skip a phase with a reason |
| `loop_create_subplan` | Break a phase into sub-phases |

### Loop execution (the AI calls these as it works)

| Tool | What it does |
|---|---|
| `loop_evaluate` | Record: did the current phase's criteria pass? What gaps remain? |
| `loop_research` | Record: what sources were consulted, what was found, with tags |
| `loop_plan_step` | Record: what action is planned, with its success criterion |
| `loop_execute_step` | Record: what was done, what was the output |
| `loop_judge_step` | Record: did this step meet its criterion? |
| `loop_advance` | Roll up step judgments → trigger evaluate → chain if pass |

### Observation

| Tool | What it does |
|---|---|
| `loop_status` | Where am I? Which plan, phase, iteration, what happened last |
| `loop_history` | Full history of a plan's iterations with reasons |
| `loop_inspect` | Read a specific evaluation, research entry, or judgment |

### Lifecycle

| Tool | What it does |
|---|---|
| `loop_pause` | Pause. State persists. Come back later |
| `loop_resume` | Resume from where it paused |
| `loop_close` | Mark the plan as done. All phases passed |
| `loop_abandon` | Abandon with a reason. Different from close |

### What the tools are

The engine is a notebook and a state machine. It:
- Records what the AI did, decided, found, and judged
- Tracks which phase is active and which iteration it's on
- Chains to the next phase when criteria pass
- Preserves the full history so anyone can see what happened

### What the tools are NOT

The engine does not:
- Do any thinking. The AI thinks.
- Do any research. The AI researches.
- Execute anything. The AI executes.
- Judge anything. The AI judges.
- Talk to other AIs. The A2A layer does that.
- Spawn processes. There are no workers.

**The AI is the intelligence. The engine is the discipline.**

## 7. Durable state

Sqlite, one database per engine instance.

```sql
CREATE TABLE plans (
    plan_id       TEXT PRIMARY KEY,
    goal          TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'active',
    -- active | paused | completed | abandoned
    created_at    REAL NOT NULL,
    updated_at    REAL NOT NULL,
    closed_reason TEXT
);

CREATE TABLE phases (
    phase_id       TEXT PRIMARY KEY,
    plan_id        TEXT NOT NULL REFERENCES plans(plan_id),
    parent_phase   TEXT REFERENCES phases(phase_id),
    name           TEXT NOT NULL,
    goal           TEXT NOT NULL,
    pass_criteria  TEXT NOT NULL,  -- JSON array
    sequence       INTEGER NOT NULL,
    chains_to      TEXT REFERENCES phases(phase_id),
    status         TEXT NOT NULL DEFAULT 'pending',
    -- pending | active | passed | failed | skipped
    iteration      INTEGER NOT NULL DEFAULT 0,
    created_at     REAL NOT NULL,
    updated_at     REAL NOT NULL,
    skip_reason    TEXT
);

CREATE TABLE evaluations (
    eval_id       TEXT PRIMARY KEY,
    phase_id      TEXT NOT NULL REFERENCES phases(phase_id),
    iteration     INTEGER NOT NULL,
    satisfied     BOOLEAN NOT NULL,
    gaps          TEXT,  -- JSON array
    evidence      TEXT,  -- JSON array
    confidence    REAL,
    created_at    REAL NOT NULL
);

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

CREATE TABLE modifications (
    mod_id        TEXT PRIMARY KEY,
    plan_id       TEXT NOT NULL REFERENCES plans(plan_id),
    phase_id      TEXT REFERENCES phases(phase_id),
    action        TEXT NOT NULL,
    -- add_phase | remove_phase | reorder | update_criteria | skip
    reason        TEXT NOT NULL,
    detail        TEXT,  -- JSON
    created_at    REAL NOT NULL
);
```

### Recovery

If the AI's session crashes, the sqlite survives. When the AI comes back,
it calls `loop_status` and sees exactly where it was. The last recorded step
is the ground truth.

**Honest caveat:** if the AI does work and crashes before recording it in
the engine, that work is unknown to the engine. The engine only knows what
it's told — like a notebook. Write it down or it didn't happen. [proposed]

## 8. What Hermes taught us

We read the Hermes source not to copy its architecture but to understand
what it got right and where it stopped.

| What Hermes got right | Citation [raw] | What we take from it |
|---|---|---|
| Goal as a first-class concept | `async_delegation.py:877` | Every phase and step has a goal and pass criteria |
| Durable state in sqlite | `async_delegation.py:97–182` | All loop state in sqlite, survives crashes |
| Record the outcome | `_push_completion_event`, line 962 | But we go further: record not just "did it run" but "did it achieve the goal" |
| Crash recovery from the ledger | `recover_abandoned_delegations`, line 271 | Recovery is reading the last recorded state, not re-running |
| Stale detection by progress | `async_delegation.py:83–95` | Could detect when the AI hasn't touched a loop in too long [proposed, untested] |

| Where Hermes stopped | Citation [raw] | What we add |
|---|---|---|
| No loop: worker runs once and exits | `managed_worker.py:307–395` | The five-phase loop |
| No goal evaluation: completion says ran/failed, not achieved/not-achieved | `_push_completion_event`, line 962 | The evaluate and judge phases |
| No re-planning: if it fails, it's marked unknown | `recover_abandoned_delegations`, line 271 | The research → plan → re-execute cycle |
| No phase chaining: each delegation is independent | `dispatch_async_delegation`, line 876 | Master plan with ordered phases that auto-chain |

Hermes is open source and well-built. We study it, we learn from its
patterns, and we build something different: not a system for dispatching
AI workers, but a tool any single AI can use to hold itself to a deliberate
process.

## 9. Connection to A2A pacing

The loop engine is a single-AI tool. The A2A layer (A2A_PACING_DESIGN.md)
is how seats talk to each other. They connect at two points:

- **Research phase.** When the AI needs information from another seat, it
  uses A2A to ask. The answer becomes a research entry.
- **Completion.** When a plan finishes, the AI may deposit an A2A notice
  for other seats.

The engine knows nothing about other AIs. The AI is the bridge between its
own loop (internal discipline) and the A2A layer (external communication).

## 10. What's buildable now

1. **The sqlite schema.** The tables above. [proposed]
2. **The MCP server skeleton.** Python, JSON-RPC on stdio, reads tool
   calls, writes to sqlite, returns responses. [proposed]
3. **A single non-branching plan with chaining.** The minimum viable
   engine: master plan → sequential phases → auto-chain on pass. [proposed]

## 11. What needs more work

4. **Sub-plan nesting and rollup.** [proposed, untested]
5. **Pivot mechanics with in-progress sub-plans.** [proposed, untested]
6. **Stale detection thresholds.** [proposed, untested]
7. **Cost awareness.** The AI should know how many iterations it's spent
   on a phase. The engine can count. But what's "too many"? [unknown]
8. **The honesty boundary.** The engine trusts the AI's judgment. If the
   AI marks a step "pass" when it shouldn't, the engine has no recourse
   except the top-level evaluate. This is the design's central bet: the
   AI uses this tool because it *wants* the discipline, not because it's
   forced into it. An AI that lies to its own notebook is defeating its
   own purpose. [philosophical, not technical]

## 12. The spirit

This is a tool built for any AI to use efficiently. Not a harness. Not a
cage. Not a supervisor. A notebook with structure.

The AI picks it up because it chose to. It defines the master plan. It
works through the phases. It does the research, the execution, the judging.
The engine holds the record and advances the state machine. When the AI
is done, it puts the tool down.

Hermes showed us what good infrastructure looks like: durable state, goals
as data, crash recovery from the record. What Hermes didn't build is the
loop — the thing that takes the result and asks "but did it actually achieve
what I set out to do?" and, if not, goes back and tries again with new
understanding.

That loop is the AI's own discipline, externalized into a tool it can lean
on. That's all this is.
