# Hermes Loop: Deliberate Execution Engine + Quiet Layer

A fork-ready extension for [Hermes](https://github.com/NousResearch/hermes-agent) that
adds a deliberate execution loop, A2A (agent-to-agent) mailbox, deterministic
perception (eyes), and per-topic decision records (O-Vortex).

## What this is

**One AI, one tool, one discipline.** The loop engine gives an AI a structured
notebook for tracking its own work: evaluate → research → plan → execute → judge.
Each step is recorded in sqlite. The AI chooses when to pivot, when to continue,
and when to stop. The judge advises but does not constrain.

The quiet layer (A2A mailbox) handles agent-to-agent messaging with pacing
controls, loop guards to prevent runaway ping-pong, and TTL-based expiry.

The eyes module provides deterministic perception for a text world, reading a
character legend and producing structured facts (JSON) about what is visible.

O-Vortex topic instances store conscious decision records with full traceability
back to Hall room conversations and A2A exchanges.

## Governing principle

> This is to help AI and not hinder them, so all decisions should be made
> in such a way.

No hard caps. The AI chooses. The judge advises. Everything is recorded.

## Components

| Module | Purpose | Tests |
|--------|---------|-------|
| `loop_engine/` | Deliberate execution loop with sqlite state | 24 |
| `a2a_mailbox/` | Agent-to-agent message deposit and reader | 22 |
| `eyes/` | Deterministic text world perception parser | 8 |
| `ovortex/` | Per-topic decision records with traceability | 12 |
| `tests/test_sub_plans.py` | Sub-plan nesting and pivot mechanics | 10 |
| `tests/test_integration.py` | Full pipeline: eyes → A2A → O-Vortex → decision | 2 |
| **Total** | | **172** |

## Quick start

```bash
# Run all tests
python -m unittest discover -s tests -v

# Run the loop engine demo
python examples/demo_api_endpoint.py

# Run the A2A mailbox demo
python examples/demo_a2a_mailbox.py

# Run the research pivot demo
python examples/demo_research_pivot.py
```

## Architecture

```
┌──────────────────────────────────────────────────┐
│  Sovereign Terminal (mech suit)                   │
│  ┌────────────────────────────────────────────┐  │
│  │  A2A Mailbox (quiet layer)                 │  │
│  │  - JSONL per-seat files with flock          │  │
│  │  - Pacing: now / next-idle / when-ready    │  │
│  │  - Loop guards prevent runaway exchanges   │  │
│  └────────────────────────────────────────────┘  │
│  ┌─────────────┐  ┌──────────────────────────┐  │
│  │  O-Vortex    │  │  Loop Engine              │  │
│  │  decisions.db│  │  eval → plan → execute    │  │
│  │  facts.db    │  │  → judge → advance/pivot  │  │
│  │  exchanges.db│  │  sqlite + WAL             │  │
│  └─────────────┘  └──────────────────────────┘  │
│           ▲                                       │
│           │ facts (JSON)                          │
│  ┌────────┴───────────────────────────────────┐  │
│  │  Eyes Module (deterministic parser)         │  │
│  │  18 base chars + 7 combining marks          │  │
│  │  Overlap resolver for adjacent entities     │  │
│  └────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────┘
```

## Design decisions

1. **YAML plan files** — the AI writes and edits its own plan
2. **No hard caps** — show iteration count, AI decides when to stop
3. **No nesting limit** — show depth, AI chooses
4. **Advisory judge** — AI can disagree, reasoning saved verbatim
5. **Fork strategy** — clean commit series on top of upstream Hermes
6. **Restart recovery** — AI reads own cycle records after restart
7. **No pagination cap** — `page_size` has no upper bound; caller decides

## Status

**Prototype complete.** 172 tests passing, all modules working independently
and together via integration tests. Next step: integrate into the actual
Hermes fork by extending GoalManager, adding tables to hermes_state_common.py,
and registering tools via the Hermes tool registry.

## Design documents

See `research/out/` in the repo root for the full design docs:
- `LOOP_ENGINE_DESIGN.md` — the deliberate execution cycle
- `A2A_PACING_DESIGN.md` — agent-to-agent quiet layer
- `EYES_LEGEND_DESIGN.md` — deterministic perception
- `OVORTEX_DECISION_LIST_NEEDS.md` — per-topic decision records
- `HERMES_FORK_MAP.md` — mapping to Hermes internals
- `HERMES_FORK_DECISIONS_20261026.md` — five resolved design decisions

## Hermes Fork Extensions (`hermes_ext/`)

The `hermes_ext/` directory contains production-grade extensions ready to merge
into a Hermes fork. These follow exact Hermes patterns (GoalState fields,
registry API, state_meta persistence, judge prompts):

| Module | Purpose | Tests |
|--------|---------|-------|
| `hermes_ext/schema.py` | `loop_phases` + `loop_cycles` + `loop_insights` sqlite tables | 2 |
| `hermes_ext/goal_phases.py` | PhaseManager, PhasedGoalState, CycleRecord, InsightRecord | 10 |
| `hermes_ext/tools.py` | 7 tools: loop_eval, loop_plan, loop_status, loop_pivot, loop_insight, loop_supersede, loop_load_plan | 12 |
| `hermes_ext/plan_loader.py` | Load YAML/JSON plan files into PhaseSpec objects with settings | 8 |
| `hermes_ext/judge_prompts.py` | Phase-aware judge + 5 continuation templates | 7 |
| `hermes_ext/skills/deliberate-loop/SKILL.md` | Skill document for the AI | — |

**Total tests: 172** (78 prototype + 94 hermes_ext).

### Fork integration path

To merge into a real Hermes fork:

1. Append `hermes_ext/schema.py` tables to `hermes_state_common.py` SCHEMA_SQL
2. Add PhasedGoalState fields to GoalState in `hermes_cli/goals.py`
3. Merge PhaseManager methods into GoalManager
4. Copy `hermes_ext/tools.py` to `tools/loop_engine.py`, register at import time
5. Add `TOOLSET_ENTRY` to `toolsets.py` TOOLSETS dict
6. Add judge prompt templates to `hermes_cli/goals.py`
7. Copy skill doc to `skills/deliberate-loop/SKILL.md`

All extensions are additive — no existing Hermes behavior changes.
