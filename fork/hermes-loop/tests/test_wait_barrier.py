"""Tests for the wait barrier advisory."""

import os
import tempfile
import time
import unittest

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager
from hermes_ext.tools import make_handlers


class TestWaitBarrier(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("work"), PhaseSpec("done")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_no_advisory_when_fresh(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 5
        h = make_handlers(self.pm, lambda: ("g1", state))
        r = h["loop_eval"]({"observations": "starting"})
        self.assertNotIn("wait_advisory", r)

    def test_advisory_fires_after_timeout(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 1  # 1 second
        state.wait_renewal = False
        h = make_handlers(self.pm, lambda: ("g1", state))
        # First eval sets last_activity_time
        h["loop_eval"]({"observations": "first"})
        # Wait for timeout
        time.sleep(1.1)
        r = h["loop_eval"]({"observations": "second"})
        self.assertTrue(r.get("wait_advisory", False))
        self.assertIn("wait_note", r)
        self.assertIn("goal start", r["wait_note"])

    def test_no_advisory_before_timeout(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 60
        h = make_handlers(self.pm, lambda: ("g1", state))
        h["loop_eval"]({"observations": "first"})
        r = h["loop_eval"]({"observations": "quick second"})
        self.assertNotIn("wait_advisory", r)

    def test_renewal_resets_timer(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 2
        state.wait_renewal = True
        h = make_handlers(self.pm, lambda: ("g1", state))
        h["loop_eval"]({"observations": "first"})
        time.sleep(1)
        # This should reset the timer
        r = h["loop_eval"]({"observations": "second within timeout"})
        self.assertNotIn("wait_advisory", r)
        time.sleep(1)
        # Still within renewed timeout
        r = h["loop_eval"]({"observations": "third within renewed timeout"})
        self.assertNotIn("wait_advisory", r)

    def test_renewal_advisory_mentions_last_cycle(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 1
        state.wait_renewal = True
        h = make_handlers(self.pm, lambda: ("g1", state))
        h["loop_eval"]({"observations": "first"})
        time.sleep(1.1)
        r = h["loop_eval"]({"observations": "after timeout"})
        self.assertTrue(r.get("wait_advisory", False))
        self.assertIn("last cycle", r["wait_note"])

    def test_disabled_when_timeout_zero(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 0
        h = make_handlers(self.pm, lambda: ("g1", state))
        h["loop_eval"]({"observations": "first"})
        state.last_activity_time = 1.0  # ancient
        r = h["loop_eval"]({"observations": "second"})
        self.assertNotIn("wait_advisory", r)

    def test_last_activity_time_persists_in_state(self):
        state = self.pm.init_phases("g1", self.specs)
        self.assertGreater(state.last_activity_time, 0)
        d = state.to_dict()
        self.assertIn("last_activity_time", d)
        restored = PhasedGoalState.from_dict(d)
        self.assertEqual(restored.last_activity_time, state.last_activity_time)


class TestWaitBarrierNoRenewal(unittest.TestCase):
    """Without renewal, last_activity_time stays at goal init time."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("work"), PhaseSpec("done")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_timer_does_not_reset_without_renewal(self):
        state = self.pm.init_phases("g1", self.specs)
        state.wait_timeout = 1
        state.wait_renewal = False
        initial_time = state.last_activity_time
        h = make_handlers(self.pm, lambda: ("g1", state))
        h["loop_eval"]({"observations": "first"})
        # Without renewal, last_activity_time stays at init
        self.assertEqual(state.last_activity_time, initial_time)


if __name__ == "__main__":
    unittest.main()
