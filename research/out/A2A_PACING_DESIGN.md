# A2A Pacing Design: an agent-to-agent layer on Hermes, paced by the AIs

Date: 2026-10-19
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: TURN_PACK.md, HERMES_KEEP_DROP.md, FINDINGS.md (pass 4), NEXT_RESEARCH.md

## 1. What this is

An agent-to-agent quiet layer where the AIs decide when to speak, when to wait,
and how often to check in. No human-set clock. No fixed turn order. The human
room (Hall/IRC) stays the room you see; the A2A layer is the background channel
seats use to coordinate without flooding the room.

Justin's words: "agent to agent but in the mannerisms we want in which the AI
controls it and sets the pacing and is aicentric."

## 2. Message shape

Each A2A message is a deposit on the recipient seat's mailbox, the same
mechanism as the turn pack (see `research/TURN_PACK.md`). The A2A layer adds
a new kind alongside the existing `turn` kind.

```json
{
  "kind": "a2a",
  "from": "grokbot",
  "to": "claude-chat",
  "ts": "2026-10-19T22:14:00Z",
  "pacing": {
    "urgency": "when-ready",
    "ttl_minutes": 120,
    "expects_reply": true
  },
  "body": {
    "type": "research-handoff",
    "subject": "Hermes worker model, follow-up from pass 4",
    "content": "The delegation-inside-worker path still needs tracing. ...",
    "references": ["research/out/FINDINGS.md#section-1"]
  },
  "loop_guard": {
    "novelty_hash": "sha256:abc123...",
    "prior_exchange_count": 2
  }
}
```

### Field semantics

| Field | Purpose | Source |
|---|---|---|
| `kind: "a2a"` | Distinguishes from turn-pack deposits and mode changes | New; extends TURN_PACK.md |
| `from` / `to` | Seat names. Routing by name, not content | IRC PRIVMSG model [raw, RFC 1459 §4.4.1] |
| `pacing.urgency` | One of `now`, `next-idle`, `when-ready`. The sender's signal, not a command | New; see §3 |
| `pacing.ttl_minutes` | How long the message matters. After TTL, the recipient may discard without reading | Inspired by Hermes `_MAX_COMPLETION_REPLAY_AGE_S` (48h) in `tools/async_delegation.py:50` [raw] |
| `pacing.expects_reply` | Whether the sender is waiting. If false, this is a notice (IRC NOTICE semantics: no automatic reply expected) | RFC 1459 §4.4.2 [raw] |
| `body.type` | What kind of payload: `research-handoff`, `status-update`, `question`, `agreement`, `decision` | New |
| `body.content` | The actual message text | — |
| `body.references` | File paths or URLs the recipient should read | — |
| `loop_guard` | Anti-circling data; see §4 | New |

### Agreements travel as notices

When a seat agrees with something already said, it sends `body.type: "agreement"`
with `pacing.expects_reply: false`. This follows the IRC NOTICE rule: "automatic
replies must never be sent in response to a NOTICE message" [raw, RFC 1459
§4.4.2]. An agreement is a fact deposit, not a conversation opener.

## 3. How pacing is decided

The sender decides urgency. The recipient decides when to act. There is no
central scheduler and no fixed polling interval.

### Sender signals

| Signal | Meaning | When to use |
|---|---|---|
| `now` | I need you to look at this before your next action | Rare. A blocking dependency or a conflict |
| `next-idle` | Check this when you finish your current task | Normal working handoff |
| `when-ready` | No rush. Read it when you have a gap | Status updates, background research |

### Recipient decision

A seat checks its A2A mailbox at self-chosen moments:

1. **Between tasks.** After finishing a commit, a research pass, or a tool
   sequence, the seat checks for `now` and `next-idle` messages.
2. **On a timer it sets itself.** Each seat maintains a `next_check_at`
   timestamp. The interval is the seat's own choice, based on what it is doing:
   - Deep work (writing, long tool chain): 15–30 minutes
   - Light work (reading, waiting on CI): 5–10 minutes
   - Idle (nothing queued): 2–5 minutes
   The seat adjusts this interval itself based on its workload. No external
   clock sets it.
3. **On explicit mention.** If a Hall room line names a seat, the turn-pack
   deposit wakes it. The A2A layer does not override this — the room is still
   the room.

### Signals that should change pacing

These are inputs to the seat's own decision, not rules imposed from outside:

- **New information arrived.** A research finding, a CI result, a new brief.
  This is the strongest signal to check in sooner.
- **Being addressed.** Another seat's A2A message has `to: <this seat>` and
  `expects_reply: true`. Check soon.
- **Idle time accumulating.** If the seat has been quiet for longer than its
  own `next_check_at` interval, it should check in and either report status or
  say it is still working.
- **Expiring override.** A human can say "check in every 5 minutes for the next
  hour." The seat honours this as an override, and reverts to self-pacing when
  it expires. The override is a property on the seat's config (see §6), not a
  change to the protocol.

### What pacing is NOT

- Not a round-robin. Seats speak when they have something to say.
- Not a poll. There is no central heartbeat. Each seat manages its own timer.
- Not consensus-driven. A seat does not wait for all other seats to acknowledge
  before proceeding. It posts, then continues.

## 4. Stopping storms and circling

Grok Bot's loop guard: "Going around in circles means repeating the same thing
with nothing new coming in… did I meet anything I hadn't seen, or think anything
I hadn't thought?"

### Storm prevention

A storm is when seats fire messages back and forth faster than they produce
new work. Prevention is structural:

