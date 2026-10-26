"""Tests for auto_recover — automatic cold-start recovery."""

import json
import os
import sys
import tempfile
import time
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager, CycleRecord
from hermes_ext.auto_recover import auto_recover, RecoveryBrief


class TestRecoveryBrief(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [
            PhaseSpec("research", "understand the problem"),
            PhaseSpec("build", "write the code", ["pytest"]),
            PhaseSpec("ship", "deploy"),
        ]
        self.state = self.pm.init_phases("test-goal", self.specs)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_recover_fresh_goal(self):
        brief = RecoveryBrief.from_db(self.conn, "test-goal", "My task")
        self.assertIsNotNone(brief)
        self.assertEqual(brief.phase_name, "research")
        self.assertEqual(brief.total_phases, 3)
        self.assertEqual(brief.cycle_count, 0)

    def test_recover_with_cycles(self):
        self.pm.record_cycle(CycleRecord(
            goal_id="test-goal", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "codebase looks clean"}),
            timestamp=time.time(),
        ))
        self.pm.record_cycle(CycleRecord(
            goal_id="test-goal", phase_index=0, cycle_num=1, step="plan",
            plan_json=json.dumps({
                "action": "write the schema first",
                "reasoning": "foundation before walls",
            }),
            timestamp=time.time(),
        ))

        brief = RecoveryBrief.from_db(self.conn, "test-goal")
        self.assertEqual(brief.last_observation, "codebase looks clean")
        self.assertEqual(brief.last_plan, "write the schema first")
        self.assertEqual(brief.last_plan_reasoning, "foundation before walls")

    def test_recover_after_advance(self):
        self.pm.record_cycle(CycleRecord(
            goal_id="test-goal", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "research done"}),
            timestamp=time.time(),
        ))
        self.pm.advance_phase("test-goal", self.state)

        brief = RecoveryBrief.from_db(self.conn, "test-goal")
        self.assertEqual(brief.phase_name, "build")
        self.assertEqual(brief.phases_completed, ["research"])

    def test_recover_after_pivot(self):
        self.pm.pivot_phase("test-goal", self.state, "wrong approach")

        brief = RecoveryBrief.from_db(self.conn, "test-goal")
        self.assertEqual(brief.pivot_count, 1)
        self.assertEqual(brief.last_pivot_reason, "wrong approach")

    def test_to_prompt_reads_like_a_note(self):
        self.pm.record_cycle(CycleRecord(
            goal_id="test-goal", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "found the bug in line 42"}),
            timestamp=time.time(),
        ))

        brief = RecoveryBrief.from_db(self.conn, "test-goal", "Fix the auth bug")
        prompt = brief.to_prompt()
        self.assertIn("resuming work on: Fix the auth bug", prompt)
        self.assertIn("found the bug in line 42", prompt)
        self.assertIn("Pick up where you left off", prompt)

    def test_to_dict_round_trips(self):
        self.pm.record_cycle(CycleRecord(
            goal_id="test-goal", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "test obs"}),
            timestamp=time.time(),
        ))
        brief = RecoveryBrief.from_db(self.conn, "test-goal")
        d = brief.to_dict()
        self.assertEqual(d["phase_name"], "research")
        self.assertEqual(d["last_observation"], "test obs")

    def test_nonexistent_goal(self):
        brief = RecoveryBrief.from_db(self.conn, "no-such-goal")
        self.assertIsNone(brief)


class TestAutoRecoverConvenience(unittest.TestCase):
    def test_one_call_recovery(self):
        with tempfile.NamedTemporaryFile(suffix=".db", delete=False) as f:
            path = f.name
        try:
            conn = init_loop_db(path)
            pm = PhaseManager(conn)
            state = pm.init_phases("quick", [PhaseSpec("only", "do it")])
            pm.record_cycle(CycleRecord(
                goal_id="quick", phase_index=0, cycle_num=1, step="evaluate",
                eval_json=json.dumps({"observations": "halfway there"}),
                timestamp=time.time(),
            ))
            conn.close()

            brief = auto_recover(path, "quick", "Quick task")
            self.assertIsNotNone(brief)
            self.assertEqual(brief.last_observation, "halfway there")
            self.assertIn("halfway there", brief.to_prompt())
        finally:
            os.unlink(path)

    def test_bad_path_returns_none(self):
        brief = auto_recover("/nonexistent/path.db", "x")
        self.assertIsNone(brief)


class TestLiveSessionRecovery(unittest.TestCase):
    """Test recovery against the actual live_session.db if it exists."""

    def test_recover_live_session(self):
        live_db = os.path.join(os.path.dirname(__file__), "..", "live_session.db")
        if not os.path.exists(live_db):
            self.skipTest("No live session db")

        brief = auto_recover(live_db, "auto-recover",
                             "Build automatic cold-start recovery")
        self.assertIsNotNone(brief)
        self.assertGreater(brief.cycle_count, 0)
        self.assertTrue(len(brief.last_observation) > 0)

        prompt = brief.to_prompt()
        self.assertIn("resuming work on", prompt)
        self.assertIn("auto_recover", brief.last_observation.lower()
                       if brief.last_observation else "")


if __name__ == "__main__":
    unittest.main()
