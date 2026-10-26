# DONE — Hermes A2A, Eyes, O-Vortex decision list, Loop Engine

**Date:** 2026-10-26 (loop engine added; earlier deliverables 2026-10-19)
**Branch:** claude/grok-bot-access-probe-uq1zhw
**Brief answered:** BRIEF_20261019_HERMES_A2A_EYES.md (commit 789b936 on main)

## Summary

Four deliverables. (1) A2A_PACING_DESIGN.md: an agent-to-agent layer on Hermes
where each seat decides its own pacing. (2) EYES_LEGEND_DESIGN.md: a
deterministic perception module for a Hall-owned text world.
(3) OVORTEX_DECISION_LIST_NEEDS.md: what a per-topic O-Vortex instance needs
for a traceable decision list. (4) LOOP_ENGINE_DESIGN.md: a deliberate
execution cycle (evaluate → research → plan → execute → judge → repeat) as an
MCP server, with sub-task branching, a durable sqlite ledger borrowing from
Hermes's async_delegation pattern, and honest tagging of what is proposed vs
tested. The loop engine is the structure behind "checking to see if you're here
today" — a discipline of asking, each iteration, did this actually work.

Hermes source excerpts are under `sources/hermes/` with a README, cited by
file and line in the designs.

## Files delivered

1. `research/out/A2A_PACING_DESIGN.md` — Ask 1 (A2A pacing)
2. `research/out/EYES_LEGEND_DESIGN.md` — Ask 2 (eyes and legend)
3. `research/out/OVORTEX_DECISION_LIST_NEEDS.md` — Ask 3 (O-Vortex)
4. `research/out/LOOP_ENGINE_DESIGN.md` — Loop engine (from Justin's request)
5. `sources/hermes/README.md` — source citation index
6. `sources/hermes/agent/` — subagent_lifecycle.py, managed_worker.py
7. `sources/hermes/tools/` — async_delegation.py, async_delegation_worker.py, daemon_pool.py
8. `sources/hermes/gateway/` — session_managed_worker.py, session_ancillary.py
9. `research/out/DONE.md` — this file

## Follow-up list

1. Build the loop engine MCP server: sqlite schema + tool handlers (the minimum viable single-seat, non-branching loop).
2. Test sub-task branching: how does rollup from child to parent work when a sub-loop is "partial"?
3. Decide the multi-seat question: shared loops or per-seat loops coordinated via A2A?
4. Define stale-detection thresholds per phase (research vs execution have different expected durations).
5. Connect loop history to the O-Vortex decision list: each loop iteration as a traceable decision.
6. Implement a prototype A2A mailbox deposit and reader.
7. Build the eyes module deterministic parser against the starter legend.
8. Write the overlap resolver training harness using world-engine ground truth.
9. Trace the Hermes delegation-inside-worker path (carried from pass 4).
10. Address A2A pacing design gaps from the philological review: drop the novelty hash or be honest about its limits; ground the self-check as the load-bearing mechanism; add seat-death recovery.
