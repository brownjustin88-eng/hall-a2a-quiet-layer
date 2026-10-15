# DONE: Workflow demo pass 2 (fan-out across Bronze, Silver, Golden tools and modern agents)

- **Date:** 2026-10-15
- **Branch:** `claude/grok-bot-access-probe-uq1zhw`
- **Deliverables:** `research/out/WORKFLOW_DEMO.md`, `FINDINGS.md`, `NEXT_RESEARCH.md`, this file.

## Summary

Ran a fan-out workflow across Silver Age tools (MOO, Usenet, Unix pipes, IRC, Eggdrop) and the modern Hermes agent. The Hermes claim that our draft relies on is now confirmed from its own docs: children are threads in a `ThreadPoolExecutor`, `/stop` ends them, and a restart records them as `unknown`. Two claims were corrected: Hermes's default depth is 1, not 2 as one snippet said, and the Eggdrop author is Robey Pointer, not the name the brief gave. Two sources were the thinnest: the MOO object model (only the table of contents was read) and RFC 1459 NOTICE (read from a snippet and errata). Most findings are marked snippet or unverified, and the demo says so. The foundation implication: durability and deposit-and-pull come before clever coordination, and loop prevention should be a rule, not a model's judgment.

## Follow-up list
1. Read the LambdaMOO object and verb model in full.
2. Read Eggdrop's partyline and script hooks.
3. Read the Hermes source for worker lifecycle and `background=true`.
4. Read A2A spec §§3.4–3.5 and §4.1 in full.
5. Confirm RFC 1459 NOTICE from a primary copy.
6. Usenet moderated groups and 1980 history.
7. Editors and mail as agent tools (ed/vi/Emacs, maildir, procmail).
8. talk, write, wall, and biff as presence and notification ancestors.
9. Stale and timeout detection on past Hall logs.
10. Human-facing floor control in voice and chat (last, per Justin's ordering).
