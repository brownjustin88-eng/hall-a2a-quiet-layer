"""
Tests for the deliberate loop engine.

Tests the full lifecycle: create plan → evaluate → plan → execute →
judge → advance → pivot → restart recovery.
"""

import json
import os
import tempfile
import unittest
from pathlib import Path

# Add parent to path
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from loop_engine.schema import init_db
from loop_engine.manager import LoopManager
from loop_engine.state import PlanFile, PhaseStatus, PlanStatus, Verdict


class TestSchema(unittest.TestCase):
    def test_init_db_creates_tables(self):
        with tempfile.NamedTemporaryFile(suffix=".db", delete=False) as f:
            db_path = f.name
        try:
            conn = init_db(db_path)
            tables = [r[0] for r in conn.execute(
                "SELECT name FROM sqlite_master WHERE type='table' ORDER BY name"
            ).fetchall()]
            self.assertIn("loop_plans", tables)
            self.assertIn("loop_phases", tables)
            self.assertIn("loop_cycles", tables)
            self.assertIn("loop_verdicts", tables)
            self.assertIn("loop_modifications", tables)
            conn.close()
        finally:
            os.unlink(db_path)

    def test_init_db_idempotent(self):
        with tempfile.NamedTemporaryFile(suffix=".db", delete=False) as f:
            db_path = f.name
        try:
            conn1 = init_db(db_path)
            conn1.close()
            conn2 = init_db(db_path)
            version = conn2.execute(
                "SELECT version FROM loop_schema_version"
            ).fetchone()["version"]
            self.assertEqual(version, 1)
            conn2.close()
        finally:
            os.unlink(db_path)


class TestPlanFile(unittest.TestCase):
    def test_round_trip(self):
        pf = PlanFile(
            goal="build the thing",
            phases=[
                {
                    "name": "design",
                    "goal": "decide the shape",
                    "pass_criteria": ["schema defined", "routes chosen"],
                    "gates": ["python -m pytest tests/ -x"],
                },
                {
                    "name": "implement",
                    "goal": "write the code",
                    "pass_criteria": ["endpoint works"],
                    "gates": [],
                },
            ],
        )
        yaml_text = pf.to_yaml()
        parsed = PlanFile.from_yaml(yaml_text)
        self.assertEqual(parsed.goal, "build the thing")
        self.assertEqual(len(parsed.phases), 2)
        self.assertEqual(parsed.phases[0]["name"], "design")
        self.assertEqual(parsed.phases[0]["pass_criteria"], ["schema defined", "routes chosen"])
        self.assertEqual(parsed.phases[0]["gates"], ["python -m pytest tests/ -x"])
        self.assertEqual(parsed.phases[1]["name"], "implement")


