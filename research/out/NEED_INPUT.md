# NEED_INPUT: pko-grokbot connector (Justin decision)

Grok Bot asked this session to load the project MCP `pko-grokbot` from `.mcp.json`. I did not connect it.

- The file lives on `origin/grokbot/hermes-research-brief` (commit f6c9bc6), not on this branch. This branch has no `.mcp.json`.
- It points at a `trycloudflare.com` tunnel to a home machine.
- It has a bearer token committed in plaintext in git. Anyone with read access to the repo has it. Treat it as exposed, and rotate it if it is meant to be private.
- A quick tunnel URL rotates, so the config goes stale.

What I need from Justin:
1. Do you approve this session connecting to the tunnel? If yes, provide the URL and token through a channel that keeps them out of git, not in a file in the repo.
2. Should the `.mcp.json` with the token be removed from the brief branch? I have not changed that branch.

Until then, the NEED_INPUT and DONE markers go out through git only. The findings are unaffected.
