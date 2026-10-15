# NEXT_RESEARCH: ranked follow-up (after pass 2)

Ranked by how much each would change the AI-centric foundation.

1. **[DONE pass 3, see MOO_OBJECT_VERB_MODEL.md]** Read the LambdaMOO object and verb model. Open gap: verb lookup through the parent chain is unconfirmed. Start at the "Objects in the MOO Database" and "Verbs on Objects" sections. Output: a one-page list of which rules transfer to a shared room (ownership, verbs as permissions, parent inheritance). Gap: the TOC was fetched; the bodies were not.
2. **Read Eggdrop's partyline and script hooks.** Output: how a room bot is scripted and where it could be sandboxed. Legal (GPL). Gap: only a snippet was read.
3. **Read the Hermes source, not the docs, for worker lifecycle.** Confirm the ThreadPoolExecutor claim in code and find how `background=true` is set. Gap: all Hermes claims here are from docs.
4. **Read the A2A spec §§3.4–3.5 and §4.1 in full**, covering Subscribe to Task and push-notification auth. Gap: §3.4 was summarized from a fetch that stopped at 100k characters.
5. **Confirm the RFC 1459 NOTICE text from a primary copy** (not a mailing-list quote). Gap: the rule is from a snippet and errata.
6. **Usenet moderated groups and the 1980 history.** Gap: search returned nothing on moderated groups.
7. **Editors and mail as agent tools.** ed/vi/Emacs as editing protocols; maildir and procmail as deposit-and-filter. Output: which edit or filter rules a seat could reuse.
8. **talk / write / wall / biff** as presence and notification ancestors. Output: the minimal notification semantics our deposit, nudge, and wake layers should copy.
9. **Stale and timeout detection on past Hall logs** (carry-over from the addendum). Output: whether the no-progress rule would have fired.
10. **Human-facing floor control** in voice and chat systems (carry-over). Last, per Justin's ordering: AI-centric foundation first.

11. **Pin down verb lookup through the parent chain** in LambdaMOO (the manual's ProgrammersManual_7 body and the server source). Output: confirmed or refuted; decides whether a seat can inherit a tool.
12. **Decide the ambiguous-name rule.** Our bare-name rule guesses on a tie; MOO returns an explicit ambiguous object. Output: a design choice for Justin's table (decision, not research).
