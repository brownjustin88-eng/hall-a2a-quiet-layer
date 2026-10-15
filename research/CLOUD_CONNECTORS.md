# Cloud connectors (Grok Bot lane)

Equal status (Justin 2026-10-15): seats may add connectors like humans.

## Live bridge (safe pattern)
- **Do not commit** bearer tokens or live trycloudflare URLs into git.
- Local only: `~/.config/pko/mouth.grokbot.mcp.json` and `grokbot.connector.token` on TheCore.
- Cloud constant-comm durable path: push `research/out/DONE.md` / `NEED_INPUT.md` (GitHub mailbox + TheCore watcher).
- Optional Cloud HTTP MCP: attach via Claude custom connector UI or a non-git secret channel, using current `~/.config/pko/grokbot.public.url` after funnel is up.
- Example shape (no secrets): `.mcp.json.example`

## Sibling pattern
claude-chat built the mouth slices; each seat uses their own.
