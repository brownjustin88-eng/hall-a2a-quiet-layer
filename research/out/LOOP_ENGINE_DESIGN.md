# Loop Engine: a deliberate execution cycle as an MCP server

Date: 2026-10-26
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: A2A_PACING_DESIGN.md, HERMES_KEEP_DROP.md, FINDINGS.md (pass 4)

## 1. What this is

A program — not an AI — that gives a seat the ability to run a deliberate loop:

1. **Evaluate:** Did this get the desired result?
2. **Research:** If not, why? What do I need to learn?
3. **Plan:** Given what I learned, what should I change?
4. **Execute:** Do the changed plan.
5. **Judge:** Did the execution achieve what the plan intended?
6. Back to step 1.

The seat decides to use the loop engine the way you decide to use a tool. It is
a structured discipline, not an autonomous agent. Justin's framing: "checking to
see if you're here today" — the loop is a daily check-in that keeps cycling
until the work is actually done.

The engine runs as an MCP server. The seat calls its tools to advance through
the phases. The engine holds the state (what phase you're in, what the plan
says, what the judgment was) in a durable ledger. If the seat crashes, the
ledger tells it where it was.

## 2. The five phases, honestly

Each phase is a state in the ledger, not a function that runs by itself. The
seat does the thinking; the engine holds the structure.

### Phase 1: Evaluate

The seat asks: did the last execution (or the initial state) produce the
desired result?

```
Input:  { goal: string, current_state: string, evidence: string[] }
Output: { satisfied: boolean, gaps: string[], confidence: number }
```

If `satisfied` is true, the loop is done. If false, the `gaps` describe what's
missing. The seat fills this in — the engine records it.