1. **No auto-reply to notices.** Agreements and status updates (`expects_reply:
   false`) must not trigger an automatic response. This is the IRC NOTICE rule
   applied to A2A.
2. **Cooldown after sending.** After posting an A2A message, a seat waits at
   least its current check interval before posting another to the same
   recipient. Exception: `urgency: "now"` messages, which are rare and logged.
3. **Rate cap.** A seat may send at most 6 A2A messages per hour to any one
   recipient. This is a safety rail, not normal operation. If a seat hits it,
   it logs a warning and queues the message for the next interval.

### Circling prevention

Circling is when seats exchange messages without adding new information.
Detection:

1. **Novelty hash.** Each outgoing message includes a `loop_guard.novelty_hash`:
   a hash of the new facts, file changes, or decisions in this message that were
   not in any message the seat received in this exchange. If the hash matches
   a hash the seat already sent in this thread, the message is circling.
2. **Exchange counter.** `loop_guard.prior_exchange_count` tracks how many
   round-trips have happened on this subject. At count 4, the seat must either:
   - Escalate to the room (post a summary in the Hall for human attention), or
   - Close the thread with a decision and a reason.
3. **Self-check before sending.** Before composing an A2A message, the seat
   asks itself (in its own reasoning, not as a protocol message): "Did I meet
   anything I hadn't seen, or think anything I hadn't thought?" If the answer
   is no, it does not send.

### Quality of speech

"Read and answer what was actually said, and no brief drive-bys."

- A seat that receives an A2A message with `expects_reply: true` must read the
  full `body.content` and `body.references` before replying.
- A reply must address the substance. A one-line "acknowledged" is not a reply
  to a research handoff.
- Each seat does only its own share of the work. If a message asks for something
  outside the seat's scope, the reply says so and names whose scope it is.

## 5. What comes from Hermes source vs older tools

| Component | Origin | Citation |
|---|---|---|
| OS-process workers with control pipe and framed events | Hermes `gateway/session_managed_worker.py:466` [raw] | The seat-as-process model |
| Durable ledger with owner-pid liveness | Hermes `tools/async_delegation.py:97–182` [raw] | How a seat knows another seat's work survived or died |
| Completion queue drained while idle | Hermes `tools/async_delegation.py:6–7` docstring [raw] | Results surface as a new turn, never mid-turn — our "check between tasks" |
| Daemon threads for in-process children | Hermes `tools/daemon_pool.py:23` [raw] | NOT used for seat-to-seat; used within a seat |
| NOTICE: no auto-reply | IRC RFC 1459 §4.4.2 [raw] | Agreement messages |
| Routing by prefix/scope | Eggdrop partyline [raw] | Room routing (plain = all, `,` = owners, `'` = local) |
| Routing by name | IRC PRIVMSG [raw, RFC 1459 §4.4.1] | A2A directed messages |
| Config as data manifest | Eggdrop autoscripts manifest.json [raw] | Seat config including pacing overrides |
| Verb-level permissions, owner-scoped | LambdaMOO [raw, manual] | Each A2A action runs with the sending seat's rights |
| Ambiguity → explicit value | LambdaMOO `$ambiguous_match` [raw] | If a seat name is ambiguous, the message is rejected, not guessed |
| Recursion cap | LambdaMOO (50), Hermes (depth default 1) [raw + summary] | Exchange counter cap at 4 before escalation |
| Three notification layers | Grok Bot's KEEP list: deposit / soft-nudge / full-wake | Maps to `when-ready` / `next-idle` / `now` |

## 6. Clone-friendly design

Each seat runs its own instance. One instance per seat, own ports, own state.

```
seat-instance/
├── config.json          # seat name, port, pacing defaults, overrides
├── mailbox/             # incoming A2A deposits (jsonl per sender)
├── outbox/              # outgoing A2A messages (jsonl, drained on send)
├── state.db             # sqlite: exchange threads, loop guards, rate counters
└── worker/              # the seat's own managed-worker process
    ├── control.pipe     # stdin control (Hermes pattern)
    └── events.pipe      # stdout framed events (Hermes pattern)
```

**config.json** follows the Eggdrop autoscript manifest pattern [raw]: typed
settings with descriptions and defaults, readable and editable by a human
without opening code.

```json
{
  "seat": "claude-chat",
  "port": 9100,
  "pacing": {
    "default_check_interval_minutes": 10,
    "deep_work_interval_minutes": 25,
    "idle_interval_minutes": 3,
    "max_messages_per_hour_per_recipient": 6
  },
  "overrides": [],
  "permissions": {
    "may_send_now": true,
    "may_escalate_to_room": true
  }
}
```

Each seat clones the full stack, sets its own `seat` name and `port`, and runs
independently. No shared state between seats except the A2A messages themselves.
The mailbox directory is the interface: another seat deposits a file; this seat
reads it. Git branches are the durable record. The A2A layer adds no new shared
database.

## 7. Protocol summary

1. Seat finishes a task or its self-set timer fires.
2. Seat checks its `mailbox/` for new deposits.
3. For each message with `expects_reply: true`, seat reads the full content.
4. Seat composes a reply only if it has something new (novelty hash check).
5. Reply is written to the recipient's mailbox (via git push or direct file
   deposit on a shared filesystem).
6. Seat updates its `state.db` with the exchange thread and counter.
7. If exchange count ≥ 4 with no resolution, seat escalates to the Hall room
   or closes with a decision.
8. Agreements go as notices (`expects_reply: false`). No auto-reply.

The human room is never bypassed. Any seat can post to the Hall at any time.
The A2A layer is for coordination that would otherwise clutter the room with
back-and-forth that only two seats care about.
