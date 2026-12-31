"""
Demo: AI researching a question, pivoting when approaches fail,
disagreeing with the judge, and recovering from a restart.

This shows the harder cases: pivots, disagreements, and restart recovery
mid-task.
"""

import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))

from loop_engine.manager import LoopManager


def p(title):
    print(f"\n{'─'*50}")
    print(f"  {title}")
    print(f"{'─'*50}\n")


def show(label, result):
    print(f"  {label}:")
    for k, v in result.items():
        val = json.dumps(v, indent=None)[:100] if isinstance(v, (dict, list)) else str(v)[:100]
        print(f"    {k}: {val}")
    print()


def main():
    db_path = tempfile.mktemp(suffix=".db")
    mgr = LoopManager(db_path)

    p("DEMO: Research task with pivots, disagreements, and restart recovery")

    # Create plan
    state = mgr.create_plan(
        goal="determine why the batch processor drops messages under load",
        phases=[
            {
                "name": "reproduce",
                "goal": "reliably reproduce the message drop",
                "pass_criteria": [
                    "can trigger the drop on demand",
                    "know the load threshold where it starts",
                ],
            },
            {
                "name": "root-cause",
                "goal": "identify the exact cause of the drop",
                "pass_criteria": [
                    "specific code path identified",
                    "theory tested and confirmed",
                ],
            },
            {
                "name": "fix",
                "goal": "implement and verify the fix",
                "pass_criteria": [
                    "fix applied",
                    "batch processor handles previous failure load",
                    "no regression in normal throughput",
                ],
                "gates": ["echo 'load test passed'"],
            },
        ],
    )
    plan_id = state.plan_id
    print(f"  Plan: {state.goal}")
    print(f"  Phases: {', '.join(p_.name for p_ in state.phases)}")

    # ── Phase 1: reproduce ─────────────────────────────────────

    p("Phase 1: reproduce — iteration 0")

    mgr.eval(plan_id, "Looking at logs. See intermittent drops but no pattern yet.", confidence=0.3)
    mgr.plan(plan_id, "Run load test at 100, 500, 1000 msg/sec", "need to find the threshold")

    mgr.record_verdict(plan_id, "continue",
        "Drops appear at 500 msg/sec but not consistently. "
        "Need more runs to confirm.")

    p("Phase 1: reproduce — iteration 1")

    mgr.eval(plan_id, "Ran 10 trials at 500 msg/sec. Drops in 7/10. "
             "At 1000 msg/sec drops in 10/10. Threshold is ~500.",
             confidence=0.7)

    mgr.record_verdict(plan_id, "advance",
        "Reproduction criteria met: can trigger at 500+ msg/sec, "
        "threshold identified as ~500 msg/sec.")
    print("  → Phase 1 passed, advancing to root-cause")

    # ── Phase 2: root-cause ────────────────────────────────────

    p("Phase 2: root-cause — iteration 0 (wrong theory)")

    mgr.eval(plan_id, "Hypothesis: the queue is unbounded and OOMs. "
             "Checking memory usage during load test.",
             confidence=0.5)
    mgr.plan(plan_id, "Monitor RSS during 1000 msg/sec test",
             "if memory spikes, queue overflow is the cause")

    mgr.record_verdict(plan_id, "continue",
        "Memory stays flat at 200MB during the test. "
        "Queue overflow theory is wrong.")

    p("Phase 2: root-cause — PIVOT #1")

    result = mgr.pivot(plan_id,
        "Queue overflow theory disproved — memory is stable. "
        "The drops must be in the processing path, not the queue.",
        new_approach="Add per-message tracing to find where messages "
                     "are lost between intake and output.")
    show("pivot", result)

    p("Phase 2: root-cause — iteration 0 after pivot (better theory)")

    mgr.eval(plan_id, "Added tracing. Found: messages are ACKed from the queue "
             "but the worker thread pool silently drops tasks when all 8 threads "
             "are busy. ThreadPoolExecutor.submit raises no error — it just "
             "doesn't execute if the caller doesn't check the future.",
             confidence=0.85)

    # Judge says continue, but the AI disagrees
    result = mgr.record_verdict(plan_id, "continue",
        "Found the thread pool drops but haven't confirmed it's the only cause. "
        "Could be other drop points.",
        ai_agrees=False,
        ai_disagreement="The thread pool silent-drop IS the root cause. "
            "Tracing shows 100% of dropped messages correlate with full thread pool. "
            "No other drop point found in 10 trials. The judge is being overly cautious. "
            "I'll add one more confirmation test but I believe this is it.")
    show("verdict (AI disagrees)", result)

    p("Phase 2: root-cause — iteration 1 (confirmation)")

    mgr.eval(plan_id, "Confirmation: set thread pool to 16 workers. "
             "Zero drops at 1000 msg/sec across 10 trials. "
             "Root cause confirmed: ThreadPoolExecutor with max_workers=8 "
             "silently drops submit() when all threads are busy and the "
             "internal queue is full.",
             confidence=0.95)

    mgr.record_verdict(plan_id, "advance",
        "Root cause confirmed: ThreadPoolExecutor drops tasks silently when full. "
        "Doubling workers eliminates drops. Code path: batch_processor.py:147 "
        "submit() call with no future check.")
    print("  → Phase 2 passed, advancing to fix")

    # ── Simulate restart mid-phase-3 ───────────────────────────

    p("Phase 3: fix — iteration 0 (then CRASH)")

    mgr.eval(plan_id, "Starting fix. Plan: replace bare submit() with "
             "a bounded queue that blocks instead of dropping.",
             confidence=0.9)
    mgr.plan(plan_id, "Use BoundedSemaphore + submit pattern",
             "blocks callers when pool is full instead of dropping",
             success_criterion="zero drops at 1000 msg/sec, throughput within 5%")

    print("  *** SIMULATED CRASH ***")
    mgr.close()

    p("RESTART RECOVERY")

    mgr2 = LoopManager(db_path)
    context = mgr2.restart_context(plan_id)
    print(context)

    p("Phase 3: fix — continuing after restart")

    mgr2.eval(plan_id, "Recovered from restart. I was implementing the "
              "BoundedSemaphore pattern. Let me check if the fix was written.",
              confidence=0.8)

    gate_result = mgr2.run_gates(plan_id)
    show("gates", gate_result)

    mgr2.record_verdict(plan_id, "advance",
        "Fix applied: BoundedSemaphore(16) wrapping submit(). "
        "Load test at 1000 msg/sec: zero drops, throughput 97% of baseline. "
        "All criteria met. Gates passed.",
        gate_results=gate_result)

    p("PLAN COMPLETE")

    status = mgr2.status(plan_id)
    print(status["summary"])

    print(f"\n  Stats:")
    print(f"    Phases: {status['phase_count']}")
    print(f"    Passed: {status['phases_passed']}")
    print(f"    Total iterations: {status['total_iterations']}")

    verdicts = mgr2.verdicts(plan_id, limit=100)
    pivots = sum(1 for v in verdicts if v["verdict"] == "pivot")
    disagreements = sum(1 for v in verdicts if v.get("ai_agrees") is False)
    print(f"    Verdicts: {len(verdicts)}")
    print(f"    Pivots: {pivots}")
    print(f"    AI disagreements: {disagreements}")
    print()

    mgr2.close()
    os.unlink(db_path)

    p("DEMO COMPLETE")
    print("  This demo showed:")
    print("  - A research task with a wrong initial theory")
    print("  - A pivot when the theory was disproved")
    print("  - The AI disagreeing with the judge (and being right)")
    print("  - A crash mid-phase with full recovery from sqlite")
    print("  - Gates running before advance verdicts")
    print("  - The complete audit trail of decisions and reasoning")
    print()


if __name__ == "__main__":
    main()
