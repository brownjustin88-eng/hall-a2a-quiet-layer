# NEXT_RESEARCH: re-ranked after pass 4

Ranked by how much each would change the AI-centric foundation, and by how much depth is still missing.

1. **Read the Hermes worker and delegation code to the end.** Specifically: how `delegate_task` from inside a managed worker is hosted (thread or process), whether the depth limit and blocklist are enforced in code, and how `background=true` is parsed. Depth so far: 6 hops, but the delegation-inside-worker path is not traced. Output: one page on "where a delegated child actually runs."
2. **Trace the managed-worker admission path.** `gateway/session_worker_reservation.py`, `session_worker_spawn.py`, and `agent/managed_worker.py` framing. Output: the minimum protocol a seat-worker needs (spawn, control pipe, framed events, durable outcome). This is the direct design input for the seat foundation.
3. **Eggdrop partyline and autoscripts, one more hop.** Open `using/botnet.html` and the scripting API pages to see how scripts are isolated and how the botnet propagates routing. Depth so far: 3.
4. **A2A spec, §§3.4–3.5 and §4.1, in raw text.** Fetch with `curl` and extract, not WebFetch. Depth so far: summary only.
5. **Re-verify the Hermes depth and blocklist in code**, then close the "unverified in code" tag in FINDINGS.md section 2.
6. **Usenet and the 1980 history, raw.** Open RFC 850 in full (curl) and one moderated-newsgroup history source. Depth so far: snippet only.
7. **Unix pipes, raw.** The McIlroy and Thompson accounts from a primary history source. Depth so far: snippet only.
8. **talk, write, wall, biff, raw.** Man pages or source for the notification semantics. Depth so far: none.
9. **Editors and mail as agent tools.** ed, maildir, procmail. Depth so far: none.
10. **Decide the ambiguous-name rule** (a table decision, not research): tie → guess (current) or tie → `ambiguous` (MOO precedent).
11. **Stale and timeout detection on past Hall logs** (carried over).
12. **Human-facing floor control in voice and chat** (last, per Justin's ordering).
