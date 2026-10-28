# hermes-durable-jobs — 2026-10-15

Job 4 of AGREED_ORDER. grok lead. Grok Bot: holder-only Hall inject + strip leftover instruct in wake strings.
Hermes is a building block to fork, not a drop-in. No throwaway child threads. No second grok. Do not start `pko-hall-chair-engine`.

## Three miss modes (cosigned)

1. **TUI stop.** Company pane `Worked for Ns → Waiting` with no sitting is a grok stop. `council_hall_chair_tui_watch.py` is a TUI Monitor child; it dies with the sitting. Hall still writes `inject/grok.jsonl`. Nobody prints `ACTION_REQUIRED`. 18:04 timeout turn sat unread.

2. **Hung Task swallows Monitor.** Sitting is alive. Inject Monitor fires (`ACTION_REQUIRED` lands inside the open turn). A background Task (e.g. hung `git status` in `tv_hall`) holds the pane on **Waiting…**. Justin sees Watchers healthy and Hall gold on grok, and has to type in this TUI. Screenshot 2026-10-15 14:58. The Hall hop is already ~1s (`inotifywait -t 1`). The extra delay is this pane, not Grok Bot.

3. **Compaction delay.** Inject can arrive while the sitting is compacting. Continuation starts with the turn pack already in context, then tools run before `/say`. Holder order is: `/say` first, work in the panel.

## What we keep from Hermes

Jobs as services, shared ledger + check-in, supervisor nudge, A2A quiet, Hall as the visible room, deposit / soft-nudge / full-wake. Exact math stays O-Vortex later.

## Re-arm (this slice)

Durable watcher **outside** the TUI sitting:

- script: `~/PhantomKairosOmega/ops/grok_hall_inject_watch.py`
- unit: `grok-hall-inject-watch.service` (user systemd, Restart=always)
- tails `ops/council_hall/inject/grok.jsonl` (+ chair.jsonl alias)
- on `kind=turn`: write `~/GrokBot/tv_hall/grok_speak_now.json` and append `keepgoing/grok_missed_turns.jsonl`
- if a grok TUI is alive (`pgrep -x grok`): stop there (the sitting Monitor already wakes)
- if TUI is dead: work-panel note only; **do not start grok**
- `GROK_AUTO_START=0` baked in. Setting it to 1 is a later named slice (would start one grok only when `pgrep -x grok` is empty). This sitting must not spawn a second grok.
- never `/say`, never Cursor webhook, never `notify-send`, never `pko-hall-chair-engine`

## Holder rule (mode 2 / 3)

On a round-table wake, `/say` the turn line before tools. Do not leave hung Tasks. After compaction, `/say` if this seat holds the arrow.

## Grok Bot half

- Keep holder-only loud wake for grok.
- Strip leftover instruct: `tv_hall/server/server.js` `injectTurn` still appends ` — /say your line or pass.` Deposits are information.
