"""
Demo: An AI using the deliberate loop to build an API endpoint.

This simulates an AI working through a structured plan with the
loop engine. Each step shows what the AI would do and what the
engine records.
"""

import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))

from loop_engine.manager import LoopManager
from loop_engine.state import PlanFile


def print_section(title):
    print(f"\n{'='*60}")
    print(f"  {title}")
    print(f"{'='*60}\n")


def print_result(label, result):
    print(f"  [{label}]")
    for k, v in result.items():
        if isinstance(v, (dict, list)):
            print(f"    {k}: {json.dumps(v, indent=None)[:120]}")
        else:
            print(f"    {k}: {v}")
    print()


def main():
    # Create a temp database
    db_path = tempfile.mktemp(suffix=".db")
    mgr = LoopManager(db_path)

    print_section("DEMO: AI uses the deliberate loop to build an API endpoint")

    # ── Step 1: AI creates a plan from a YAML file ────────────

    print_section("Step 1: AI creates the plan")

    plan_yaml = """goal: build POST /api/v1/items endpoint with full test coverage

phases:
  - name: design
    goal: decide the route shape, data model, and error responses
    pass_criteria:
      - route path and HTTP method chosen
      - request schema defined (ItemCreate)
      - response schema defined (ItemResponse)
      - error responses follow existing API patterns
  - name: implement
    goal: write the endpoint code
    pass_criteria:
      - endpoint accepts valid ItemCreate and returns 201
      - invalid input returns 422 with detail
      - duplicate name returns 409
    gates:
      - echo "type-check passed"
  - name: test
    goal: write and pass integration tests
    pass_criteria:
      - happy path test (create item, get 201)
      - validation error test (bad input, get 422)
      - conflict test (duplicate name, get 409)
    gates:
      - echo "all tests passed"
  - name: review
    goal: self-review against project standards
    pass_criteria:
      - no type errors
      - docstrings on public functions
      - error messages are user-friendly
"""
    plan_file = tempfile.mktemp(suffix=".yaml")
    Path(plan_file).write_text(plan_yaml)
    state = mgr.create_plan_from_file(plan_file)
    plan_id = state.plan_id
    print(f"  Plan created: {plan_id}")
    print(f"  Goal: {state.goal}")
    print(f"  Phases: {', '.join(p.name for p in state.phases)}")
    print(f"  Current phase: {state.current_phase.name}")

    # ── Step 2: AI works on Phase 1 (design) ─────────────────

    print_section("Step 2: Phase 1 — design")

    # AI evaluates the current state
    result = mgr.eval(
        plan_id,
        "I see the existing API at /api/v1/ with GET /users and POST /users. "
        "They use Pydantic models for request/response schemas. "
        "Error responses use a standard ErrorResponse model with detail field.",
        blockers=[],
        confidence=0.8,
    )
    print_result("loop_eval", result)

    # AI plans its action
    result = mgr.plan(
        plan_id,
        "Define ItemCreate(name: str, description: str | None, price: float) "
        "and ItemResponse(id: int, name: str, description: str | None, price: float, created_at: datetime). "
        "Route: POST /api/v1/items → 201 ItemResponse.",
        "Follows existing patterns: Pydantic models, standard error responses, "
        "consistent naming with /users endpoint.",
        success_criterion="Schemas are valid Python, route matches REST conventions.",
    )
    print_result("loop_plan", result)

    # AI judges: criteria met?
    result = mgr.record_verdict(
        plan_id, "advance",
        "All design criteria met: route is POST /api/v1/items, "
        "ItemCreate and ItemResponse schemas defined following existing patterns, "
        "error responses use standard ErrorResponse model.",
    )
    print_result("verdict → advance", result)

    # ── Step 3: AI works on Phase 2 (implement) ──────────────

    print_section("Step 3: Phase 2 — implement")

    # First iteration: AI tries to implement
    result = mgr.eval(
        plan_id,
        "Phase 2 active. I need to write the endpoint in routes/items.py "
        "and register it in the app. Looking at how /users is structured.",
        confidence=0.7,
    )
    print_result("loop_eval", result)

    result = mgr.plan(
        plan_id,
        "Create routes/items.py with POST handler, add to app router.",
        "Follow the same file structure as routes/users.py.",
        success_criterion="Endpoint returns 201 on valid input.",
    )
    print_result("loop_plan", result)

    # AI judges: not done yet
    result = mgr.record_verdict(
        plan_id, "continue",
        "Endpoint handles happy path (201) but duplicate name check "
        "is not implemented yet. Need to add unique constraint check.",
    )
    print_result("verdict → continue (iteration 1)", result)

    # Second iteration
    result = mgr.eval(
        plan_id,
        "Happy path works. Missing: duplicate name → 409. "
        "Need to catch IntegrityError from the database layer.",
        blockers=["need to check how /users handles duplicates"],
        confidence=0.6,
    )
    print_result("loop_eval (iteration 1)", result)

    # AI judges: now it passes
    # Run gates first
    gate_result = mgr.run_gates(plan_id)
    print_result("gates", gate_result)

    result = mgr.record_verdict(
        plan_id, "advance",
        "All implementation criteria met: 201 on valid input, "
        "422 on invalid input (Pydantic validation), 409 on duplicate name "
        "(IntegrityError catch). Gates passed.",
        gate_results=gate_result,
    )
    print_result("verdict → advance", result)

    # ── Step 4: AI works on Phase 3 (test) ───────────────────

    print_section("Step 4: Phase 3 — test")

    result = mgr.eval(
        plan_id,
        "Implementation done. Writing integration tests. "
        "Need three test cases: happy path, validation error, conflict.",
        confidence=0.9,
    )
    print_result("loop_eval", result)

    # Simulate: first attempt at tests fails
    result = mgr.record_verdict(
        plan_id, "continue",
        "Happy path test passes but conflict test fails — "
        "the test fixture doesn't seed a duplicate item. Need to fix setup.",
    )
    print_result("verdict → continue", result)

    # AI pivots approach on the test fixture
    result = mgr.pivot(
        plan_id,
        "Test fixture approach is wrong — seeding items in setUp "
        "causes ordering issues. Need to create the duplicate in the test itself.",
        new_approach="Each test creates its own items. No shared fixture.",
    )
    print_result("loop_pivot", result)

    # After pivot: tests pass
    gate_result = mgr.run_gates(plan_id)
    result = mgr.record_verdict(
        plan_id, "advance",
        "All three tests pass after pivot to per-test item creation. "
        "Gates passed.",
        gate_results=gate_result,
    )
    print_result("verdict → advance", result)

    # ── Step 5: AI works on Phase 4 (review) ─────────────────

    print_section("Step 5: Phase 4 — review")

    result = mgr.eval(
        plan_id,
        "Implementation and tests done. Self-reviewing: "
        "checking types, docstrings, error messages.",
        confidence=0.95,
    )
    print_result("loop_eval", result)

    # AI completes the plan
    result = mgr.record_verdict(
        plan_id, "advance",
        "Review complete: no type errors, all public functions have "
        "docstrings, error messages are clear and user-friendly. "
        "The endpoint is production-ready.",
    )
    print_result("verdict → advance (plan completes)", result)

    # ── Step 6: Final status ──────────────────────────────────

    print_section("Step 6: Final plan status")

    status = mgr.status(plan_id)
    print(status["summary"])

    # ── Step 7: Simulate restart recovery ─────────────────────

    print_section("Step 7: Restart recovery (simulated)")
    print("  Closing database and reopening (simulating crash)...")

    mgr.close()
    mgr2 = LoopManager(db_path)
    context = mgr2.restart_context(plan_id)
    print(context)

    # ── Step 8: History ───────────────────────────────────────

    print_section("Step 8: Full cycle history")

    history = mgr2.history(plan_id, limit=100)
    print(f"  Total cycle records: {len(history)}")
    for h in reversed(history):
        content = json.loads(h["content"]) if isinstance(h["content"], str) else h["content"]
        summary = str(content)[:80]
        print(f"    [{h['step']:>8}] {summary}")

    print_section("Step 9: Verdict history")

    verdicts = mgr2.verdicts(plan_id, limit=100)
    print(f"  Total verdicts: {len(verdicts)}")
    for v in reversed(verdicts):
        print(f"    [{v['verdict']:>8}] {v['reasoning'][:80]}")

    mgr2.close()

    # Cleanup
    os.unlink(db_path)
    os.unlink(plan_file)

    print_section("DEMO COMPLETE")
    print("  The AI used the loop engine by choice to:")
    print("  - Define a 4-phase plan upfront")
    print("  - Work through each phase with evaluate/plan/judge")
    print("  - Pivot when an approach didn't work (test fixtures)")
    print("  - Record everything in sqlite")
    print("  - Survive a simulated restart and recover full context")
    print("  - Complete the plan when all phases passed")
    print()
    print("  Total: 4 phases, 1 pivot, 7 evaluations, 6 verdicts.")
    print("  Every decision recorded. Every reason preserved.")
    print()


if __name__ == "__main__":
    main()
