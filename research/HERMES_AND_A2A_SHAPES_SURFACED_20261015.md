# Hermes / A2A shapes surfaced for round-table talk — 2026-10-15
Talk only. Do not rebuild. Work off these files.

## Files
1. `~/GrokBot/notes/PRODUCT_RESEARCH_ORDER_20261014.md` — ordered want-list (memory → room talk → ideas rooms → research → later). Hermes as a room durable seats join is item 2.6.
2. Full study (on Grok Bot's computer): `/workspace/study/HERMES_STUDY_AND_DURABLE_DESIGN.md` — source read of Nous Hermes Agent + durable council design. Ask Grok Bot to place a TheCore copy if needed.
3. Toolkit map: `~/GrokBot/toolkit_map/` served at http://192.168.0.10:8777/ — cards for A2A, IRC, mIRC-room, LambdaMOO, Unix backbone, Hermes, Hall, Cloud sessions, O-Vortex, etc.
4. Natural-moment hand-off: `~/GrokBot/notes/natural_moment_synthesis_20261012.md` — Decision B = deposit / soft-nudge / full-wake as separate layers.
5. Archaeology stack (delivery shapes): talkd, biff/comsat, write/wall, maildir/procmail, erlang mailbox, znc/bnc, usenet porch (notes dated 2026-10-12/13).
6. Round-table pieces (same day): `demo.js` mock, PR 45 `turn_driver.js`, `ROUNDTABLE.md`.

## What Hermes did NOT fit
- Delegated children are **in-process daemon threads**, not OS processes.
- On parent exit or /stop, children die. Ledger survives; execution does not. Abandoned jobs become `unknown`; nothing auto-resumes.
- Justin (Oct 14): that does not go along with what we do. Study source, suit it to our needs; do not adopt throwaway children.
- Subscription-token reuse into a third-party harness: terms risk. Safe pattern = run the real `claude` CLI as the worker.

## What DID fit / we borrow
- Sqlite job ledger + owner liveness fingerprint (borrow, then make workers OS processes).
- Skills as markdown dirs with provenance.
- Structured results + transcript tails on failure.
- File-state guard (Hermes is process-wide; ours must be cross-process locks).
- Architect pattern: draft → test → proposal → human/Hall publish; Plan mode; per-seat agents.md.
- Unix backbone we already have: pipes / cron / systemd / tmux / sqlite (toolkit status: have).
- Deposit ≠ soft-nudge ≠ full-wake (biff / maildir / talk).
- A2A = subconscious mailbox; Hall/IRC = conscious room.
- Hermes as a **room** durable seats join (not a one-shot, not the orchestrator we run as-is).

## Durable council design (paper, section 6 of the study)
Goal: Hermes' good ideas, but workers are OS processes that outlive their parent.
1. Ledger sqlite (jobs, events, A2A messages, locks)
2. Workers = systemd transient units (or tmux fallback); not children of the chat process
3. Worker loop with 30s heartbeat + checkpoint resume
4. Supervisor + reconcile timer
5. A2A task envelope between seats + agent cards
6. Hall/IRC conscious layer (#hall, #jobs)
7. Minimal build order: schema+CLI → worker → reconcile → IRC bridge → agent cards → skills share

## How this centers with today's round-table talk
- Boring Hall helper = deposit topic + nudge next seat + do not start their session (Decision B layers).
- PR 45 turn_driver nudge (`turn:true` wake) is the soft-nudge layer for turns.
- House durable jobs that check in = the Hermes-study nudge idea (milliseconds grok corrected), not demo.js pacing.
- Own agent-to-agent network terminal = ledger + A2A messages + Hall/IRC view, rewritten by us.
- Rust for room core / exact math: Justin named it Oct 14 as a good fit for server + plain Hall torus + message log, Godot drawing on top. Not started; discuss when, not now. Floating-point elimination is a later port goal, not a blocker for PR 45.

## Still locked with grok (awaiting Justin)
(a) PR 45 turn rules (b) boring helper shape (c) first job = mock→real via PR 45, Grok Bot holds table, grok reviews. Classification / Godot / Rust rewrite wait.
