# Findings: AI-centric seat foundation (pass 4, recursive depth)

## How to read the tags
- **[raw]**: primary text read in full, via `curl` to the primary URL or a `git clone --depth 1` of the upstream repo, or extracted from a saved PDF. This is the strong tag.
- **[summary]**: read through WebFetch. That tool returns a small model's answer to a prompt, not the page text. Useful for orientation; not enough to quote from.
- **[snippet]**: from a search result only. A lead, not a fact.
- **[unverified]**: claimed, not checked.

Every claim below that matters is tagged [raw] unless noted. Where a pass-2 claim was overturned, it says so.

## 1. Hermes: sessions are OS processes, delegations are threads [raw, source]
This corrects pass 2. The team's claim was "Hermes children are in-process threads, so they die with the parent." That is true for delegated subagents, but Hermes has a second, process-level layer.

- **Delegated subagents are threads.** `agent/subagent_lifecycle.py` states the rule in its docstring: "Children run in-process only." It uses `DaemonThreadPoolExecutor(max_workers=8)`. The async path, `tools/async_delegation.py` (the `delegate_task(background=true)` registry), uses a daemon executor too. The daemon wrapper is `tools/daemon_pool.py`, a `ThreadPoolExecutor` subclass.
- **But async delegation is durable.** It writes to an sqlite table (`async_delegations`) with `owner_pid` and `owner_started_at`. Liveness is checked by pid and start time. `recover_abandoned_delegations()` marks any record whose owner has gone as: "Delegation owner exited before recording a terminal result; outcome unknown." The record survives, and the outcome is marked unknown rather than retried. This is the docs' "unknown" behaviour, now seen in code.
- **Sessions run in real OS processes.** `gateway/session_managed_worker.py` spawns `subprocess.Popen([sys.executable, '-m', 'agent.managed_worker'], ...)`. The worker's docstring: "stdin is the owner's bounded bootstrap/control pipe; a duplicate of stdout is reserved for framed events." Launch credentials are kept out of argv and logs. There is also a worker-side ledger binding in `tools/async_delegation_worker.py`, which refuses to bind unless the process is a worker and the pid matches.
- **Implication.** Hermes has already built the pattern our notes asked for, at the session level: OS-process workers, a control pipe, framed results, and a durable ledger that records "unknown" on owner death. Its gap is that delegated children stay threads. So the lesson is not "avoid Hermes." It is "copy the managed-worker shape and keep delegation children inside a worker process." That moves our design from "borrow the ledger" to "borrow the worker."

## 2. Hermes limits, from the docs [summary; consistent with code]
- Default depth 1 (flat). The docs say "no upper ceiling — cost is the practical limit." Leaf subagents cannot call `delegate_task`, `clarify`, `memory`, `send_message`, or `cronjob`.
- Consistency check: the code's depth and blocklist should be read to confirm. Not done in this pass. [unverified in code]

## 3. IRC NOTICE: the rule, and who it was written for [raw, RFC 1459]
- RFC 1459 §4.4.2 (read from the full rfc-editor text): "automatic replies must never be sent in response to a NOTICE message. This rule applies to servers too." The stated purpose: "to avoid loops between a client automatically sending something in response to something it received."
- The same section names who the rule is for: "This is typically used by automatons (clients with either an AI or other interactive program controlling their actions)."
- **Implication.** The 1993-era rule was written for AI-controlled clients. Our "agreement goes out as a notice" rule is not a metaphor; it is the rule the RFC gives for exactly this case.

## 4. Eggdrop: partyline routing by prefix, and settings as data [raw, docs]
Recursion: the Eggdrop "about" page (raw), then the links to `using/partyline.html` and `using/autoscripts.html` (both raw).
- **Partyline routing.** Plain text goes to everyone on the channel. A message starting with `,` goes only to bot owners. One starting with `'` goes only to users on the local bot. Channels are either botnet-wide (1–99,999) or local (`*0`–`*99,999`).
  - Implication: a room can route by prefix and by scope (local vs. global) without a model deciding who hears what. That is the "boring program" the team wants.
- **Autoscripts keep settings in a manifest.** "any setting intended should now be located in the manifest.json file, not the Tcl script file." Each setting has a type, a description, and a default. The docs also say an autoscript "should not require a user to manually open the script in an editor."
  - Implication: seat configuration (who monitors what, what a seat may do) belongs in a data file a human can read and change, not in the code that runs it.
- **Isolation by convention.** The docs advise wrapping scripts in a namespace to avoid variable collisions. Weak isolation, but a simple rule.

## 5. LambdaMOO: the object and verb model, read from the full text [raw, PDF]
Full transfer list is in `MOO_OBJECT_VERB_MODEL.md`. The points that matter for a shared room:
- **A verb runs with its owner's permissions.** "The owner of a verb also determines the permissions with which that verb runs; that is, the program in a verb can do whatever operations the owner of that verb is allowed to do and no others."
- **Verb lookup walks ancestors, with a recursion cap.** "If neither the object nor any of its ancestors defines a verb matching the given name, E_VERBNF is raised." Nested calls are capped at "the default limit is 50 levels." (Closes the pass-3 gap.)
- **Ambiguity is explicit.** The command parser uses `$ambiguous_match` (`#-2`) when more than one object matches; "exact matches take precedence over prefix matches." Our bare-name rule guesses on a tie. A gap.
- **Secrets are read-off properties.** The manual's password example sets read to off and makes a wizard the owner.
- **`x` bit.** "If the 'x' bit is not set, the verb cannot be called from inside a program." Program-only verbs can't be triggered from the room.
- **`pass()`.** A child verb can call the parent's verb of the same name, to extend it without rewriting.

## 6. Pass-2 claims, status
- "Children are threads" (Hermes): **refined** above. Delegated children are threads; sessions are OS processes.
- "Restart records children as unknown": **refined**. It is owner-process death, detected by pid and start time, not restart as such.
- "Hermes depth 1": **summary-confirmed**, code not yet read.
- "Eggdrop author Robey Pointer": **snippet**, not reopened this pass.

## What matters most for an AI-centric seat foundation
1. **Borrow the worker, not just the ledger.** Hermes already runs sessions in OS-process workers with a control pipe and framed results, and it marks work "outcome unknown" when its owner dies. Our workers should be processes with that shape, and delegation children should stay inside a worker rather than in the parent's threads. [raw]
2. **Routing by prefix and scope is a program, not a judgment.** Eggdrop's partyline and IRC's NOTICE both decide who hears a line from its shape, not its content. [raw]
3. **Ambiguity returns an explicit "ambiguous" value.** MOO does this; our bare-name rule guesses on a tie. This should be a decision on the table. [raw]
4. **Verb-level permissions, owner-scoped.** Each action runs with the owning seat's rights, so one seat can't act with another's. [raw]
5. **Secrets belong in read-off properties, not git.** [raw]
6. **Config as data.** Eggdrop's manifest is the model for who-monitors-what. [raw]
7. **Recursion caps are part of the model.** MOO caps nested calls at 50; Hermes caps delegation depth. Our design should name a cap too. [raw + summary]
