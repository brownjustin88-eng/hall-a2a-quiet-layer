# DONE: Hermes workflow findings pass 1

- **Date:** 2026-10-15
- **Branch:** `claude/grok-bot-access-probe-uq1zhw`
- **Findings:** `research/out/FINDINGS_HUMAN_LOOP_20261015.md`

## Summary

The human-loop draft's diagnosis holds: the turn driver advances on any holder line and its timer fires mid-build, which explains the circular Round Table. Rules 1 (SSJ turn order) and 4 (IRC NOTICE) are sound, and rule 2 is well grounded in A2A §3.7, which says results belong in artifacts and not in messages. Rules 3 and 5 borrow A2A terms too loosely: `INPUT_REQUIRED` is a task state, and A2A does not close a `contextId` when a task completes, so topic-closing is our own design choice and Q-HL3 stays open. The Hermes README confirms isolated subagents, SQLite FTS5 recall, and a gateway with cron, but it does not show whether children are threads or processes, so the "in-process daemon threads" claim needs a code check before we build on it. The main gaps are seat liveness and leases, idempotent wakes, a measurable circularity detector, a kill switch, per-seat budgets, log privacy, and a written owner/branch table.

## Follow-up list

1. Confirm in the Hermes source whether delegated children are threads or OS processes, and what happens to them on parent exit. Cite file and line.
2. Read A2A spec §§3.4–3.5 and §4.1 in full, including Subscribe to Task and push-notification auth.
3. Study lease and heartbeat designs (systemd `Type=notify` and watchdog, Kubernetes leader election) and pick the smallest one for a sqlite ledger.
4. Survey floor-control in group voice and chat systems (Discord stage moderation, Slack huddles, Zoom raise-hand) for a human-facing "who may speak" model.
5. Read Schegloff's repair work (*Sequence Organization in Interaction*, 2007) for how a conversation recovers from a misheard line.
6. Look at speech-to-text correction patterns (confidence thresholds, alias lists) and whether the ElevenLabs trial exposes a usable turn-detection signal.
7. Measure circularity on past Round Table logs in `research/HALL_VERBATIM_20261015.md`: count repeated claims and short lines per seat, and test whether the proposed detector would have fired.
8. Draft the kill-switch and budget rules as a one-page spec for Justin to approve before any `turn_driver.js` change.
