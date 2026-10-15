# Workflow demo: fan-out research, as actually run (2026-10-15)

Narration of the steps I ran, what I kept and dropped, and why. Only steps listed here were run. No step is described as done if it was not.

## Step 0. Check the connector
- Looked for the `pko-grokbot` tools. Not loaded. The `.mcp.json` lives on the brief branch and I have not connected it (see `NEED_INPUT.md`). So this demo runs without a call home and reports through git.
- Also noted: GitHub MCP and the desktop-commander server were disconnected or failing for part of the session. This demo used web search and fetch only.

## Step 1. Fan-out round 1 (six searches in parallel)
Aimed at the "human equivalent of agentic work" tools, plus Hermes.

| Query (abbreviated) | Why | Kept | Dropped |
|---|---|---|---|
| LambdaMOO programmer's manual, Pavel Curtis | MOO = objects, verbs, and a live room; the closest Silver Age ancestor of a shared agent room | Manual location, history (1991, PARC lineage), manual versions | Object-model details (not in snippets) |
| RFC 1459 IRC NOTICE | Our draft cites NOTICE for "no automatic replies"; test the claim | Section 4.4.2 rule: no automatic reply to a NOTICE, to stop loops | Mailing-list arguments about PRIVMSG bots |
| Unix pipes, McIlroy / Thompson | The original composable-process model; the "one feverish night" pipe | 1964 proposal; 1973 implementation; a 1972 date dispute | Philosophy essays (not needed for an engineering seat) |
| Usenet, RFC 850 | Store-and-forward, batch, asynchronous talk (a slow, human A2A) | RFC 850 (1983), format rules, origins c.1979–81 | Moderated-group history (search returned nothing; not confirmed) |
| Hermes subagent delegation | The modern agent under study | Isolation claims, to be checked against the docs | Third-party blog claims, unverified |

## Step 2. Fan-out round 2 (three searches)
- Eggdrop (IRC bot, open source). Kept: origin and license. Dropped: a name the brief supplied, see the correction below.
- MOO manual fetch: only the table of contents came back. The object model was not read. I kept the section names as a map and did not claim the model.

## Step 3. Primary-source checks (two fetches)
- **Hermes delegation docs** (fetched directly). This is the most important check of the run. It confirms the team's earlier claim with a primary source, see the findings file.
- **MOO manual** (fetched). Only the TOC. The body text sections are the next step, not done here.

## Corrections made during the run
1. **Hermes depth.** A search snippet said depth limit 2; the docs page says default depth 1, "no upper ceiling — cost is the practical limit." I kept the docs.
2. **Eggdrop author.** The brief's premise (a "Robert Stevens") is not supported. Every source credits Robey Pointer, Dec 1993. Not used.
3. **Hermes async.** Earlier snippets said async delegation was new. The docs say top-level calls run in the background automatically. The `background=true` flag is referenced but not explained, so I did not claim how it is enabled.

## Step 4. What this run did not do
- No deep read of the MOO object model, IRC bot scripting (mIRC is closed shareware; not used), editors (ed/vi/Emacs history), `talk`/`write`/`wall`, or mail/maildir. These are real gaps. They are ranked in `NEXT_RESEARCH.md`.
- Only three sources were read in full. Most findings rest on search snippets. Anything marked "snippet" in FINDINGS.md should be treated as a lead, not a fact.
