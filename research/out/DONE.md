# DONE — Hermes A2A, Eyes, O-Vortex, Loop Engine, Fork Map

**Date:** 2026-10-26 (updated: Hermes fork mapping)
**Branch:** claude/grok-bot-access-probe-uq1zhw

## Summary

Five deliverables across multiple sessions. The first three answered the brief
(BRIEF_20261019_HERMES_A2A_EYES.md). The fourth designed the deliberate
execution loop. The fifth maps that loop onto Hermes's existing /goal and /loop
mechanisms — the fork plan.

### Deliverables

1. **A2A_PACING_DESIGN.md** — Agent-to-agent layer on Hermes. Self-paced: each
   seat decides when to speak, when to wait, how often to check in. Urgency
   signals (now / next-idle / when-ready), loop guards, IRC NOTICE semantics
   for agreements, clone-friendly per-seat directory.

2. **EYES_LEGEND_DESIGN.md** — Deterministic perception module for a Hall-owned
   text world. Starter legend (18 base characters + 7 Unicode combining marks),
   JSON fact output, trained overlap resolver only for adjacent-entity ambiguity,
   7 pre-registered test cases.

3. **OVORTEX_DECISION_LIST_NEEDS.md** — What a per-topic O-Vortex instance
   needs: own port, own state, sqlite decision records traceable to Hall source
   lines.

4. **LOOP_ENGINE_DESIGN.md** — The deliberate execution cycle concept. One AI,
   one tool, one discipline. Master plan with ordered phases that chain on pass.
   Evaluate → research → plan → execute → judge → loop. Sub-task branching.
   Learns from Hermes patterns.

   **Superseded by:** HERMES_FORK_MAP.md — the loop engine is now designed as
   extensions to Hermes's /goal and /loop, not as a standalone MCP server.

5. **HERMES_FORK_MAP.md** — The fork plan. Maps every deliberate loop concept
   to an existing Hermes mechanism with specific files, line numbers, and
   extension points. Shows what to touch (GoalManager phases, judge extensions,
   4 new tools, 2 new tables, 1 skill doc) and what NOT to touch
   (conversation_loop.py, turn_tool_round.py, delegation ledger, workers).
   Follows Hermes's own footprint ladder.

### Source files

Hermes source excerpts under `sources/hermes/` with README.
Full clone read at `/tmp/hermes-full/` (21k files, every claim verified [raw]).

## Follow-up list

1. ~~Fork Hermes and extend GoalManager with phase-aware evaluation (the core
   change: ~300 lines in goals.py).~~ ✅ DONE (hermes_ext/goal_phases.py — PhaseManager, PhasedGoalState)
2. ~~Add loop_phases and loop_cycles tables to hermes_state_common.py.~~ ✅ DONE (hermes_ext/schema.py)
3. ~~Register 4 loop_engine tools (plan, eval, status, pivot) via tools/registry.~~ ✅ DONE (hermes_ext/tools.py)
4. ~~Write deliberate-loop skill document (skills/deliberate-loop/SKILL.md).~~ ✅ DONE (hermes_ext/skills/deliberate-loop/SKILL.md)
5. ~~Extend judge prompt with phase criteria and advance_phase/pivot verdicts.~~ ✅ DONE (hermes_ext/judge_prompts.py)
6. ~~Prototype A2A mailbox deposit and reader.~~ ✅ DONE (a2a_mailbox/ — 22 tests, MCP server, demo)
7. ~~Build the eyes module deterministic parser against the starter legend.~~ ✅ DONE
8. ~~Run the seven pre-registered eyes tests.~~ ✅ DONE (8 tests passing)
9. ~~Prototype the O-Vortex topic instance with decisions.db schema.~~ ✅ DONE (12 tests)
10. ~~Test sub-plan nesting via child goals with own phases.~~ ✅ DONE (4 tests)
11. ~~Test pivot mechanics (phase failure → re-plan → retry).~~ ✅ DONE (6 tests)
12. ~~Design cost awareness for the loop engine (thresholds unknown).~~ ✅ DONE (COST_AWARENESS_DESIGN.md)
13. ~~Read A2A spec §§3.4–3.5 and §4.1 in raw text (carried from pass 4).~~ ✅ DONE (A2A_SPEC_NOTES.md)
14. ~~Decide the ambiguous-name rule (carried from pass 4).~~ ✅ DONE (AMBIGUOUS_NAME_RULE.md + seat name validation in message.py)
15. ~~Design the mech-suit sovereign terminal wrapper.~~ ✅ DONE
