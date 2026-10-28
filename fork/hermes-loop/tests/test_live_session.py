"""Tests for live_session.py entry point."""

import json
import os
import tempfile
import unittest

from hermes_ext.live_session import create_session, resume_session, LiveSession
from hermes_ext.goal_phases import PhaseSpec


class TestCreateSession(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()

    def tearDown(self):
        if os.path.exists(self.db_path):
            os.unlink(self.db_path)

    def test_create_with_dict_phases(self):
        s = create_session("g1", db_path=self.db_path, phases=[
            {"name": "design", "criteria": "done"},
            {"name": "build"},
        ])
        self.assertEqual(s.goal_id, "g1")
        self.assertEqual(s.current_phase, "design")
        self.assertEqual(len(s.tools), 10)
        s.close()

    def test_create_with_string_phases(self):
        s = create_session("g1", db_path=self.db_path,
                           phases=["design", "build", "test"])
        self.assertEqual(s.current_phase, "design")
        s.close()

    def test_create_with_phasespec_objects(self):
        s = create_session("g1", db_path=self.db_path, phases=[
            PhaseSpec("a"), PhaseSpec("b", "criteria b"),
        ])
        self.assertEqual(s.current_phase, "a")
        s.close()

    def test_create_default_single_phase(self):
        s = create_session("g1", db_path=self.db_path)
        self.assertEqual(s.current_phase, "main")
        s.close()

    def test_create_with_settings(self):
        s = create_session("g1", db_path=self.db_path,
                           phases=["work"],
                           settings={"checkin_interval": 5, "wait_timeout": 300})
        self.assertEqual(s.state.checkin_interval, 5)
        self.assertEqual(s.state.wait_timeout, 300)
        s.close()

    def test_create_with_plan_file(self):
        plan = {"goal": "test", "phases": [{"name": "a"}, {"name": "b"}]}
        plan_path = self.db_path + ".json"
        with open(plan_path, "w") as f:
            json.dump(plan, f)
        s = create_session("g1", db_path=self.db_path, plan_path=plan_path)
        self.assertEqual(s.current_phase, "a")
        s.close()
        os.unlink(plan_path)


class TestSessionShorthands(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()
        self.s = create_session("g1", db_path=self.db_path, phases=[
            {"name": "design", "criteria": "schema done"},
            {"name": "build", "criteria": "code works", "gates": ["true"]},
            {"name": "test", "criteria": "tests pass"},
        ])

    def tearDown(self):
        self.s.close()
        os.unlink(self.db_path)

    def test_eval_shorthand(self):
        r = self.s.eval("looking good", confidence=0.8)
        self.assertTrue(r["recorded"])
        self.assertEqual(self.s.cycle_count, 1)

    def test_plan_shorthand(self):
        r = self.s.plan("write schema", "it's the foundation")
        self.assertTrue(r["recorded"])

    def test_insight_shorthand(self):
        r = self.s.insight("always validate inputs")
        self.assertTrue(r["recorded"])

    def test_insight_query_shorthand(self):
        self.s.insight("always validate inputs")
        r = self.s.insight(query="validate")
        self.assertEqual(len(r["this_task"]), 1)

    def test_pivot_shorthand(self):
        r = self.s.pivot("wrong approach")
        self.assertTrue(r["pivoted"])

    def test_add_phase_shorthand(self):
        r = self.s.add_phase("review", "code reviewed")
        self.assertTrue(r["added"])

    def test_skip_phase_shorthand(self):
        r = self.s.skip_phase("not needed")
        self.assertTrue(r["skipped"])

    def test_gate_check_shorthand(self):
        self.s.state.current_phase_index = 1  # build phase with gates
        r = self.s.gate_check()
        self.assertTrue(r["all_passed"])

    def test_status_shorthand(self):
        r = self.s.status()
        self.assertIn("current_phase", r)
        self.assertIn("restart_context", r)

    def test_recovery_brief(self):
        self.s.eval("starting")
        brief = self.s.recovery_brief()
        self.assertIn("design", brief)

    def test_run_unknown_tool(self):
        r = self.s.run_tool("nonexistent", {})
        self.assertIn("error", r)


class TestResumeSession(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()

    def tearDown(self):
        os.unlink(self.db_path)

    def test_resume_recovers_state(self):
        s1 = create_session("g1", db_path=self.db_path, phases=[
            {"name": "a", "criteria": "done a"},
            {"name": "b", "criteria": "done b"},
            {"name": "c", "criteria": "done c"},
        ])
        s1.eval("first eval", confidence=0.5)
        s1.eval("second eval", confidence=0.7)
        s1.insight("learned something")
        s1.pm.advance_phase("g1", s1.state)
        s1.close()

        s2 = resume_session("g1", db_path=self.db_path)
        self.assertEqual(s2.current_phase, "b")
        self.assertEqual(s2.cycle_count, 2)
        brief = s2.recovery_brief()
        self.assertIn("Phase 2 of 3", brief)
        self.assertIn("second eval", brief)
        self.assertIn("1 insight(s)", brief)
        self.assertIn("Completed: a", brief)
        s2.close()

    def test_resume_nonexistent_goal_raises(self):
        create_session("g1", db_path=self.db_path).close()
        with self.assertRaises(ValueError):
            resume_session("nonexistent", db_path=self.db_path)

    def test_resume_preserves_pivot_count(self):
        s1 = create_session("g1", db_path=self.db_path, phases=["a", "b"])
        s1.pivot("try again")
        s1.pivot("and again")
        s1.close()

        s2 = resume_session("g1", db_path=self.db_path)
        self.assertEqual(s2.state.pivot_count, 2)
        s2.close()


class TestFullWorkflowTrial(unittest.TestCase):
    """Simulate a real AI workflow using the session API."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.db_path = self.tmp.name
        self.tmp.close()

    def tearDown(self):
        os.unlink(self.db_path)

    def test_complete_workflow(self):
        s = create_session("build-api", db_path=self.db_path, phases=[
            {"name": "design", "criteria": "schema and routes decided"},
            {"name": "implement", "criteria": "code compiles", "gates": ["true"]},
            {"name": "test", "criteria": "all tests pass", "gates": ["true"]},
        ], settings={"checkin_interval": 10})

        # Phase 1: Design
        r = s.eval("No schema yet, need to decide between REST and GraphQL", confidence=0.2)
        self.assertEqual(r["phase"], "design")

        s.plan("Design REST schema", "Simpler, team knows REST, GraphQL overhead not worth it")
        s.insight("REST over GraphQL for internal APIs — less tooling debt", tags=["api", "architecture"])

        r = s.eval("Schema decided: /api/v1/tasks with CRUD", confidence=0.9)

        # Advance to implement
        s.pm.advance_phase("build-api", s.state)
        self.assertEqual(s.current_phase, "implement")

        # Phase 2: Implement — discover we need a validation sub-phase
        s.eval("Starting implementation", confidence=0.6)
        s.add_phase("validate", "Input validation complete", at_index=2)

        r = s.gate_check()
        self.assertTrue(r["all_passed"])

        # Advance through validate
        s.pm.advance_phase("build-api", s.state)
        self.assertEqual(s.current_phase, "validate")

        # Skip validate — turns out framework handles it
        r = s.skip_phase("Framework ORM handles validation automatically")
        self.assertEqual(s.current_phase, "test")

        # Phase 3: Test
        s.eval("Writing tests", confidence=0.8)
        r = s.gate_check()
        self.assertTrue(r["all_passed"])

        # Final status
        status = s.status()
        self.assertEqual(status["current_phase"], "test")
        brief = s.recovery_brief()
        self.assertIn("Completed: design, implement", brief)
        self.assertIn("Skipped: validate", brief)

        s.close()


if __name__ == "__main__":
    unittest.main()
