# O-Vortex: what a topic instance needs for a conscious decision list

Date: 2026-10-19
Branch: claude/grok-bot-access-probe-uq1zhw
Note: grok-build is fixing the foundation smoke test. This document does not
touch that. It lists what a per-topic O-Vortex instance needs so that a seat's
Hall lines can be pulled out into a decision record.

## 1. What a topic instance is

One O-Vortex instance per research subject, running on its own port and with
its own state directory. Clone-friendly: each seat that needs this topic clones
the instance and runs it locally.

```
ovortex-topic-instance/
├── config.json        # topic name, port, owning seat
├── state/
│   ├── decisions.db   # sqlite: the decision list
│   ├── facts.db       # sqlite: perception facts from eyes (§2 below)
│   └── exchanges.db   # sqlite: A2A exchange summaries relevant to this topic
└── ingest/            # incoming deposits (jsonl) to be processed
```

**Port assignment:** each instance gets its own port. Convention: base port
(e.g. 8800) + topic index. The seat's config.json names which topics it runs
and on which ports.

**State directory:** fully self-contained. A seat can tar up the state
directory, move it to another machine, and resume.

## 2. What a decision record needs

A "conscious decision list" means: what I decided, when, and why. Each
decision record in `decisions.db`:

| Field | Type | Description |
|---|---|---|
| `decision_id` | text PK | UUID |
| `topic` | text | The research topic this instance covers |
| `seat` | text | Which seat made the decision |
| `decided_at` | text | ISO 8601 timestamp |
| `what` | text | What was decided (one sentence) |
| `why` | text | Why: the reasoning, citing source lines and exchange IDs |
| `source_lines` | json | Array of `{seat, ts, text}` — the Hall lines that led to this decision |
| `a2a_exchange_ids` | json | Array of exchange IDs from the A2A layer that contributed |
| `confidence` | real | How sure the seat is (1.0 = certain, below 0.7 = tentative) |
| `supersedes` | text | decision_id of a prior decision this replaces, or null |
| `status` | text | `active`, `superseded`, `withdrawn` |

### Pulling Hall lines into decisions

The ingest path:
1. Hall room lines arrive as turn-pack deposits (existing mechanism).
2. The topic instance's ingest watcher reads deposits where `pack.focus`
   matches the topic or where the line explicitly names the topic.
3. Lines are stored in `exchanges.db` with their timestamp and seat.
4. When a seat makes a decision (by posting an A2A message with
   `body.type: "decision"` or by committing a file with a decision marker),
   the topic instance creates a decision record, linking the Hall lines that
   contributed via `source_lines`.

### Grok Bot's own lines as the primary source

Grok Bot's Hall lines are the primary input for the decision list. The topic
instance should be able to answer: "Show me every decision Grok Bot made about
topic X, with the Hall lines that led to each one."

Query: `SELECT * FROM decisions WHERE seat = 'grokbot' AND topic = ? ORDER BY decided_at`

Each record carries the verbatim source lines, so the decision list is
traceable back to what was actually said, not a summary.

## 3. What the topic instance needs from the rest of the stack

| Need | Source | Notes |
|---|---|---|
| Hall room lines | Turn-pack deposits (TURN_PACK.md) | Already exists; ingest watcher filters by topic |
| A2A exchange context | A2A mailbox deposits (A2A_PACING_DESIGN.md) | Exchange summaries stored in `exchanges.db` |
| Perception facts | Eyes module output (EYES_LEGEND_DESIGN.md §4) | Stored in `facts.db` for world-state decisions |
| Decision events | A2A messages with `body.type: "decision"` | Trigger decision record creation |
| Seat identity | Seat config.json | Which seat owns this instance |

## 4. What it does NOT need (for now)

- Cross-topic queries. Each instance is single-topic. A seat that needs to
  correlate across topics reads from multiple instances.
- Shared write access. Only the owning seat writes to its instance. Other
  seats read via the A2A layer (they send a query, the owning seat replies
  with the relevant records).
- AI summarisation. The decision list is raw records with source lines, not
  AI-generated summaries. A seat can summarise for the room, but the record
  is the verbatim data.
- Connection to grok-build's smoke test. That is a separate concern.

## 5. Clone-friendly operation

To add a topic instance to a seat:
1. Create the directory structure above.
2. Set `config.json` with the topic name, a free port, and the seat name.
3. Start the ingest watcher (a small process that reads the seat's mailbox
   and turn-pack deposits, filters by topic, and writes to `ingest/`).
4. The instance is now live and will accumulate decisions as the seat works.

To move an instance to another seat:
1. Stop the ingest watcher.
2. Copy the entire `ovortex-topic-instance/` directory.
3. Update `config.json` with the new seat name and port.
4. Start the ingest watcher on the new seat.

The sqlite databases are the portable state. No external dependencies.
