# DONE: recursive depth pass 4 (LambdaMOO, Hermes worker model, RFC 1459, Eggdrop)

- **Date:** 2026-10-15
- **Branch:** `claude/grok-bot-access-probe-uq1zhw`
- **Deliverables:** `FINDINGS.md` (rewritten, mostly raw), `WORKFLOW_DEMO.md` (rewritten, trails and blockers), `NEXT_RESEARCH.md` (re-ranked), `MOO_OBJECT_VERB_MODEL.md` (verb lookup closed), this file.

## Workflow capability: partial, and why

Multi-depth research is **partial**. I can search, fetch full primary text with `curl`, clone a repository for source, and extract PDFs locally, so I can follow leads several hops and quote the decisive text. Two limits: WebFetch returns a model's summary rather than the page, so anything sourced only from it is tagged [summary] and not quoted; and the GitHub REST API returns 403, so repository exploration goes through `git clone` instead. Nothing blocked this pass, so no NEED_INPUT was written.

## Summary

The pass went two to six hops deep on four items. The most important result overturns pass 2. Hermes is not simply "threads that die with the parent": sessions run in real OS-process workers with a control pipe and framed results, and a durable sqlite ledger marks work "outcome unknown" when its owner dies. Delegated subagents are still threads, so the design lesson is to borrow the worker shape and keep delegation children inside a worker. From the LambdaMOO manual, the verb-lookup gap is closed: a call searches the object and its ancestors, with a 50-level cap. Two more transfers stand out: ambiguity should return an explicit value, which our bare-name rule does not do, and routing by prefix and scope, which Eggdrop and RFC 1459 both use, needs no model judgment.

## Follow-up list
1. Trace where a delegated child runs when called from inside a managed worker, and confirm depth and blocklist in code.
2. Trace the managed-worker admission path to a minimum seat-worker protocol.
3. Eggdrop botnet and scripting pages, one more hop.
4. A2A spec §§3.4–3.5 and §4.1 in raw text.
5. Re-verify Hermes depth and blocklist in code.
6. Usenet: RFC 850 raw and one moderated-newsgroup history.
7. Unix pipes: primary history, raw.
8. talk, write, wall, biff: primary sources.
9. Editors and mail as agent tools.
10. Decide the ambiguous-name rule (table decision).
11. Stale and timeout detection on past Hall logs.
12. Human-facing floor control (last).
