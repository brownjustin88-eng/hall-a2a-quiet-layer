"""Tests for the continuation system with automatic cold-start recovery."""

import json
import os
import sys
import tempfile
import time
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager, CycleRecord
from hermes_ext.continuation import ContinuationState, generate_continuation


class TestColdStartRecovery(unittest.TestCase):
    """The core test: does the AI wake up already knowing where it was?"""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [
            PhaseSpec("research", "understand the problem"),
            PhaseSpec("build", "write the code"),
            PhaseSpec("test", "verify it works"),
        ]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_cold_start_injects_recovery(self):
        """After a restart, the first continuation has the recovery brief."""
        state = self.pm.init_phases("goal-1", self.specs)

        # Simulate work: two cycles, advance to phase 2
        self.pm.record_cycle(CycleRecord(
            goal_id="goal-1", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "found the root cause in auth.py:42"}),
            timestamp=time.time(),
        ))
        self.pm.record_cycle(CycleRecord(
            goal_id="goal-1", phase_index=0, cycle_num=1, step="plan",
            plan_json=json.dumps({
                "action": "refactor the token validator",
                "reasoning": "the bug is in how expired tokens are handled",
            }),
            timestamp=time.time(),
        ))
        self.pm.advance_phase("goal-1", state)
        state.cycle_count = 1

        # === COLD START: new ContinuationState, zero turns ===
        cont = ContinuationState(
            goal_id="goal-1",
            db_path=self.tmp.name,
            goal_text="Fix the auth bug",
        )
        self.assertTrue(cont.needs_recovery)

        prompt = generate_continuation(cont, state, self.pm)

        # The AI should see its own past observations without calling any tool
        self.assertIn("found the root cause in auth.py:42", prompt)
        self.assertIn("refactor the token validator", prompt)
        self.assertIn("research", prompt)  # completed phase name
        self.assertIn("build", prompt)  # current phase
        self.assertIn("Pick up where you left off", prompt)

        # After recovery, continuity is established
        self.assertFalse(cont.needs_recovery)
        self.assertEqual(cont.turns_this_session, 1)

    def test_cold_start_fresh_goal_gets_phase_list(self):
        """A new goal with no history gets a clean start prompt."""
        state = self.pm.init_phases("goal-new", self.specs)

        cont = ContinuationState(
            goal_id="goal-new",
            db_path=self.tmp.name,
            goal_text="Build the widget",
        )

        prompt = generate_continuation(cont, state, self.pm)
        self.assertIn("3 phases", prompt)
        self.assertIn("research", prompt)
        self.assertIn("build", prompt)
        self.assertIn("test", prompt)
        self.assertIn("Begin by evaluating", prompt)

    def test_second_turn_is_normal_continuation(self):
        """After recovery, subsequent turns get phase-aware continuation."""
        state = self.pm.init_phases("goal-1", self.specs)
        self.pm.record_cycle(CycleRecord(
            goal_id="goal-1", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "initial look"}),
            timestamp=time.time(),
        ))
        state.cycle_count = 1

        cont = ContinuationState(
            goal_id="goal-1",
            db_path=self.tmp.name,
            goal_text="Fix it",
        )

        # First turn: recovery
        prompt1 = generate_continuation(cont, state, self.pm)
        self.assertIn("resuming work on", prompt1.lower())

        # Second turn: normal continuation
        cont.record_verdict("continue", "keep investigating")
        prompt2 = generate_continuation(cont, state, self.pm)
        self.assertIn("continue", prompt2)
        self.assertIn("research", prompt2)
        self.assertNotIn("resuming", prompt2.lower())


class TestPhaseTransitions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [
            PhaseSpec("design", "decide shape"),
            PhaseSpec("build", "write code"),
        ]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_advance_phase_prompt(self):
        state = self.pm.init_phases("g", self.specs)
        self.pm.advance_phase("g", state)

        cont = ContinuationState(goal_id="g", db_path=self.tmp.name,
                                 goal_text="Build it", has_continuity=True,
                                 turns_this_session=1)
        cont.record_verdict("advance_phase", "design criteria met")

        prompt = generate_continuation(cont, state, self.pm)
        self.assertIn("COMPLETE", prompt)
        self.assertIn("build", prompt)

    def test_pivot_prompt(self):
        state = self.pm.init_phases("g", self.specs)

        cont = ContinuationState(goal_id="g", db_path=self.tmp.name,
                                 goal_text="Build it", has_continuity=True,
                                 turns_this_session=1)
        cont.record_verdict("pivot", "approach A too complex")

        prompt = generate_continuation(cont, state, self.pm)
        self.assertIn("PIVOT", prompt)
        self.assertIn("approach A too complex", prompt)

    def test_continuation_includes_recent_eval(self):
        state = self.pm.init_phases("g", self.specs)
        self.pm.record_cycle(CycleRecord(
            goal_id="g", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "schema looks right"}),
            timestamp=time.time(),
        ))
        state.cycle_count = 1

        cont = ContinuationState(goal_id="g", db_path=self.tmp.name,
                                 goal_text="Build it", has_continuity=True,
                                 turns_this_session=2)
        cont.record_verdict("continue", "not done")

        prompt = generate_continuation(cont, state, self.pm)
        self.assertIn("schema looks right", prompt)


class TestNoPhases(unittest.TestCase):
    def test_no_phases_returns_none(self):
        """A goal without phases gets no phase-aware continuation."""
        state = PhasedGoalState()
        cont = ContinuationState(goal_id="g", db_path="/dev/null", goal_text="x")
        tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        conn = init_loop_db(tmp.name)
        pm = PhaseManager(conn)
        result = generate_continuation(cont, state, pm)
        self.assertIsNone(result)
        conn.close()
        os.unlink(tmp.name)


class TestContinuityTracking(unittest.TestCase):
    def test_needs_recovery_initial(self):
        cont = ContinuationState(goal_id="g", db_path="/x", goal_text="t")
        self.assertTrue(cont.needs_recovery)

    def test_has_continuity_after_turn(self):
        cont = ContinuationState(goal_id="g", db_path="/x", goal_text="t")
        cont.mark_turn_completed()
        self.assertFalse(cont.needs_recovery)

    def test_explicit_continuity(self):
        cont = ContinuationState(goal_id="g", db_path="/x", goal_text="t",
                                 has_continuity=True, turns_this_session=1)
        self.assertFalse(cont.needs_recovery)


if __name__ == "__main__":
    unittest.main()
