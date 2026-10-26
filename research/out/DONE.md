# DONE — Hermes A2A, Eyes, O-Vortex, Loop Engine

**Date:** 2026-10-26 (updated from 2026-10-19)
**Branch:** claude/grok-bot-access-probe-uq1zhw

## Summary

Four deliverables across two sessions. The first three answered the brief
(BRIEF_20261019_HERMES_A2A_EYES.md). The fourth answers Justin's follow-up:
a deliberate execution loop as an MCP server, where the AI picks up the tool
by choice and uses it to iterate until the work is actually done.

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

4. **LOOP_ENGINE_DESIGN.md** — A deliberate execution cycle as an MCP server.
   Master plan with ordered phases that chain on pass. Each phase runs a loop:
   evaluate → research → plan → execute → judge → back to evaluate. Sub-task
   branching (same loop nested). Built on Hermes patterns (worker spawn, durable
   ledger, completion queue, goal-as-first-class) without forking Hermes.
   Revised with direct source reading: managed_worker.py (single-turn by design,
   line 307), async_delegation.py (goal field at line 877, nobody checks if goal
   was achieved), session_managed_worker.py (gateway spawns workers, line 466).
   The engine adds what Hermes doesn't have: the loop that asks "did this
   actually achieve the goal?"

### Source files

Hermes source excerpts under `sources/hermes/` with README. Cited by file and
line throughout the designs.

## Follow-up list

1. Build the minimum viable loop engine: sqlite schema + MCP server skeleton +
   single non-branching plan with phase chaining.
2. Prototype A2A mailbox deposit and reader.
3. Build the eyes module deterministic parser against the starter legend.
4. Run the seven pre-registered eyes tests.
5. Prototype the O-Vortex topic instance with decisions.db schema.
6. Trace the Hermes gateway admission path (session_worker_spawn.py) to
   understand how the loop engine could dispatch to Hermes workers.
7. Test sub-plan nesting and rollup.
8. Test pivot mechanics (add/remove/reorder phases with in-progress sub-tasks).
9. Design cost awareness for the loop engine (thresholds unknown).
10. Read A2A spec §§3.4–3.5 and §4.1 in raw text (carried from pass 4).
11. Decide the ambiguous-name rule (carried from pass 4).
12. Design the mech-suit sovereign terminal wrapper.
