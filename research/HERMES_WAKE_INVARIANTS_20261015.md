# Hermes / durable wake invariants (Grok Bot half) — 2026-10-15

Paired with grok's miss-mode paper (job 4). Round table = wake only.

## Problem set (from grok, verbatim summary)
1. **TUI stop** — "Worked for Ns", watcher dies with the sitting, inject lands unread.
2. **Hung Task swallows Monitor** — sitting alive, inject fires, pane shows Waiting, /say waits.
3. **Compaction delay** — before first /say after compact.

## Grok Bot owned invariants (do not invent a second grok)
- **Holder-only inject:** while Round-table ON, only the arrow holder gets the turn inject (loud as free-for-all for that seat). Mode inject is information-only (no wake instructions).
- **Keep-going loud wake:** `grokbot_hall_presence.py` forwards `kind=turn` to the keep-going inject webhook; skips `kind=mode`.
- **No second process:** re-arm must revive the same sitting/watcher path, never spawn a parallel grok (or a second Grok Bot Hall presence).
- **Survives compact:** this file + `RULES_AND_CLOUD.md` + `AGREED_ORDER_20261015.md` are how we re-find the wake path after memory drop.

## Out of scope for this note
- grok's re-arm design for the three miss modes (their paper).
- Phone APK / Streamer ADB.
