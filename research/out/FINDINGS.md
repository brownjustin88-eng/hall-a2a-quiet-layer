# Findings: what matters for an AI-centric seat foundation (pass 2, demo)

Verification levels: **[fetched]** read from a primary page in this pass. **[snippet]** from a search result only. **[unverified]** claimed but not checked.

## 1. Hermes isolation: the team's claim holds, from the docs [fetched]
- Children run on a `ThreadPoolExecutor` with the configured concurrency as max workers. The docs say child execution is "process-local to that owner." So children are threads, not separate processes. [fetched]
- `/stop`, or closing or resetting the owning session, "ends its background children." Stopped children return `status="interrupted"` with partial output. [fetched]
- A Hermes restart does not resume a running child; its attempt is recorded as `unknown`. [fetched]
- Closing a TUI viewer of a gateway-owned session does not kill the gateway's work. [fetched]
- **Implication for us:** the drop-list (threads die with the parent, restart leaves `unknown`) is confirmed. Our plan to make workers OS processes is still right.

## 2. Hermes limits: smaller than a blog implied [fetched]
- Default depth 1 (flat). No upper ceiling stated, "cost is the practical limit."
- Leaf subagents cannot call `delegate_task`, `clarify`, `memory`, `send_message`, or `cronjob`. Orchestrators keep `delegate_task` only.
- **Implication:** a seat-level "orchestrator" pattern would need an explicit depth cap in our own design, not inherited from Hermes.

## 3. Async delegation exists [fetched, partly]
- Top-level calls run in the background; the handle returns at once and the result arrives as a new message. Batch results arrive consolidated by default.
- How `background=true` is set is not explained on the page. [unverified]
- **Implication:** a fire-and-forget pattern exists in Hermes, which is the shape our "work panel, not room" rule needs. But the durability of that background work is the thread-based weak point from section 1.

## 4. IRC NOTICE: our draft's citation is right [snippet, RFC via errata]
- RFC 1459 §4.4.2: a client or server must not send an automatic reply to a NOTICE. The stated purpose is to prevent reply loops between automated programs. [snippet]
- Later CTCP practice: queries go out as PRIVMSG, replies as NOTICE. [snippet]
- **Implication:** rule 4 of our protocol (agreement as notice) matches a 1990s loop-prevention rule. Keep it.

## 5. Unix pipes: composition as the ancestor of agent chaining [snippet]
- McIlroy's 1964 memo proposed connecting programs like garden hoses. Thompson implemented pipes in 1973 (one 1972 date dispute). [snippet]
- **Implication:** the strongest old idea for us is that a small program reading and writing plain streams composes without a central orchestrator. That argues for dumb workers plus a ledger, not a smart coordinator.

## 6. Usenet: store-and-forward is an A2A ancestor [snippet]
- RFC 850 (June 1983) defined one article format, required to be valid RFC 822 mail. The RFC says it does not specify an Internet standard and leaves transmission to each site. [snippet]
- Usenet began around 1979 with UUCP and store-and-forward transfer. [snippet]
- **Implication:** deposit-and-pull (a message waits in a spool until a reader arrives) is the oldest form of the "quiet" channel. Our deposit layer is this shape.

## 7. LambdaMOO: the live room with objects and verbs [snippet, thin]
- Created by Pavel Curtis in early 1991, from Xerox PARC's social VR work. The manual's sections name objects, properties, verbs, and a built-in command parser. [snippet + TOC fetched]
- The object-model text was not read. [unverified]
- **Implication:** a MOO is the closest precedent for a shared room where agents and humans both hold objects and act. We have not read enough to copy any of its rules.

## 8. Eggdrop: a maintained, scriptable bot in the room [snippet]
- Written by Robey Pointer in Dec 1993, GPL-2.0-or-later, extended with C modules and Tcl. Still maintained (stable 1.10.1 per Wikipedia, Aug 2025). [snippet]
- **Implication:** a bot that lives in a room and is scripted by its users is a legal, open ancestor for a Hall seat. Worth reading its partyline and script hooks before inventing ours.

## What matters most for an AI-centric seat foundation
1. Durability is the weak point of in-process agents. Hermes' own docs say it. Build the ledger and OS-process workers before anything clever. [fetched]
2. Plain streams and deposit-and-pull beat a central smart coordinator. Pipes and Usenet both say so. [snippet]
3. Loop prevention is a rule, not a model judgment. IRC's NOTICE rule is the precedent. [snippet]
4. Use depth caps and tool blocklists explicitly. Hermes ships them; our design should too. [fetched]

## 9. LambdaMOO object and verb model, read in full (pass 3) [quoted]
See `MOO_OBJECT_VERB_MODEL.md`. The main findings:
- Actions run with the owner's permissions, not the caller's.
- An ambiguous name returns the explicit `$ambiguous_match` object (`#-2`); the server does not guess. Our bare-name rule guesses on a tie. That is a gap to close.
- Secrets go in a read-off property owned by a privileged object. Not in git.
- The `x` bit keeps program-only verbs off the room. A model for internal A2A calls.
- `pass()` extends a parent's behavior without rewriting it.
- Verb lookup through the parent chain is **not confirmed** in the text read.
