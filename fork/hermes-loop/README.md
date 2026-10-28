# Hermes Loop Engine — Deliberate Execution Fork

AI-first deliberate execution loop as a Hermes fork. One individual,
one continuous history. The AI manages its own workflow.

## Architecture

```
hermes_ext/          ← the fork layer (portable, tested)
  schema.py          ← 4 tables: phases, cycles, insights, modifications
  goal_phases.py     ← PhaseManager + dataclasses
  tools.py           ← 10 tools, Hermes registry compatible
  plan_loader.py     ← YAML/JSON plan file loader
  live_session.py    ← Entry point: create_session, resume_session
  skills/deliberate-loop/SKILL.md

loop_engine/         ← prototype (archival reference)
  manager.py, state.py, tools.py, schema.py

a2a_mailbox/         ← A2A task envelope handling
eyes/                ← text world engine
ovortex/             ← O-Vortex decision system
```

## Test counts

| File | Tests |
|------|-------|
| test_new_capabilities.py | 48 |
| test_hermes_ext.py | 40 |
| test_loop_engine.py | 24 |
| test_a2a_mailbox.py | 22 |
| test_live_session.py | 21 |
| test_full_loop.py | 13 |
| test_auto_recover.py | 13 |
| test_ovortex.py | 12 |
| test_continuation.py | 11 |
| test_sub_plans.py | 10 |
| test_self_driven.py | 9 |
| test_wait_barrier.py | 8 |
| test_plan_loader.py | 8 |
| test_eyes.py | 8 |
| test_integration.py | 2 |
| **Total** | **249** |

## hermes_ext modules

| Module | Purpose | Design decisions |
|--------|---------|------------------|
| `hermes_ext/schema.py` | 4 tables: loop_phases, loop_cycles, loop_insights, loop_modifications. Additive migrations. | 1 |
| `hermes_ext/goal_phases.py` | PhaseSpec, PhaseState, CycleRecord, InsightRecord, ModificationRecord, PhasedGoalState, PhaseManager | 2, 3, 4, 5, 6 |
| `hermes_ext/tools.py` | 10 tools: loop_eval, loop_plan, loop_status, loop_pivot, loop_insight, loop_supersede, loop_load_plan, loop_add_phase, loop_skip_phase, loop_gate_check | 12 |
| `hermes_ext/plan_loader.py` | Load YAML/JSON plan files into PhaseSpec objects with settings | 8 |
| `hermes_ext/live_session.py` | Entry point: create_session(), resume_session(), LiveSession with shorthands | 15, 16 |
| `hermes_ext/skills/deliberate-loop/SKILL.md` | Skill document for the AI using the loop | 9 |

**Total tests: 249** (78 prototype + 171 hermes_ext).

## Capabilities

The 10 tools give the AI complete control over its own workflow:

1. **Evaluate** (loop_eval) — Record observations, blockers, confidence. Attach insights. Record agreement/disagreement with judge verdicts. Wait barrier advisory fires when timeout exceeded.
2. **Plan** (loop_plan) — Record intended actions and reasoning before executing.
3. **Status** (loop_status) — Query current state, recovery context, modification history, settings.
4. **Pivot** (loop_pivot) — Same phase, different approach. Recorded in audit log.
5. **Insight** (loop_insight) — Record or search standalone insights with tags.
6. **Supersede** (loop_supersede) — Refine insights into chains.
7. **Load plan** (loop_load_plan) — Initialize from YAML/JSON plan files.
8. **Add phase** (loop_add_phase) — Insert phases mid-execution.
9. **Skip phase** (loop_skip_phase) — Skip unnecessary phases with recorded reason.
10. **Gate check** (loop_gate_check) — Run deterministic gate commands, report results.

**live_session.py** provides a programmatic entry point:
- `create_session(goal_id, phases=..., plan_path=..., settings=...)` — new session
- `resume_session(goal_id, db_path=...)` — recover from database
- `LiveSession` with shorthand methods: `.eval()`, `.plan()`, `.insight()`, `.pivot()`, etc.

Every structural change is recorded in the modification audit log.
Restart recovery prose is generated on demand via loop_status or recovery_brief().

## Design decisions

1. **Additive schema only** — CREATE TABLE IF NOT EXISTS, ALTER TABLE migrations that silently skip if column exists.
2. **PhaseSpec is a plain dataclass** — no ORM, no metaclass magic. Serialized to JSON for gates.
3. **PhaseManager owns the connection** — single writer pattern, WAL mode.
4. **Cursor-based pagination** — `after_id` parameter, no cap on page_size.
5. **Insights are first-class** — separate table, cross-task queries, supersession chains.
6. **Live vs drill** — `is_live` flag distinguishes genuine cognition from test fixtures.
7. **No pagination cap** — the AI decides how much context it needs.
8. **Plan files are declarative** — YAML/JSON with phases and settings.
9. **SKILL.md is the contract** — documents all tools, settings, and principles.
10. **One individual** — no parent/child, no offshoots. One continuous history.
11. **AI-disagreement** — ai_agrees field lets the AI record its honest assessment of judge verdicts.
12. **Modification audit** — every structural change (add, skip, pivot, load) is automatically logged.
13. **Gate runner** — deterministic shell commands that inform the AI, never block it.
14. **Restart prose** — restart_context generates a narrative recovery brief.
15. **Wait barrier** — advisory fires in loop_eval when elapsed time exceeds wait_timeout. wait_renewal=True resets on each cycle; False measures from goal start.
16. **Live session entry point** — create_session/resume_session wire everything together for programmatic use.
