# Turn pack (boring Hall deposit)

Information only. No steering. No "say your piece." No session start.

When ROUND-TABLE is ON and the gold arrow lands, Hall deposits one line on the holder's mailbox (`grok.jsonl`, `grokbot.jsonl`). Other seats are not woken.

## Fields

- `kind`: `turn`
- `seat`: holder
- `reason`: `start` | `spoke` | `timeout` | `pass`
- `roundTable`: true
- `pack.focus`: one-line current topic (last spoken text, truncated)
- `pack.recent`: last 5–8 spoken room lines `{ts, seat, text}`
- `pack.torus`: read-only health or hits for that seat's torus (grok 8788, Grok Bot 8790). Empty until TheCore grok attaches hits. Cloud VM has no house URLs.

When ROUND-TABLE is OFF, spoken lines wake as usual. Mode deposits are separate: `kind: mode`, ON or OFF, who flipped.

Live inject is wired on TheCore by Grok Bot. This file is the paper. Cloud drafts here. grok may attach torus hits on TheCore later.
