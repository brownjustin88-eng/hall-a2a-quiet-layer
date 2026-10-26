# A2A Spec §§3.4–3.5, §4.1 — Raw Notes

**Source:** https://github.com/google/A2A specification.md (raw text read 2026-10-26)

## §3.4 Multi-Turn Interactions

### contextId (§3.4.1)
- Server MAY generate contextId when message arrives without one; MUST include in response
- Server MAY accept client-provided contextId; if can't, MUST reject (not silently replace)
- Client SHOULD treat server-generated contextId as opaque
- Tasks/messages sharing a contextId SHOULD be treated as one session
- Server MAY implement context expiration

### taskId (§3.4.2)
- Server-generated, unique per task
- taskId in a message MUST reference existing task; otherwise TaskNotFoundError
- No client-generated taskIds for new tasks

### Multi-Turn Patterns (§3.4.3)
- contextId alone → new task in existing context
- taskId (with or without contextId) → continue existing task
- taskId without contextId → server infers contextId from task
- contextId mismatch → MUST reject
- input-required → client continues with same taskId + contextId
- referenceTaskIds for related tasks; agents SHOULD use them for follow-ups

**Relevance to our A2A mailbox:** Our design uses seat names and message IDs
rather than contextId/taskId, which is fine — we're not implementing the Google
A2A wire protocol, we're borrowing its pacing philosophy. Key takeaway: the spec
treats multi-turn as stateful sessions, which aligns with our exchange_cap /
prior_exchange_count loop guard approach.

## §3.5 Task Update Delivery

Three mechanisms:
1. **Polling** — Get Task (simple, high latency)
2. **Streaming** — SSE, requires capabilities.streaming = true
3. **Push notifications** — webhooks, requires capabilities.pushNotifications = true

Event ordering: MUST be delivered in generation order, MUST NOT be reordered.
Multiple concurrent streams per task allowed; events broadcast to all.

**Relevance:** Our mailbox is append-only JSONL — inherently ordered. We don't
need streaming or push since the AI reads the mailbox at its own pace (the
"when-ready" urgency). The ordering guarantee is already met by flock + append.

## §4.1 Core Objects

| Object     | Notes                                                    |
|------------|----------------------------------------------------------|
| Task       | Stateful work unit with server-generated id              |
| TaskStatus | Current state + optional message                         |
| TaskState  | Enum: SUBMITTED, WORKING, COMPLETED, FAILED, CANCELED, REJECTED, INPUT_REQUIRED, AUTH_REQUIRED |
| Message    | Communication turn, has role + parts                     |
| Role       | ROLE_USER, ROLE_AGENT                                    |
| Part       | Text, file, or structured data                           |
| Artifact   | Task output (results SHOULD be artifacts, not messages)  |

Terminal states: COMPLETED, FAILED, CANCELED, REJECTED.
Interrupted states: INPUT_REQUIRED, AUTH_REQUIRED.

**Relevance:** Our A2AMessage.body already has type/subject/content/references
which maps to the Part concept. We don't implement Task lifecycle because the
AI controls its own loop — there's no external task manager. The spec's
distinction between Messages (conversation) and Artifacts (outputs) aligns with
our separation of A2A messages (conversation) from O-Vortex decisions (outputs).

## Summary

The Google A2A spec §§3.4-3.5 and §4.1 confirm our design choices:
- Stateful multi-turn via IDs → we use message_id + loop_guard
- Ordered delivery → we use append-only JSONL with flock
- Self-paced consumption → our "when-ready" urgency is the natural default
- Messages vs artifacts → our A2A mailbox vs O-Vortex decisions
- No wire-protocol compatibility needed — we borrow the philosophy, not the JSON-RPC binding
