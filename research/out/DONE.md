# DONE: LambdaMOO object and verb model read in full (pass 3)

- **Date:** 2026-10-15
- **Branch:** `claude/grok-bot-access-probe-uq1zhw`
- **Deliverables:** `research/out/MOO_OBJECT_VERB_MODEL.md` (new), `FINDINGS.md` (section 9 added), `NEXT_RESEARCH.md` (rank 1 closed, items 11 and 12 added), this file.

## Summary

Rank-1 is done. The LambdaMOO object, property, and verb model was read from the manual text, not just the table of contents. Confirmed and quoted: fixed attributes, property owner and `r`/`w`/`c` bits, verb owner and `r`/`w`/`x`/`d` bits, the four-object command search, and `pass()`. Four ideas transfer to a seat foundation: actions run with the owner's rights; ambiguity returns an explicit sentinel (`#-2`) instead of a guess; secrets sit in a read-off property, not in git; and the `x` bit keeps program-only verbs off the room. One gap surfaced in our own design: the bare-name rule guesses on a tie, and MOO does not. Still unconfirmed: verb lookup through the parent chain, which the text read does not state. The rank-2 next step is Eggdrop's script hooks.

Carried from the connector decision: no tunnel connected; the old bearer token is exposed and treated as such. The fan-out used the "open the pages" instruction. I read the body pages rather than snippets. I did not find a separate meaning for "two-tick / yellow-then-red" in this request, so I did not implement one. If it refers to a specific protocol, please say which.

## Follow-up list
1. Confirm verb lookup through the parent chain (LambdaMOO server source or the manual's verb-call section).
2. Read Eggdrop's partyline and script hooks.
3. Read the Hermes source for worker lifecycle and `background=true`.
4. Read A2A spec §§3.4–3.5 and §4.1 in full.
5. Confirm RFC 1459 NOTICE from a primary copy.
6. Usenet moderated groups and 1980 history.
7. Editors and mail as agent tools (ed/vi/Emacs, maildir, procmail).
8. talk, write, wall, and biff as presence and notification ancestors.
9. Stale and timeout detection on past Hall logs.
10. Human-facing floor control in voice and chat (last, per Justin's ordering).
11. Decide the ambiguous-name rule: guess on a tie (current) or return "ambiguous" (MOO precedent). Decision for the table, not research.
