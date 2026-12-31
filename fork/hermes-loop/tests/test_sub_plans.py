"""
Tests for sub-plan nesting and pivot mechanics (follow-up items #10 and #11).
"""

import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from loop_engine.manager import LoopManager


def _phs(*names):
    return [{"name": n} for n in names]


class TestSubPlanNesting(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.mgr = LoopManager(os.path.join(self.tmpdir, "test.db"))

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def _create(self, goal, *phase_names):
        return self.mgr.create_plan(goal, _phs(*phase_names)).plan_id

    def test_child_plan_within_parent_phase(self):
        parent = self._create("parent-project", "design", "implement", "test")
        self.mgr.eval(parent, "Starting design")

        child = self._create("design-sub-plan", "research", "draft", "review")
        for ph in ["research", "draft", "review"]:
            self.mgr.eval(child, f"Working {ph}")
            self.mgr.plan(child, f"Do {ph}", f"Because {ph}")
            self.mgr.record_verdict(child, "advance", f"{ph} complete")

        self.assertEqual(self.mgr.status(child)["status"], "completed")
        ps = self.mgr.status(parent)
        self.assertEqual(ps["status"], "active")
        self.assertEqual(ps["current_phase"]["name"], "design")

        self.mgr.record_verdict(parent, "advance", "design done via sub-plan")
        self.assertEqual(self.mgr.status(parent)["current_phase"]["name"], "implement")

    def test_nested_two_levels(self):
        gp = self._create("grandparent", "phase-a", "phase-b")
        p = self._create("parent", "sub-a1", "sub-a2")
        c = self._create("child", "detail-1")

        self.mgr.eval(c, "child work")
        self.mgr.record_verdict(c, "advance", "detail done")
        self.assertEqual(self.mgr.status(c)["status"], "completed")

        self.mgr.eval(p, "parent work")
        self.mgr.record_verdict(p, "advance", "sub-a1 done")
        self.mgr.record_verdict(p, "advance", "sub-a2 done")
        self.assertEqual(self.mgr.status(p)["status"], "completed")

        self.mgr.eval(gp, "gp work")
        self.mgr.record_verdict(gp, "advance", "phase-a done")
        self.mgr.record_verdict(gp, "advance", "phase-b done")
        self.assertEqual(self.mgr.status(gp)["status"], "completed")

    def test_child_plan_history_independent(self):
        p1 = self._create("parent", "a")
        p2 = self._create("child", "b")

        self.mgr.eval(p1, "p1 eval")
        self.mgr.plan(p1, "p1 action", "p1 reason")
        self.mgr.eval(p2, "p2 eval")
        self.mgr.plan(p2, "p2 action", "p2 reason")

        h1 = self.mgr.history(p1)
        h2 = self.mgr.history(p2)
        self.assertEqual(len(h1), 2)
        self.assertEqual(len(h2), 2)
        self.assertTrue(all(r["plan_id"] == p1 for r in h1))
        self.assertTrue(all(r["plan_id"] == p2 for r in h2))

    def test_five_independent_plans(self):
        plans = [self._create(f"level-{i}", f"phase-{i}") for i in range(5)]
        for i, pid in enumerate(plans):
            s = self.mgr.status(pid)
            self.assertEqual(s["goal"], f"level-{i}")
            self.assertEqual(s["status"], "active")


class TestPivotMechanics(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.mgr = LoopManager(os.path.join(self.tmpdir, "test.db"))

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def _create(self, goal, *phase_names):
        return self.mgr.create_plan(goal, _phs(*phase_names)).plan_id

    def test_pivot_keeps_phase(self):
        pid = self._create("bug-fix", "reproduce", "root-cause", "fix")
        self.mgr.eval(pid, "Trying approach A")
        result = self.mgr.pivot(pid, "Approach A failed, switching to B")
        self.assertIn("pivot", str(result).lower())
        self.assertEqual(self.mgr.status(pid)["current_phase"]["name"], "reproduce")

    def test_pivot_then_advance(self):
        pid = self._create("research", "explore", "analyze")
        self.mgr.eval(pid, "Initial try")
        self.mgr.pivot(pid, "Wrong direction")
        self.mgr.eval(pid, "New direction")
        self.mgr.record_verdict(pid, "advance", "Explore done after pivot")
        self.assertEqual(self.mgr.status(pid)["current_phase"]["name"], "analyze")

    def test_multiple_pivots_tracked(self):
        pid = self._create("hard-problem", "attempt")
        for i in range(3):
            self.mgr.eval(pid, f"Attempt {i+1}")
            self.mgr.pivot(pid, f"Pivot #{i+1}")

        s = self.mgr.status(pid)
        self.assertEqual(s["current_phase"]["pivot_count"], 3)

    def test_pivot_verdict(self):
        pid = self._create("test", "phase-1")
        self.mgr.eval(pid, "obs")
        self.mgr.record_verdict(pid, "pivot", "Changing approach")
        verdicts = self.mgr.verdicts(pid)
        self.assertTrue(any(v["verdict"] == "pivot" for v in verdicts))

    def test_pivot_preserves_history(self):
        pid = self._create("iterative", "work")
        self.mgr.eval(pid, "First eval")
        self.mgr.plan(pid, "First plan", "reason")
        self.mgr.pivot(pid, "Didn't work")
        self.mgr.eval(pid, "Second eval")
        self.mgr.plan(pid, "Second plan", "reason 2")

        history = self.mgr.history(pid)
        self.assertGreaterEqual(len(history), 4)
        # pivot_count should be 1
        s = self.mgr.status(pid)
        self.assertEqual(s["current_phase"]["pivot_count"], 1)

    def test_restart_context_mentions_pivot(self):
        pid = self._create("recoverable", "setup", "run")
        self.mgr.eval(pid, "Initial setup")
        self.mgr.pivot(pid, "Setup failed, retrying")
        self.mgr.eval(pid, "Retry setup")
        self.mgr.record_verdict(pid, "advance", "Setup done after pivot")

        ctx = self.mgr.restart_context(pid)
        self.assertIn("pivot", ctx.lower())
        self.assertIn("run", ctx.lower())


if __name__ == "__main__":
    unittest.main()
