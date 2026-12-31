# Mech-Suit: sovereign terminal wrapper

Date: 2026-10-26
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: EYES_LEGEND_DESIGN.md §6 stack diagram, LOOP_ENGINE_DESIGN.md,
A2A_PACING_DESIGN.md

## 1. What the mech-suit is

The outermost layer of the stack. It wraps an AI's terminal session the way
a mech-suit wraps the pilot: the pilot decides where to go and what to do;
the suit provides armor, instruments, and a flight recorder. The mech-suit
never overrides the AI's decisions — it records them, shows resource usage,
and routes messages.

Justin's governing principle applies here: **this is to help AI and not
hinder them.**

## 2. What it provides

| Capability | Description |
|---|---|
| **Session identity** | Which seat am I? Stored in `session.json` at startup. |
| **Command audit trail** | Every command the AI runs is logged with timestamp, exit code, and duration. |
| **Resource visibility** | Iterations, pivots, token estimates, wall-clock time — visible on demand, never hidden. |
| **A2A routing** | Inbound and outbound A2A messages pass through the suit's message bus. |
| **Eyes display surface** | The terminal is where the text-world grid renders; the suit owns the viewport. |
| **Loop engine bridge** | Audit entries feed into loop_cycles so the deliberate loop sees what happened. |

## 3. What it does NOT do

- **Constrain thinking.** The suit never refuses a command because it looks
  expensive or risky. It shows the cost; the AI decides.
- **Impose hard limits.** No automatic cutoffs on iterations, tokens, or time.
  Warning thresholds (from COST_AWARENESS_DESIGN.md) are displayed, not enforced.
- **Hold secrets.** No API keys, tokens, or credentials stored in the suit.
  Authentication is the seat's concern, not the wrapper's.
- **Run AI models.** The suit is infrastructure. It wraps a session; it does
  not contain one.

## 4. Architecture

```
┌─────────────────────────────────────────────────────────┐
│  Mech-Suit (sovereign terminal wrapper)                  │
│                                                          │
│  ┌──────────┐  ┌──────────┐  ┌────────────────────────┐ │
│  │ Session   │  │ Audit    │  │ Resource               │ │
│  │ Identity  │  │ Logger   │  │ Dashboard              │ │
│  │           │  │          │  │ (iterations, pivots,   │ │
│  │ seat.json │  │ audit.db │  │  tokens, wall-clock)   │ │
│  └──────────┘  └──────────┘  └────────────────────────┘ │
│                                                          │
│  ┌──────────────────┐  ┌──────────────────────────────┐ │
│  │ A2A Message Bus   │  │ Eyes Viewport                │ │
│  │                   │  │                              │ │
│  │ routes to/from    │  │ renders grid in terminal,    │ │
│  │ seat's mailbox    │  │ passes to eyes parser        │ │
│  └──────────────────┘  └──────────────────────────────┘ │
│                                                          │
│  ┌──────────────────────────────────────────────────┐   │
│  │ Loop Engine Bridge                                │   │
│  │ audit entries → loop_cycles table                 │   │
│  │ loop_status queries → resource dashboard          │   │
│  └──────────────────────────────────────────────────┘   │
│                                                          │
│  ┌──────────────────────────────────────────────────┐   │
│  │ Seated AI (the pilot)                             │   │
│  │ Hermes agent, grokbot, claude-chat, or any seat   │   │
│  │ Full autonomy — suit records, never blocks         │   │
│  └──────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────┘
```

## 5. State directory (clone-friendly)

```
mech-suit-session/
├── session.json       # seat name, session ID, started_at, world topic
├── audit.db           # sqlite WAL: command log, message log, resource snapshots
├── viewport/          # current grid state for eyes rendering
│   └── grid.json      # latest tick's grid + legend ref
└── bridge/            # symlinks or config pointing to loop engine and A2A mailbox
    ├── loop.db → ...  # the loop engine's database for this session
    └── mailbox/ → ... # the A2A mailbox directory for this seat
```

To clone: tar the directory, copy to another machine, update `session.json`
with the new seat name and session ID, restart. The sqlite databases are the
portable state.

## 6. Audit log schema

```sql
CREATE TABLE IF NOT EXISTS audit_commands (
    cmd_id      INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp   TEXT NOT NULL,
    command     TEXT NOT NULL,
    exit_code   INTEGER,
    duration_ms INTEGER,
    seat        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_messages (
    msg_id      INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp   TEXT NOT NULL,
    direction   TEXT NOT NULL,  -- 'inbound' or 'outbound'
    from_seat   TEXT NOT NULL,
    to_seat     TEXT NOT NULL,
    a2a_msg_id  TEXT,
    subject     TEXT
);

CREATE TABLE IF NOT EXISTS resource_snapshots (
    snap_id     INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp   TEXT NOT NULL,
    iterations  INTEGER NOT NULL DEFAULT 0,
    pivots      INTEGER NOT NULL DEFAULT 0,
    token_est   INTEGER NOT NULL DEFAULT 0,
    wall_clock  INTEGER NOT NULL DEFAULT 0  -- seconds since session start
);
```

## 7. Integration points

- **Loop engine:** The bridge writes audit_commands entries as cycle records
  (step: "execute") so the deliberate loop's history includes what the AI
  actually ran, not just what it planned.
- **A2A mailbox:** The message bus deposits outbound messages and reads
  inbound ones through the same `deposit_message` / `read_mailbox` functions
  from the a2a_mailbox module.
- **Eyes module:** The viewport holds the latest grid; on each tick the suit
  calls `parse_grid()` and routes the facts to the seated AI.
- **O-Vortex:** Perception facts and decisions pass through the suit's audit
  log on their way to the topic instance.

## 8. Next steps

1. Implement `session.json` loader and audit.db schema init.
2. Write the command wrapper (intercepts subprocess calls, logs to audit.db).
3. Wire the A2A message bus to the mailbox module.
4. Wire the eyes viewport to the parser.
5. Build the loop engine bridge (audit → cycle records).
6. Test: start a mech-suit session, run commands, verify audit trail.
