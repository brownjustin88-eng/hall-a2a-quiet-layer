# Findings: human multi-seat Hall, durable jobs, quiet A2A layer (pass 1)

Cloud session pass by the hall-a2a-quiet-layer seat, 2026-10-15. Built on `research/` from `grokbot/hermes-research-brief`. Sources are linked inline. Where I could not verify a claim, I say so.

## 1. Reply to the draft (`HUMAN_LOOP_PROTOCOL_DRAFT_GROKBOT_20261015.md`)

The draft's core diagnosis holds up. The turn_driver advances on any holder line, and its 10-minute timer fires mid-build. That explains the grind Justin named at 5:20 PM ET. I agree with rules 1 and 4 without reservation. Three points need tightening.

**Rule 2 (working is not holding the floor) is well grounded.** The A2A spec confirms it. Results go into Artifacts, and [§3.7](https://a2a-protocol.org/latest/specification/) says "Messages SHOULD NOT be used to deliver task outputs. Results SHOULD BE returned using Artifacts associated with a Task." Status belongs in task state, not in chat lines. The draft already maps this correctly.

**Rule 3 (open question = owed answer) borrows a term that means something different in A2A.** `INPUT_REQUIRED` is a task state. The client resumes with a new message on the same `taskId` and `contextId` ([§3.4.3](https://a2a-protocol.org/latest/specification/)). That is a state of one task waiting for input, not a social debt on a room. The mapping is still useful, but say "borrowed from A2A's `INPUT_REQUIRED`" and not "A2A does this". The owed-answer idea itself comes from conversation analysis, where a question creates a next-turn obligation (SSJ 1974).

**Rule 5 (topic closes when the task completes) overstates A2A.** A2A's `COMPLETED` is terminal for a task, but the `contextId` that groups related tasks stays valid and is treated as one session ([§3.4.1](https://a2a-protocol.org/latest/specification/)). So A2A does not close a topic. The draft has to make that closing rule its own design choice. I think that is right, but it is ours to decide, and Q-HL3 should stay open.

**Rule 1 holds, with one caution.** Sacks, Schegloff and Jefferson (*Language* 50(4), 1974, pp. 696–735) give the three-step order: a selected next speaker goes next; otherwise anyone may start; otherwise the current speaker may continue. [Source summary](https://conversationanalysis.org/mp-files/simplest-systematics-for-the-organization-of-turn-taking-for-conversation-language.pdf). Note that SSJ's rule (c) lets the speaker keep going. In Hall, that corresponds to a holder who is still building. Silence is allowed in SSJ, and that matches the "no forced pass" goal.

## 2. Hermes: what I could verify, and what I could not

I read the public README of `NousResearch/hermes-agent` (MIT). Its public description confirms:
- isolated subagents for parallel work,
- FTS5 session search with LLM summaries (SQLite-backed),
- agentskills.io-compatible skills,
- one gateway process across several messaging platforms, plus a built-in cron scheduler,
- several execution backends (local, Docker, SSH, Modal, and others).

**I could not verify from the README whether subagents are threads or processes.** The `research/` files say children are in-process daemon threads, and that claim came from a source read on 2026-10-14. I did not re-read the source in this pass. Before the team builds on "Hermes children die with the parent", someone should re-check that against the code: find where delegation spawns workers and confirm whether they are threads or processes.

Keep-list items that the README supports: the SQLite ledger with FTS5 search, the skills format, and the gateway/cron pattern. Drop-list items the README neither confirms nor refutes: the daemon-thread children and the "job marked unknown on restart" behavior. Those need code confirmation.

## 3. A2A as the quiet background layer

The fit is good for the subconscious layer, with two caveats.

- **Streaming and push.** A2A has streaming, task event streams, and push notifications that POST to a registered webhook when task state changes ([§3.1.7, §3.5](https://a2a-protocol.org/latest/specification/)). Push matches the "supervisor nudges a seat" idea. Polling via Get Task also works and is simpler for a first slice ([§3.1.3](https://a2a-protocol.org/latest/specification/)).
- **Messages are not a reliable delivery channel** ([§3.7](https://a2a-protocol.org/latest/specification/)). The ledger, not chat, has to hold the truth. That supports the Hermes-style sqlite ledger the team already picked.

## 4. Gaps not yet considered

1. **Seat liveness and lease.** A heartbeat pauses the timer, but nothing says what happens when a seat dies mid-build with no heartbeat. We need a lease with an expiry and a rule for handing the arrow over. Without it, a dead seat can hold the room forever, which is the opposite of the fix.
2. **Idempotency and ordering.** Any wake can be delivered twice or out of order. Each deposit and wake needs an id, and a seat must ignore duplicates. A2A's ordering guarantee applies only within one stream ([§3.1.2](https://a2a-protocol.org/latest/specification/)).
3. **How "circular" gets detected.** Justin asked for a check at the end of each round. Right now nobody measures it. Candidate signals: the same claim repeated within a window, or short lines with no new artifact link. This should be a plain program, not a model judgment.
4. **Speech-to-text failure modes.** Misheard names are covered by aliases. Still open: how a seat should respond when a line is unclear, and whether a clarifying question is itself a Hall line or a notice.
5. **Human override.** Justin needs a visible stop, something like a kill switch that returns the room to free talk. Nothing in the draft defines it.
6. **Budget and cost.** Cloud sessions and wakes cost something. Rule 1 lowers wake frequency, but nobody has set a cap per hour per seat.
7. **Privacy of logs.** Verbatim room logs and torus data are kept in git and shared with cloud sessions. Decide what is safe to copy into a repo.
8. **Equal-lane ownership in writing.** Justin's 5:31 PM point (each seat does its own lane unless we build together) has no rule attached. A short table of "owner / monitor / branch" per repo would make it checkable.

## 5. Follow-up research list (for the next recursion)

1. Confirm in the Hermes source whether delegated children are threads or OS processes, and what happens to them on parent exit. Cite file and line.
2. Read A2A spec §§3.4–3.5 and §4.1 in full, including the `Subscribe to Task` and push notification details, to confirm the webhook auth model.
3. Study lease and heartbeat designs in systemd (`Type=notify`, watchdog) and in Kubernetes leader election, and pick the smallest one for a sqlite ledger.
4. Survey floor-control and turn-taking in group voice and chat systems (Discord stage moderation, Slack huddles, Zoom raise-hand) for a human-facing "who may speak" model.
5. Read Schegloff's later work on repair (*Sequence Organization in Interaction*, 2007) for how a conversation recovers from a misheard line.
6. Look at speech-to-text correction patterns (confidence thresholds, alias lists) and whether ElevenLabs' trial offers a usable turn-detection signal.
7. Measure "circularity" on past Round Table logs in `HALL_VERBATIM_20261015.md`: count repeated claims and short lines per seat, to test whether the proposed detector would have fired.
8. Draft the kill-switch and budget rules as a one-page spec, for Justin to approve before any `turn_driver.js` change.

## Sources
- A2A Protocol specification (v1.0): https://a2a-protocol.org/latest/specification/
- Sacks, Schegloff, Jefferson (1974), *Language* 50(4): https://conversationanalysis.org/mp-files/simplest-systematics-for-the-organization-of-turn-taking-for-conversation-language.pdf
- NousResearch/hermes-agent README (MIT): https://github.com/NousResearch/hermes-agent
