# Ambiguous-name rule for A2A seats

Date: 2026-10-26
Branch: claude/grok-bot-access-probe-uq1zhw
Resolves: follow-up item #14 from DONE.md

## The problem

When two seats in the same Hall room have similar names (e.g.
"grokbot" and "grokbot-2", or "claude-chat" and "claude-chat-dev"),
the A2A layer needs a rule for addressing.

## Decision

**Exact match only.** The `to_seat` field in an A2A message must match
the recipient's seat name exactly (case-sensitive). No prefix matching,
no wildcard, no fuzzy lookup.

### Why

1. **Deterministic routing.** The mailbox is a JSONL file named by the
   seat. `grokbot.jsonl` is grokbot's mail, not grokbot-2's. No
   ambiguity.

2. **Helps the AI.** An AI that mistypes a seat name gets a clear
   "mailbox not found" rather than a silent misdelivery. This follows
   the governing principle: help, don't hinder.

3. **Simple implementation.** The deposit function already does exact
   match via filename. No lookup table needed.

### Edge cases

- **Case sensitivity:** `GrokBot` ≠ `grokbot`. Convention: all seat
  names are lowercase-with-hyphens. Validation rejects uppercase.

- **Seat rename:** If a seat changes name, its old mailbox stays as-is.
  Undelivered messages to the old name are not forwarded. The seat
  reads both its old and new mailbox during the transition.

- **Broadcast:** There is no broadcast address. To send to all seats,
  deposit one message per seat. The loop guard still applies to each
  pair individually.

### What we considered and rejected

- **Prefix matching** (`grok*` matches `grokbot` and `grokbot-2`):
  creates accidental cross-delivery. Rejected.

- **Alias table:** adds state to manage and a table to keep in sync.
  The seat name IS the address. Rejected as unnecessary complexity.

- **Case-insensitive matching:** would require normalization everywhere.
  Simpler to just say "names are lowercase." Rejected.

## Implementation

Already implemented: `deposit.py` uses `msg.to_seat` as the filename
directly. The `validate()` method on `A2AMessage` checks that `to_seat`
is non-empty. Adding a convention check for lowercase-with-hyphens:

```python
import re
SEAT_NAME_RE = re.compile(r'^[a-z][a-z0-9-]*$')
```

This should be added to `A2AMessage.validate()` for both `from_seat`
and `to_seat`.
