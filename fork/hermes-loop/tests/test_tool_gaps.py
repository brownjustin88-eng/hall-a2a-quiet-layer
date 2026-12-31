"""Tests for three tool gaps found by self-trial.

1. loop_eval advance parameter
2. loop_insight query with tag filter
3. loop_insight browse-by-tag mode
"""

import os
import tempfile
import unittest

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import (
    PhaseSpec, PhasedGoalState, PhaseManager, InsightRecord,
)
from hermes_ext.tools import make_handlers


class TestEvalAdvance(unittest.TestCase):
    """Bug 1: loop_eval had no advance parameter."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design"), PhaseSpec("build"), PhaseSpec("test")]
        self.state = self.pm.init_phases("g1", self.specs)
        self.handlers = make_handlers(self.pm, lambda: ("g1", self.state))

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_eval_advance_moves_to_next_phase(self):
        r = self.handlers["loop_eval"]({
            "observations": "design is done",
            "advance": True,
        })
        self.assertTrue(r["recorded"])
        self.assertTrue(r["advanced"])
        self.assertEqual(r["new_phase"], "build")
        self.assertEqual(self.state.current_phase_index, 1)
        self.assertEqual(self.state.current_phase.name, "build")

    def test_eval_advance_on_final_phase(self):
        self.state.current_phase_index = 2  # final phase
        r = self.handlers["loop_eval"]({
            "observations": "trying to advance past final",
            "advance": True,
        })
        self.assertTrue(r["recorded"])
        self.assertFalse(r["advanced"])
        self.assertIn("final phase", r["advance_note"])
        self.assertEqual(self.state.current_phase_index, 2)

    def test_eval_without_advance_stays(self):
        r = self.handlers["loop_eval"]({
            "observations": "still working on design",
        })
        self.assertTrue(r["recorded"])
        self.assertNotIn("advanced", r)
        self.assertEqual(self.state.current_phase_index, 0)
        self.assertEqual(r["phase"], "design")


class TestInsightTagQuery(unittest.TestCase):
    """Bug 2: loop_insight query ignored tags filter."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("work")]
        self.state = self.pm.init_phases("g1", self.specs)
        self.handlers = make_handlers(self.pm, lambda: ("g1", self.state))
        # Record insights with different tags
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="sqlite is fast for small datasets",
            tags=["database", "performance"], is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="sqlite WAL mode helps concurrent reads",
            tags=["database", "concurrency"], is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="python is fast enough for prototypes",
            tags=["performance", "python"], is_live=True,
        ))

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_insight_query_with_tags(self):
        r = self.handlers["loop_insight"]({
            "query": "fast",
            "tags": ["database"],
        })
        # "sqlite is fast" matches both query and tag
        # "python is fast" matches query but not tag
        this_task = r["this_task"]
        texts = [i["insight"] for i in this_task]
        self.assertTrue(any("sqlite is fast" in t for t in texts))
        self.assertFalse(any("python is fast" in t for t in texts))


class TestInsightBrowseByTag(unittest.TestCase):
    """Bug 3: loop_insight had no browse-by-tag mode."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("work")]
        self.state = self.pm.init_phases("g1", self.specs)
        self.handlers = make_handlers(self.pm, lambda: ("g1", self.state))
        # Record insights
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="always test edge cases",
            tags=["testing", "quality"], is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="mocks hide integration bugs",
            tags=["testing", "design"], is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="work",
            insight="keep functions small",
            tags=["design", "readability"], is_live=True,
        ))

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_insight_browse_by_tag(self):
        r = self.handlers["loop_insight"]({
            "tags": ["testing"],
        })
        self.assertIn("browse_tags", r)
        self.assertEqual(r["browse_tags"], ["testing"])
        this_task = r["this_task"]
        self.assertEqual(len(this_task), 2)
        texts = [i["insight"] for i in this_task]
        self.assertIn("always test edge cases", texts)
        self.assertIn("mocks hide integration bugs", texts)

    def test_insight_browse_no_tags_no_query_no_insight_errors(self):
        r = self.handlers["loop_insight"]({})
        self.assertIn("error", r)
        self.assertIn("Provide", r["error"])

    def test_insight_browse_returns_correct_format(self):
        r = self.handlers["loop_insight"]({
            "tags": ["design"],
        })
        self.assertIn("this_task", r)
        self.assertIn("cross_task", r)
        self.assertIn("next_cursor", r)
        self.assertIn("page_size", r)
        self.assertEqual(r["page_size"], 100)
        self.assertEqual(len(r["this_task"]), 2)  # mocks + keep functions
        self.assertIsInstance(r["cross_task"], list)


if __name__ == "__main__":
    unittest.main()