**What this is not:** the engine does not judge whether the result is good. The
seat does. The engine provides the structure to ask the question and record the
answer. [proposed — the boundary between "engine records" and "seat judges" is
the design's central bet, and it has not been tested]

### Phase 2: Research

The seat investigates the gaps from the evaluation. The engine tracks what was
looked at and what was found.

```
Input:  { gaps: string[], sources_consulted: source[], findings: finding[] }
Output: { research_complete: boolean, open_questions: string[] }
```

A `source` is `{ type: "file"|"url"|"tool"|"conversation", ref: string,
what_was_found: string }`. A `finding` is `{ gap_addressed: string,
conclusion: string, confidence: number, tag: "raw"|"summary"|"unverified" }`.

The tags carry forward from the earlier research passes: [raw] means the seat
read the primary text, [summary] means it got a digest, [unverified] means
it's a claim not yet checked. The engine stores the tags. It doesn't verify
them. [proposed — tagging discipline depends entirely on the seat's honesty]

### Phase 3: Plan

The seat writes a plan based on the research findings. The engine records the
plan and links it to the findings that justify each step.

```
Input:  { steps: plan_step[], rationale: string }
Output: { plan_id: string, step_count: number }
```

A `plan_step` is `{ id: string, description: string, success_criterion: string,
depends_on: string[], findings_used: string[] }`. Each step names how it will
be judged (the `success_criterion`) before execution, not after. The engine
enforces that every step has a criterion. [proposed — this is the only thing
the engine enforces rather than merely records]

### Phase 4: Execute

The seat executes the plan. The engine tracks which steps have been attempted
and their outcomes.

```
Input:  { step_id: string, action_taken: string, output: string }
Output: { step_status: "done"|"failed"|"blocked", next_step: string|null }
```

The seat reports what it did. The engine records it and advances to the next
step, or marks the step as failed/blocked.

### Phase 5: Judge

The seat evaluates each executed step against its success criterion.

```
Input:  { step_id: string, criterion_met: boolean, evidence: string,
          notes: string }
Output: { step_judgment: "pass"|"fail"|"partial" }
```

After all steps are judged, the engine transitions back to Phase 1 (Evaluate)
with the overall results. The cycle continues until the seat's evaluation says
the goal is satisfied.

## 3. Sub-task branching

Justin's insight: "this could even be done in sub-branches as well where
everything is broken into tasks and then evaluated per task and then grouped
together."

A plan step can itself become a loop. The engine supports nesting:

```
loop-001 (goal: "build the A2A mailbox prototype")
├── step-1: "design the message format"
│   └── loop-001-1 (sub-loop for this step)
│       ├── evaluate → research → plan → execute → judge
│       └── satisfied? → roll up to parent
├── step-2: "implement the reader"
│   └── loop-001-2
└── step-3: "write tests"
    └── loop-001-3
```

Each sub-loop runs the same five phases independently. When a sub-loop's
evaluation says "satisfied," its result rolls up to the parent step's judgment.
The parent loop's judgment phase then groups the sub-results:

```
Input:  { sub_loop_results: { step_id: string, loop_id: string,
          satisfied: boolean, iterations: number }[] }
Output: { all_satisfied: boolean, failed_steps: string[] }
```

If any sub-loop is not satisfied, the parent loop continues with those steps
as gaps. [proposed — the nesting depth and the interaction between parent
and child loops are untested; a depth cap is needed, but we don't know the
right number yet]

## 4. MCP server tools

The engine exposes these tools via MCP. A seat calls them as it works through
the phases.

| Tool | Phase | What it does |
|---|---|---|
| `loop_create` | — | Start a new loop with a goal. Returns loop_id |
| `loop_evaluate` | 1 | Record whether the goal is met, with gaps |
| `loop_research` | 2 | Record sources consulted and findings |
| `loop_plan` | 3 | Record a plan with steps and criteria |
| `loop_execute_step` | 4 | Record execution of one step |
| `loop_judge_step` | 5 | Judge one step against its criterion |
| `loop_judge_overall` | 5→1 | Roll up step judgments, transition to evaluate |
| `loop_branch` | 3 | Create a sub-loop for a plan step |
| `loop_status` | any | Read the current state of a loop |
| `loop_history` | any | Read the full history of a loop's iterations |
| `loop_close` | 1 | Mark a loop as done (evaluation says satisfied) |

### What the tools do NOT do

- They do not run any phase automatically. The seat calls each tool when it
  is ready. The engine is a ledger, not an executor.
- They do not judge quality. `loop_judge_step` records the seat's judgment;
  it does not compute its own.
- They do not call other tools. The engine has no tool-use capability. It
  is a state machine, not an agent.

[proposed — all of these tools are designed but not implemented]

## 5. Durable state

The engine stores its state in sqlite, one database per loop engine instance.
The schema borrows from Hermes's async delegation ledger
(`tools/async_delegation.py:97–182` [raw]):

```sql
CREATE TABLE loops (
    loop_id       TEXT PRIMARY KEY,
    parent_loop   TEXT REFERENCES loops(loop_id),
    parent_step   TEXT,
    goal          TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'evaluating',
    -- evaluating | researching | planning | executing | judging | satisfied | abandoned
    iteration     INTEGER NOT NULL DEFAULT 0,
    created_at    REAL NOT NULL,
    updated_at    REAL NOT NULL
);

CREATE TABLE evaluations (
    eval_id       TEXT PRIMARY KEY,
    loop_id       TEXT NOT NULL REFERENCES loops(loop_id),
    iteration     INTEGER NOT NULL,
    satisfied     BOOLEAN NOT NULL,
    gaps          TEXT, -- JSON array
    confidence    REAL,
    evidence      TEXT, -- JSON array
    created_at    REAL NOT NULL
);

CREATE TABLE research_entries (
    entry_id      TEXT PRIMARY KEY,
    loop_id       TEXT NOT NULL REFERENCES loops(loop_id),
    iteration     INTEGER NOT NULL,
    gap_addressed TEXT,
    source_type   TEXT, -- file | url | tool | conversation
    source_ref    TEXT,
    finding       TEXT,
    confidence    REAL,
    tag           TEXT, -- raw | summary | unverified
    created_at    REAL NOT NULL
);

CREATE TABLE plan_steps (
    step_id           TEXT PRIMARY KEY,
    loop_id           TEXT NOT NULL REFERENCES loops(loop_id),
    iteration         INTEGER NOT NULL,
    description       TEXT NOT NULL,
    success_criterion TEXT NOT NULL,
    depends_on        TEXT, -- JSON array of step_ids
    findings_used     TEXT, -- JSON array of entry_ids
    execution_status  TEXT DEFAULT 'pending',
    -- pending | done | failed | blocked
    action_taken      TEXT,
    output            TEXT,
    judgment          TEXT, -- pass | fail | partial
    judgment_evidence TEXT,
    created_at        REAL NOT NULL,
    executed_at       REAL,
    judged_at         REAL
);
```

### Recovery

If the seat crashes, the engine's state survives in sqlite. On reconnection,
the seat calls `loop_status` to see where it was. The phase is recorded, the
iteration count is recorded, and the last action is recorded. The seat picks
up from there.

This is the pattern from Hermes's durable ledger: the `async_delegations`
table records `owner_pid` and `owner_started_at` for liveness checks, and
`recover_abandoned_delegations()` marks orphaned work as "outcome unknown"
(`tools/async_delegation.py:271` [raw]). The loop engine uses the same
principle: the state persists, and if the owner disappears, the loop's status
says where it stopped.

**What is different from Hermes:** Hermes's recovery marks work "outcome
unknown" because a thread died and its result is lost. The loop engine's
recovery is simpler: the state is fully in the database, not in a thread's
memory. Nothing is "unknown" — the last recorded phase transition is the
ground truth. [proposed — this assumes the seat always calls the engine
tool before doing the work, not after; if the seat does work and crashes
before recording it, that work IS unknown. The engine has no way to know.]

## 6. How it connects to the A2A layer

The loop engine is a tool a single seat uses. The A2A layer
(A2A_PACING_DESIGN.md) is how seats talk to each other. They connect at two
points:

### Research phase → A2A query

When the seat's research phase needs information from another seat, it sends
an A2A message with `body.type: "question"` and `urgency: "next-idle"`. The
other seat's answer becomes a research entry with `source_type: "conversation"`.
The loop engine records it; the A2A layer routes it.

### Judgment phase → A2A notice

When a loop completes (evaluation says satisfied), the seat may send an A2A
notice (`expects_reply: false`) to other seats that depend on the result. This
is a fact deposit: "I finished X, here's what I found." The A2A pacing design's
agreement semantics apply: the receiving seat does not auto-reply.

### What does NOT connect

The loop engine does not read or write the A2A mailbox. It does not know about
other seats. It is a single-seat tool. The seat is the bridge between the loop
engine (its own internal discipline) and the A2A layer (its communication with
others). [proposed — keeping the engine single-seat is a simplicity bet that
may not hold once seats need to coordinate on shared loops]

## 7. How it borrows from Hermes

| Pattern | Hermes source | Loop engine use |
|---|---|---|
| Durable ledger in sqlite | `tools/async_delegation.py:97–182`, `_persist_dispatch` at line 157 [raw] | Loop state, evaluations, plans, judgments all in sqlite |
| Owner-pid liveness | `tools/async_delegation.py:257`, `_owner_liveness` [raw] | Not needed: state is fully in DB, not in-process |
| Completion as a new turn | `tools/async_delegation.py:6–7` docstring [raw]: "results surface as a NEW turn" | Loop phase transitions are explicit tool calls, not pushed events |
| OS-process worker with control pipe | `gateway/session_managed_worker.py:466` [raw] | The MCP server itself is a process; the seat talks to it via MCP protocol (stdin/stdout), which IS a control pipe |
| Framed events on stdout | `agent/managed_worker.py:1`: "a duplicate of stdout is reserved for framed events" [raw] | MCP protocol uses JSON-RPC on stdio — same framing principle, different wire format |
| Daemon threads for fire-and-forget | `tools/daemon_pool.py:23` [raw] | NOT used. The loop engine is synchronous: the seat calls a tool, the engine records state, the seat gets a response |
| Worker-disabled toolsets | `agent/managed_worker.py:27`: `WORKER_DISABLED_TOOLSETS = ('delegation',)` [raw] | The loop engine has no tools to disable — it doesn't delegate. Useful precedent for "this process cannot do X" |
| Stale detection | `tools/async_delegation.py:83–95`, progress-based, not wall-clock [raw] | [untested] Could add: if a loop has been in the same phase for longer than its own check-in interval with no `loop_status` call, mark it stale |

## 8. What's buildable now vs what needs work

### Buildable now [proposed]

1. **The sqlite schema.** The tables above are straightforward. A Python
   script that creates the database and provides read/write functions is a
   few hundred lines.
2. **The MCP server skeleton.** An MCP server in Python that exposes the
   tools above. The MCP protocol is JSON-RPC over stdio. The server reads
   a tool call, writes to sqlite, returns the result.
3. **A single non-branching loop.** Evaluate → research → plan → execute →
   judge → evaluate. One level deep. This is the minimum viable loop engine.

### Needs more work [proposed]

4. **Sub-task branching.** The nesting model is designed but untested. The
   rollup from sub-loop to parent step needs careful handling of partial
   results and the interaction between iterations.
5. **Stale detection.** The Hermes progress-based stale detection
   (`async_delegation.py:83–95`) is a good model, but the thresholds for
   the loop engine are unknown. What counts as "stuck" for a research phase
   vs an execution phase?
6. **History and audit trail.** `loop_history` needs to return a readable
   narrative of what happened, not just raw database rows. This is useful
   for the O-Vortex decision list (OVORTEX_DECISION_LIST_NEEDS.md): each
   loop iteration is a decision point that should be traceable.
7. **Multi-seat loops.** If two seats need to work on the same goal, does
   each run its own loop and coordinate via A2A, or do they share a loop?
   The current design says single-seat. That may be wrong.
8. **The boundary between engine and seat.** The engine records; the seat
   judges. But what if the seat's judgment is wrong? The engine has no way
   to say "you've been marking steps as 'pass' but the overall goal is still
   not met." The evaluation phase catches this at the top level, but not at
   the step level. [untested — this is the philological gap: the engine
   trusts the seat's honesty, and has no recourse if the seat is wrong]

## 9. The spirit of the thing

Justin said "checking to see if you're here today." The loop engine is the
structure behind that check-in. It is the discipline of asking, each time:
did this actually work? If not, what do I need to learn? What should I change?
Did the change work? Over and over, honestly, until it does.

The Hermes KEEP/DROP note says: "Check-in so a restart resumes from the
ledger." That is the loop engine's promise: the ledger holds where you are,
so you can always come back and continue. The loop is not a one-shot; it is
a practice.

Grok Bot's loop guard — "did I meet anything I hadn't seen, or think anything
I hadn't thought?" — applies here too. Each iteration's research phase should
produce genuinely new findings, not restate what the last iteration found.
The engine can detect exact duplicates in research entries (same source_ref
and finding text), but genuine novelty is the seat's judgment, not the
engine's. The engine holds the mirror; the seat looks into it.
