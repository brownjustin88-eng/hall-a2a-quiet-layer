# Workflow demo, pass 4: recursive depth (2026-10-15)

## Can this session run multi-depth web research?
**Yes, partially, with two tools that behave differently.**

- **Search** (WebSearch): returns ranked links and snippets only. Good for finding leads. Not a read of any page.
- **Fetch, WebFetch**: opens a page and returns a small model's answer to a prompt. It follows links only if I ask it to. It is useful for orientation, but it is not the page text, so I cannot quote from it reliably. Tagged [summary].
- **Fetch, Bash `curl`**: returns the raw bytes of a primary URL. This is what gave full text here: the RFC (138 KB), the Eggdrop docs pages, and the MOO manual PDF, which I extracted locally with `pdftotext`. Tagged [raw].
- **Source**: `git clone --depth 1` of the Hermes repo worked. The GitHub REST API returned 403, so tree listings had to come from the clone rather than the API. The clone was kept in the session scratchpad, not in this repo.

**What blocked or limited the pass:**
1. The GitHub API returns 403 from this session, so no repository tree listing. Workaround: clone. Works.
2. WebFetch output is model-generated. Any claim sourced only from WebFetch is tagged [summary], not [raw].
3. Search results are capped by the search tool, so deep leads need to be followed by hand. That is a limit of the approach, not a blocker.
4. The `pdftotext` step used the local shell. It worked here. It is not a general tool for every PDF.

Nothing blocks a deeper pass. I did not write NEED_INPUT.md, because no decision from Justin is needed.

## Recursion trails actually run

**Trail A: LambdaMOO object and verb model (rank 1)**
1. Search → MOO manual and history (snippet).
2. WebFetch on the chapter TOC (summary): sections named, bodies not read.
3. WebFetch on objects, properties, verbs, parser pages (summary): body missing for objects and verbs; properties body partial.
4. WebFetch on the single-page manual: 404.
5. WebFetch on the PDF: returned binary. Saved locally by the tool.
6. `pdftotext` on the saved PDF → full text (raw, 5,420 lines).
7. Grep and sed on the raw text: fixed attributes (§2.2.1), property inheritance and `c` bit, verb owner and bits (§2.2.3), parser (§4.x), verb-call lookup via ancestors (expression section), `pass()`.
8. Closed the pass-3 gap (verb lookup through parents) from the raw text.
Depth reached: 4 hops from the search lead, with the decisive text at hop 7.

**Trail B: Hermes worker model (rank 3)**
1. Search → Hermes subagent delegation (snippet).
2. WebFetch on the delegation docs (summary): threads, `/stop`, restart → unknown, depth 1.
3. `git clone --depth 1` of the repo (raw tree).
4. Grep for executor types → `agent/subagent_lifecycle.py` (docstring: "Children run in-process only"), `tools/daemon_pool.py`.
5. Read `tools/async_delegation.py`: durable sqlite ledger, owner pid and start time, `recover_abandoned_delegations()`.
6. Grep for process spawning → `gateway/session_managed_worker.py` spawns `agent.managed_worker` via Popen.
7. Read `agent/managed_worker.py` header and `tools/async_delegation_worker.py`: control pipe, framed events, worker-only ledger binding.
Depth reached: 6 hops, decisive finding at hop 6. This overturned pass 2's flattened claim.

**Trail C: IRC NOTICE (rank 4)**
1. Search → RFC 1459 NOTICE discussion (snippet).
2. `curl` on the rfc-editor text (raw). Found §4.4.2 and read the full paragraph, including the sentence naming AI-controlled clients.
Depth reached: 2 hops.

**Trail D: Eggdrop partyline and autoscripts (rank 2)**
1. Search → Eggdrop (snippet).
2. `curl` on the docs "about" page (raw). Found links to the partyline and autoscripts pages.
3. `curl` on `using/partyline.html` and `using/autoscripts.html` (both raw). Read the routing rules and the manifest model.
Depth reached: 3 hops.

## What was not touched this pass
Usenet, Unix pipes, talk/write/wall/biff, editors and mail, A2A spec §§3.4–3.5, and the Hermes depth and blocklist code. These stay snippet-level or unverified. They are ranked in NEXT_RESEARCH.md.
