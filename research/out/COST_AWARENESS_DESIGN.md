# Cost Awareness Design for the Loop Engine

Date: 2026-10-26
Branch: claude/grok-bot-access-probe-uq1zhw
Governing principle: this is to help AI and not hinder them, so all
decisions should be made in such a way.

## 1. What cost awareness means here

The loop engine already tracks iterations, pivots, and cycle records in
sqlite. Cost awareness adds visibility — the AI can see at any time how
many cycles it has spent per phase and per plan, and make informed choices
about continuing, pivoting, or stopping. There are no hard caps. The AI
decides; the judge advises.

## 2. What is tracked

| Metric | Scope | Source |
|---|---|---|
| Iteration count | per phase | `loop_phases.iteration` |
| Pivot count | per phase | `loop_phases.pivot_count` |
| Cycle record count | per phase | `COUNT(*)` on `loop_cycles` |
| Approximate token usage | per cycle | new column `approx_tokens` on `loop_cycles` |
| Wall-clock time | per phase | `updated_at - created_at` on `loop_phases` |

### Token tracking

Each cycle record gains an optional `approx_tokens` integer column. The AI
(or the Hermes gateway) fills it with an estimate after each tool call. It
does not need to be exact — order-of-magnitude is enough for the AI to spot
runaway consumption. If unknown, it stays NULL and is excluded from rollups.

## 3. Rollups in loop_status

`loop_status` already returns per-phase and plan-level data. Cost awareness
extends the response:

```json
{
  "current_phase": {
    "name": "implement",
    "iteration": 14,
    "pivot_count": 2,
    "approx_tokens_used": 28000,
    "cost_signal": "yellow"
  },
  "plan_totals": {
    "total_iterations": 22,
    "total_pivots": 3,
    "total_approx_tokens": 45000,
    "phases_passed": 1,
    "phases_remaining": 2
  }
}
```

## 4. Warning thresholds (advisory, never enforced)

| Signal | Iterations per phase | Meaning |
|---|---|---|
| green | 0–9 | Normal operation |
| yellow | 10–24 | Worth checking: am I making progress? |
| orange | 25–49 | High cost: consider pivoting or simplifying |
| red | 50+ | Very high cost: strong signal to reassess |

These thresholds appear in `cost_signal` inside `loop_status`. They are
suggestions, not limits. The AI can ignore them. The judge may reference
them in its advisory verdict ("iteration count is orange — consider whether
the current approach is converging"), but the AI has final say.

## 5. What this does NOT do

- **No automatic cutoff.** The AI sees the data and decides. A red signal
  does not stop the loop; it informs the AI.
- **No token budgets.** Thresholds are unknown and vary by task. The AI
  uses the rollup data to calibrate its own judgment.
- **No billing integration.** Token counts are approximate local estimates,
  not API billing records.
- **No cross-plan comparison.** Each plan's cost is self-contained. A seat
  that wants to compare across plans reads multiple statuses.

## 6. How the AI experiences it

The AI calls `loop_status` and sees the cost rollup alongside the phase
progress. If it notices high iteration counts or token usage, it can:

1. **Continue** — the cost is justified by the task complexity.
2. **Pivot** — try a different approach that might converge faster.
3. **Simplify** — reduce the phase scope.
4. **Stop** — mark the phase as blocked and explain why.

The loop engine provides the data. The AI provides the judgment.

## 7. Schema change

One new column on `loop_cycles`:

```sql
ALTER TABLE loop_cycles ADD COLUMN approx_tokens INTEGER;
```

The `init_db()` function adds this column if missing (idempotent migration).
No other schema changes needed — iteration and pivot counts already exist.
