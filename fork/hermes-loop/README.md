# hermes-loop

Deliberate execution loop for an AI-first Hermes fork.

## Architecture

```
hermes_ext/          ← the production extension (Hermes fork)
  schema.py          ← DB schema and migrations
  goal_phases.py     ← phase lifecycle, cycles, insights, modifications
  tools.py           ← 11 tool handlers for the loop engine
  plan_loader.py     ← YAML/JSON plan file loader
  live_session.py    ← entry point: create, resume, run tools
  embeddings.py      ← embedding provider, vector search, BLOB serialization
  mcp_server.py      ← MCP server: stdio JSON-RPC, all tools as native MCP
  registry.py        ← project registry: map names to DB, vortex, git
  __main__.py        ← python -m hermes_ext --db loop.db
  skills/deliberate-loop/SKILL.md
prototype/           ← archived reference implementation
tests/               ← 358+ tests across 21 files
a2a_mailbox/         ← A2A task envelope handling
eyes/                ← text world engine
ovortex/             ← O-Vortex decision system
```

## Test counts

| File | Tests |
|------|-------|
| test_new_capabilities.py | 48 |
| test_hermes_ext.py | 40 |
| test_loop_engine.py | 24 |
| test_embeddings.py | 23 |
| test_a2a_mailbox.py | 22 |
| test_live_session.py | 21 |
| test_mcp_server.py | 19 |
| test_registry.py | 17 |
| test_full_loop.py | 13 |
| test_auto_recover.py | 13 |
| test_mcp_decisions.py | 17 |
| test_mcp_projects.py | 12 |
| test_ovortex.py | 12 |
| test_continuation.py | 11 |
| test_sub_plans.py | 10 |
| test_self_driven.py | 9 |
| test_wait_barrier.py | 8 |
| test_plan_loader.py | 8 |
| test_eyes.py | 8 |
| test_tool_gaps.py | 7 |
| test_integration.py | 2 |
| **Total** | **358+** |

## hermes_ext modules

| Module | Purpose | Design decisions |
|--------|---------|------------------|
| `hermes_ext/schema.py` | 4 tables: loop_phases, loop_cycles, loop_insights, loop_modifications. Additive migrations (embedding BLOB column). | 1 |
| `hermes_ext/goal_phases.py` | PhaseSpec, PhaseState, CycleRecord, InsightRecord, ModificationRecord, PhasedGoalState, PhaseManager | 2, 3, 4, 5, 6 |
| `hermes_ext/tools.py` | 11 tools: loop_eval, loop_plan, loop_status, loop_pivot, loop_insight, loop_supersede, loop_load_plan, loop_add_phase, loop_skip_phase, loop_gate_check, loop_gate_status | 12 |
| `hermes_ext/plan_loader.py` | Load YAML/JSON plan files into PhaseSpec objects with settings | 8 |
| `hermes_ext/live_session.py` | Entry point: create_session(), resume_session(), LiveSession with shorthands | 15, 16 |
| `hermes_ext/embeddings.py` | EmbeddingProvider protocol, OnnxMiniLMProvider (CPU/ONNX), FallbackProvider (LIKE fallback), cosine_similarity, BLOB serialization | 17 |
| `hermes_ext/mcp_server.py` | MCP server: stdio JSON-RPC, 15 tools (11 loop + note + projects + decisions), resume from DB, vortex integration | 19, 20, 21, 22 |
| `hermes_ext/registry.py` | Project registry: map project names to DB paths, vortex URLs, git repos | 21 |
| `hermes_ext/__main__.py` | Entry point: `python -m hermes_ext --db loop.db` | 19 |
| `hermes_ext/skills/deliberate-loop/SKILL.md` | Skill document for the AI using the loop | 9 |

## MCP server

The MCP server makes all loop tools available as native MCP tools over stdio
JSON-RPC. This IS the Hermes fork — it uses Hermes patterns and is compatible
with the Hermes tool registry. The MCP server makes it usable by any client
without waiting for upstream changes.

```bash
# Start the server
python -m hermes_ext --db /path/to/loop.db

# With a specific goal and ONNX embeddings
python -m hermes_ext --db /path/to/loop.db --goal my-project --onnx /path/to/model.onnx

# With o-vortex decision system
python -m hermes_ext --db /path/to/loop.db --vortex-dir /path/to/vortex/

# With project registry for multi-project support
python -m hermes_ext --db /path/to/loop.db --registry /path/to/registry.json
```

The DB is the identity. One file, one individual, continuous history.
The vortex dir holds the decision system — record, query, get, withdraw decisions. When a
new session connects to an existing DB, it picks up the current phase, cycle
count, and all recorded insights and modifications. Not recovery — continuation.

### Tools exposed

All 11 loop_engine tools plus `loop_note` and `loop_projects`:

