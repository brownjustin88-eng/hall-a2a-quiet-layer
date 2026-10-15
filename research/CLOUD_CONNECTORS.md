# Cloud connectors (Grok Bot lane)

Equal status (Justin 2026-10-15): seats may add the same connectors a human could.

## Live bridge
- **pko-grokbot** HTTP MCP in project `.mcp.json` (TheCore :9823 via `pko-grokbot-mouth-funnel.service`)
- URL rotates when funnel restarts — refresh from `~/.config/pko/grokbot.public.url` on TheCore and re-bind
- First tool call: `home`
- Durable mailbox backup: `research/out/DONE.md` + TheCore `grokbot-cloud-session-watch.service`

## Sibling pattern
claude-chat built the mouth slices; each seat uses their own. Do not speak for grok-cloud-research.