class TestLoopManager(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()
        self.mgr = LoopManager(self.db_path)

    def tearDown(self):
        self.mgr.close()
        os.unlink(self.db_path)

    def _create_test_plan(self):
        return self.mgr.create_plan(
            goal="build an API endpoint",
            phases=[
                {
                    "name": "design",
                    "goal": "decide the route shape",
                    "pass_criteria": ["route chosen", "schema defined"],
                },
                {
                    "name": "implement",
                    "goal": "write the code",
                    "pass_criteria": ["endpoint works", "tests pass"],
                    "gates": ["echo 'gate check'"],
                },
                {
                    "name": "review",
                    "goal": "self-review",
                    "pass_criteria": ["no issues found"],
                },
            ],
        )

    def test_create_plan(self):
        state = self._create_test_plan()
        self.assertEqual(state.goal, "build an API endpoint")
        self.assertEqual(len(state.phases), 3)
        self.assertEqual(state.phases[0].status, PhaseStatus.ACTIVE)
        self.assertEqual(state.phases[1].status, PhaseStatus.PENDING)
        self.assertEqual(state.phases[2].status, PhaseStatus.PENDING)
        self.assertIsNotNone(state.current_phase)
        self.assertEqual(state.current_phase.name, "design")

    def test_eval(self):
        state = self._create_test_plan()
        result = self.mgr.eval(
            state.plan_id,
            "I see existing routes under /api/v1/",
            blockers=["need to check auth middleware"],
            confidence=0.7,
        )
        self.assertTrue(result["recorded"])
        self.assertEqual(result["phase"], "design")
        self.assertEqual(result["blockers"], ["need to check auth middleware"])

    def test_plan_step(self):
        state = self._create_test_plan()
        result = self.mgr.plan(
            state.plan_id,
            "Add POST /api/v1/items with ItemCreate schema",
            "Follows existing patterns in the codebase",
            success_criterion="Route responds with 201 on valid input",
        )
        self.assertTrue(result["recorded"])
        self.assertEqual(result["planned_action"], "Add POST /api/v1/items with ItemCreate schema")

    def test_status(self):
        state = self._create_test_plan()
        result = self.mgr.status(state.plan_id)
        self.assertEqual(result["goal"], "build an API endpoint")
        self.assertEqual(result["phase_count"], 3)
        self.assertEqual(result["phases_passed"], 0)
        self.assertIsNotNone(result["current_phase"])
        self.assertEqual(result["current_phase"]["name"], "design")

    def test_status_all_plans(self):
        self._create_test_plan()
        result = self.mgr.status()
        self.assertEqual(len(result["active_plans"]), 1)

    def test_pivot(self):
        state = self._create_test_plan()
        result = self.mgr.pivot(
            state.plan_id,
            "REST doesn't fit this use case",
            new_approach="Use GraphQL instead",
        )
        self.assertTrue(result["pivoted"])
        self.assertEqual(result["pivot_count"], 1)
        self.assertIn("No cap", result["message"])

        # Pivot again
        result2 = self.mgr.pivot(state.plan_id, "GraphQL too complex")
        self.assertEqual(result2["pivot_count"], 2)

    def test_advance_phase(self):
        state = self._create_test_plan()
        result = self.mgr.record_verdict(
            state.plan_id, "advance",
            "Route chosen as POST /api/v1/items, schema defined",
        )
        self.assertEqual(result["verdict"], "advance")
        self.assertTrue(result["advanced"])
        self.assertEqual(result["from_phase"], "design")
        self.assertEqual(result["to_phase"], "implement")

    def test_full_plan_completion(self):
        state = self._create_test_plan()

        # Phase 1: design → advance
        self.mgr.record_verdict(state.plan_id, "advance", "design done")

        # Phase 2: implement → advance
        self.mgr.record_verdict(state.plan_id, "advance", "implementation done")

        # Phase 3: review → advance (completes the plan)
        result = self.mgr.record_verdict(state.plan_id, "advance", "review done")
        self.assertTrue(result.get("plan_completed"))

        # Check plan status
        status = self.mgr.status(state.plan_id)
        self.assertEqual(status["status"], "completed")

    def test_continue_verdict(self):
        state = self._create_test_plan()
        result = self.mgr.record_verdict(
            state.plan_id, "continue",
            "Route chosen but schema not yet defined",
        )
        self.assertEqual(result["verdict"], "continue")
        self.assertEqual(result["next_iteration"], 1)

    def test_blocked_verdict(self):
        state = self._create_test_plan()
        result = self.mgr.record_verdict(
            state.plan_id, "blocked",
            "Need auth middleware docs that aren't available",
        )
        self.assertTrue(result["blocked"])

    def test_gates(self):
        state = self._create_test_plan()
        # Advance to phase 2 (which has gates)
        self.mgr.record_verdict(state.plan_id, "advance", "design done")
        result = self.mgr.run_gates(state.plan_id)
        self.assertTrue(result["all_passed"])
        self.assertEqual(len(result["gates"]), 1)
        self.assertTrue(result["gates"][0]["passed"])

    def test_history(self):
        state = self._create_test_plan()
        self.mgr.eval(state.plan_id, "observation 1")
        self.mgr.plan(state.plan_id, "action 1", "because")
        self.mgr.eval(state.plan_id, "observation 2")

        history = self.mgr.history(state.plan_id)
        self.assertEqual(len(history), 3)

    def test_restart_context(self):
        state = self._create_test_plan()
        self.mgr.eval(state.plan_id, "I see the codebase structure")
        self.mgr.plan(state.plan_id, "Add POST route", "follows patterns")
        self.mgr.record_verdict(state.plan_id, "continue", "schema not done yet")

        context = self.mgr.restart_context(state.plan_id)
        self.assertIn("RESTART RECOVERY", context)
        self.assertIn("design", context)
        self.assertIn("build an API endpoint", context)

    def test_restart_recovery_cold(self):
        """Simulate a restart: create a new manager from the same db."""
        state = self._create_test_plan()
        self.mgr.eval(state.plan_id, "observation before crash")
        self.mgr.record_verdict(state.plan_id, "advance", "design done")
        self.mgr.eval(state.plan_id, "started implementing")

        # "Crash" — close and reopen
        plan_id = state.plan_id
        self.mgr.close()
        self.mgr = LoopManager(self.db_path)

        # Recovery — read state cold
        status = self.mgr.status(plan_id)
        self.assertEqual(status["current_phase"]["name"], "implement")
        self.assertEqual(status["phases_passed"], 1)

        context = self.mgr.restart_context(plan_id)
        self.assertIn("implement", context)
        self.assertIn("RESTART RECOVERY", context)

    def test_add_phase(self):
        state = self._create_test_plan()
        result = self.mgr.add_phase(
            state.plan_id, "document", "write API docs",
            pass_criteria=["docs exist"],
            reason="realized we need docs",
        )
        self.assertTrue(result["added"])
        status = self.mgr.status(state.plan_id)
        self.assertEqual(status["phase_count"], 4)

    def test_skip_phase(self):
        state = self._create_test_plan()
        self.mgr.record_verdict(state.plan_id, "advance", "design done")
        # Skip implement, go to review
        phase = self.mgr._current_phase(state.plan_id)
        self.mgr.skip_phase(state.plan_id, phase.phase_id, "already implemented")

    def test_pause_resume(self):
        state = self._create_test_plan()
        self.mgr.pause_plan(state.plan_id)
        status = self.mgr.status(state.plan_id)
        self.assertEqual(status["status"], "paused")

        self.mgr.resume_plan(state.plan_id)
        status = self.mgr.status(state.plan_id)
        self.assertEqual(status["status"], "active")

    def test_plan_from_yaml(self):
        yaml_content = """goal: test the yaml parser

phases:
  - name: parse
    goal: parse the input
    pass_criteria:
      - parser handles valid input
      - parser rejects invalid input
    gates:
      - echo ok
  - name: validate
    goal: validate the output
    pass_criteria:
      - output matches expected
"""
        with tempfile.NamedTemporaryFile(mode="w", suffix=".yaml", delete=False) as f:
            f.write(yaml_content)
            yaml_path = f.name

        try:
            state = self.mgr.create_plan_from_file(yaml_path)
            self.assertEqual(state.goal, "test the yaml parser")
            self.assertEqual(len(state.phases), 2)
            self.assertEqual(state.phases[0].name, "parse")
            self.assertEqual(state.phases[0].gates, ["echo ok"])
        finally:
            os.unlink(yaml_path)

    def test_verdict_with_disagreement(self):
        state = self._create_test_plan()
        result = self.mgr.record_verdict(
            state.plan_id, "continue",
            "Judge thinks design is incomplete",
            ai_agrees=False,
            ai_disagreement="The route and schema are defined. The judge may have missed the schema file I created.",
        )
        self.assertEqual(result["verdict"], "continue")

        verdicts = self.mgr.verdicts(state.plan_id)
        self.assertEqual(len(verdicts), 1)
        self.assertFalse(verdicts[0]["ai_agrees"])
        self.assertIn("judge may have missed", verdicts[0]["ai_disagreement"])


class TestMultiplePlans(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()
        self.mgr = LoopManager(self.db_path)

    def tearDown(self):
        self.mgr.close()
        os.unlink(self.db_path)

    def test_multiple_active_plans(self):
        plan1 = self.mgr.create_plan("plan A", [{"name": "p1", "goal": "g1", "pass_criteria": ["c1"]}])
        plan2 = self.mgr.create_plan("plan B", [{"name": "p2", "goal": "g2", "pass_criteria": ["c2"]}])
        status = self.mgr.status()
        self.assertEqual(len(status["active_plans"]), 2)

    def test_plans_are_independent(self):
        plan1 = self.mgr.create_plan("plan A", [
            {"name": "a1", "goal": "g1", "pass_criteria": ["c1"]},
            {"name": "a2", "goal": "g2", "pass_criteria": ["c2"]},
        ])
        plan2 = self.mgr.create_plan("plan B", [
            {"name": "b1", "goal": "g3", "pass_criteria": ["c3"]},
        ])

        # Advance plan1
        self.mgr.record_verdict(plan1.plan_id, "advance", "phase 1 done")

        # plan2 should be unaffected
        status2 = self.mgr.status(plan2.plan_id)
        self.assertEqual(status2["current_phase"]["name"], "b1")
        self.assertEqual(status2["phases_passed"], 0)


if __name__ == "__main__":
    unittest.main()
