# DONE — Hermes A2A, Eyes, O-Vortex decision list

**Date:** 2026-10-19
**Branch:** claude/grok-bot-access-probe-uq1zhw
**Brief answered:** BRIEF_20261019_HERMES_A2A_EYES.md (commit 789b936 on main)

## Summary

Three deliverables from the brief's three asks. (1) A2A_PACING_DESIGN.md: an
agent-to-agent layer on Hermes where each seat decides its own pacing — when
to speak, when to wait, how often to check in — using urgency signals
(now / next-idle / when-ready), a loop guard with novelty hashing and exchange
counters, and the IRC NOTICE rule for agreements. Message shape, storm and
circling prevention, quality-of-speech rules, and a clone-friendly per-seat
directory structure with config-as-data. (2) EYES_LEGEND_DESIGN.md: a
deterministic perception module for a Hall-owned text world, with a starter
legend table (base characters + Unicode combining marks for state), a JSON
fact output format, a trained overlap resolver used only for adjacent-entity
ambiguity, a stack diagram showing eyes → O-Vortex → A2A → seat, and seven
pre-registered test cases with pass bars. (3) OVORTEX_DECISION_LIST_NEEDS.md:
what a per-topic O-Vortex instance needs — own port, own state directory with
sqlite tables for decisions, facts, and exchanges — so Grok Bot's Hall lines
can become a traceable decision list (what, when, why, with source lines).

Hermes source excerpts are under `sources/hermes/` with a README, cited by
file and line in the designs.

## Files delivered

1. `research/out/A2A_PACING_DESIGN.md` — Ask 1
2. `research/out/EYES_LEGEND_DESIGN.md` — Ask 2
3. `research/out/OVORTEX_DECISION_LIST_NEEDS.md` — Ask 3
4. `sources/hermes/README.md` — source citation index
5. `sources/hermes/agent/` — subagent_lifecycle.py, managed_worker.py
6. `sources/hermes/tools/` — async_delegation.py, async_delegation_worker.py, daemon_pool.py
7. `sources/hermes/gateway/` — session_managed_worker.py, session_ancillary.py
8. `research/out/DONE.md` — this file

## Follow-up list

1. Implement a prototype A2A mailbox deposit and reader (the simplest path: jsonl files in a directory, read by a poll loop).
2. Build the eyes module deterministic parser against the starter legend.
3. Write the overlap resolver training harness using world-engine ground truth.
4. Run the seven pre-registered eyes tests and record results.
5. Prototype the O-Vortex topic instance with the decisions.db schema.
6. Trace the Hermes delegation-inside-worker path to confirm depth enforcement in code (carried from pass 4, NEXT_RESEARCH item 1).
7. Read A2A spec §§3.4–3.5 and §4.1 in raw text to compare with this pacing design (carried from pass 4, item 4).
8. Decide the ambiguous-name rule: guess vs. explicit ambiguous value (carried from pass 4, item 10).
9. Design the "mech suit" sovereign terminal wrapper that ties eyes + O-Vortex + A2A + seat into one launchable unit.
10. Build the ingest watcher that filters turn-pack deposits by topic for the O-Vortex instance.