| Tool | What it does |
|------|--------------|
| `loop_eval` | Record observations, confidence. Optional `advance` to move to next phase. |
| `loop_plan` | Record next action + reasoning. |
| `loop_status` | Current phase, cycle count, recent history, restart context. |
| `loop_pivot` | Change direction with a reason. |
| `loop_insight` | Record or query insights. Tag filtering, cross-task search. |
| `loop_supersede` | Replace a goal, carrying forward insights. |
| `loop_load_plan` | Load phases from a YAML/JSON file. |
| `loop_add_phase` | Add a phase at any position. |
| `loop_skip_phase` | Skip a phase with a reason. |
| `loop_gate_check` | Run gate commands for the current phase. |
| `loop_gate_status` | Check on long-running gate processes. |
| `loop_note` | Free-form notes. Persists as an insight tagged "note". |
| `loop_projects` | Manage project registry: list, get, add, remove, switch. |

### Notes mode

`loop_note` writes free-form text to yourself. Not an insight, not an eval —
just something worth keeping across restarts. Notes persist in the insight
table tagged "note" and surface in tag queries and recovery briefs.

Notes work as a workflow step: research → notes → execution → read notes →
decide → test → fix → notes → continue. The notes from one phase surface
in the restart context when you enter the next phase.

```json
{"text": "The vortex API changed in v3 — use /query not /ask", "tags": ["api", "vortex"]}
```

### Project registry

Each project is its own identity — its own DB, its own o-vortex, its own
git repo. The registry maps names to resources.

```json
{
  "version": 1,
  "projects": [
    {
      "name": "hermes-loop",
      "db_path": "/data/hermes-loop.db",
      "vortex_url": "http://vortex/hermes",
      "git_repo": "brownjustin88-eng/hall-a2a-quiet-layer",
      "goal_id": "default",
      "tags": ["ai", "loop"]
    }
  ]
}
```

The AI switches between projects with `loop_projects({"action": "switch",
"name": "hermes-loop"})`. The server reconnects to that project's DB and
returns the restart context — continuation, not recovery.

## Capabilities

### Wait barrier (advisory only)

The wait barrier is a check-in, not a cancellation. `wait_timeout` sets the
number of seconds before an advisory fires. When elapsed time exceeds the
timeout, `loop_eval` returns `wait_advisory: true` and a `wait_note` string.
No process is stopped. No phase is ended. No state is changed.

- `wait_renewal=True`: timer resets each cycle. Advisory fires only if a
  single cycle exceeds the timeout.
- `wait_renewal=False`: timer measures from goal start. After the timeout,
  the advisory fires on every subsequent eval. The wait goes on. The AI
  decides what to do.

### Gate runner (non-killing)

Gates run via `subprocess.Popen` with `communicate(timeout)`. When a gate
exceeds its timeout, the process stays alive. The result reports
`still_running: true`, the PID, and a note. The AI decides whether to wait
longer, check output, or move on. Gates never kill a running process.

### Embeddings (vector search)

Insights can be stored with embedding vectors (BLOB column on loop_insights).
When an `embedding_provider` is set on PhaseManager, `record_insight` computes
and stores the embedding. `get_insights` and `get_cross_task_insights` with a
`query` parameter re-rank results by cosine similarity when a provider is
available, falling back to LIKE search otherwise.

Providers: `OnnxMiniLMProvider` (all-MiniLM-L6-v2, ONNX, CPU),
`FallbackProvider` (returns None, triggers LIKE fallback).

### Programmatic entry point (live_session.py)

```python
from hermes_ext.live_session import create_session, resume_session

sess = create_session('my-goal', 'loop.db', phases=[
    {'name': 'research', 'criteria': 'sources found'},
    {'name': 'build', 'criteria': 'code compiles', 'gates': ['make']},
])
result = sess.eval(observations='starting', confidence=0.5)
result = sess.plan(action='read sources', reasoning='need context')
result = sess.gate_check()

# Later, resume from the same DB:
sess = resume_session('my-goal', 'loop.db')
print(sess.recovery_brief())
```

## Design decisions

1. Plan-file loader: YAML/JSON files define phases with settings overrides
2. Phase lifecycle: init, advance, add, skip, pivot
3. Cycle records: eval, plan, result, verdict, insight, ai_agrees
4. Insights: cross-task, supersession chains, tag filtering, cursor pagination
5. Modifications: audit log of all plan changes
6. Recovery: prose continuation context from DB state (not recovery — continuation)
7. AI self-assessment: ai_agrees field, no separate judge enforced
8. Plan loader: PhaseSpec from files with settings merge
9. SKILL.md: AI-facing documentation of all tools
10. Sub-plans: archived in prototype, replaced by flat add/skip in hermes_ext
11. One individual: no parent/child, one continuous history
12. Tool handlers: make_handlers factory, 11 tools in loop_engine toolset
13. Cursor pagination: after_id parameter, next_cursor in response, no server cap
14. Wait barrier: advisory only, never cancels or stops anything
15. Live session: create_session/resume_session entry point
16. Live session shorthands: .eval(), .plan(), .insight(), .pivot(), etc.
17. Embeddings: optional vector search layer, LIKE fallback when no provider
18. Self-trial: gaps found by genuine use, not synthetic testing
19. MCP server: stdio JSON-RPC, DB is identity, resume from existing state
20. Notes mode: free-form persistence via loop_note, tagged "note" in insights
21. Project registry: map project names to DB, vortex, git — each project is its own identity
22. Restart context includes last plan action and recent notes for true continuation
