"""Tests for the 6 capabilities folded from prototype into hermes_ext.

1. AI-disagrees-with-judge (ai_agrees field)
2. Phase add mid-plan
3. Phase skip mid-plan
4. Modification audit log
5. Restart recovery prose
6. Gate runner

Plus tool handler tests for loop_add_phase, loop_skip_phase, loop_gate_check.
"""

import json
import os
import tempfile
import unittest

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import (
    PhaseSpec, PhaseState, CycleRecord, InsightRecord,
    ModificationRecord, PhasedGoalState, PhaseManager,
)
from hermes_ext.tools import make_handlers, ALL_SCHEMAS, TOOLSET_ENTRY


class TestAiAgreesField(unittest.TestCase):
    """Capability 1: AI-disagrees-with-judge pattern."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("build", "code compiles"), PhaseSpec("test", "tests pass")]
        self.pm.init_phases("g1", self.specs)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_ai_agrees_true(self):
        rec = CycleRecord(goal_id="g1", phase_index=0, cycle_num=1,
                          step="judge", verdict="pass", ai_agrees=True)
        self.pm.record_cycle(rec)
        rows = self.pm.get_cycles("g1")
        self.assertEqual(rows[0]["ai_agrees"], 1)

    def test_ai_agrees_false(self):
        rec = CycleRecord(goal_id="g1", phase_index=0, cycle_num=1,
                          step="judge", verdict="pass", ai_agrees=False)
        self.pm.record_cycle(rec)
        rows = self.pm.get_cycles("g1")
        self.assertEqual(rows[0]["ai_agrees"], 0)

    def test_ai_agrees_none_default(self):
        rec = CycleRecord(goal_id="g1", phase_index=0, cycle_num=1,
                          step="judge", verdict="pass")
        self.pm.record_cycle(rec)
        rows = self.pm.get_cycles("g1")
        self.assertIsNone(rows[0]["ai_agrees"])

    def test_ai_agrees_via_tool_handler(self):
        state = PhasedGoalState(phases=self.specs)
        h = make_handlers(self.pm, lambda: ("g1", state))
        r = h["loop_eval"]({"observations": "judge said pass but it's fragile",
                            "ai_agrees": False})
        self.assertTrue(r["recorded"])
        self.assertFalse(r["ai_agrees"])
        rows = self.pm.get_cycles("g1")
        self.assertEqual(rows[0]["ai_agrees"], 0)


class TestAddPhase(unittest.TestCase):
    """Capability 2: Phase add mid-plan."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design"), PhaseSpec("build"), PhaseSpec("test")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_add_after_current_default(self):
        state = self.pm.init_phases("g1", self.specs)
        idx = self.pm.add_phase("g1", state, PhaseSpec("review", "code reviewed"))
        self.assertEqual(idx, 1)  # after current (0)
        self.assertEqual(len(state.phases), 4)
        self.assertEqual(state.phases[1].name, "review")

    def test_add_at_specific_index(self):
        state = self.pm.init_phases("g1", self.specs)
        idx = self.pm.add_phase("g1", state, PhaseSpec("prep"), at_index=0)
        self.assertEqual(idx, 0)
        self.assertEqual(state.current_phase_index, 1)  # shifted
        self.assertEqual(state.phases[0].name, "prep")

    def test_add_at_end(self):
        state = self.pm.init_phases("g1", self.specs)
        idx = self.pm.add_phase("g1", state, PhaseSpec("deploy"), at_index=99)
        self.assertEqual(idx, 3)  # clamped to len(phases)
        self.assertEqual(state.phases[3].name, "deploy")

    def test_add_records_modification(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.add_phase("g1", state, PhaseSpec("review"))
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0]["kind"], "add_phase")

    def test_add_persists_in_db(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.add_phase("g1", state, PhaseSpec("review", "reviewed"))
        phases = self.pm.get_phases("g1")
        self.assertEqual(len(phases), 4)
        self.assertEqual(phases[1].name, "review")
        self.assertEqual(phases[1].criteria, "reviewed")


class TestSkipPhase(unittest.TestCase):
    """Capability 3: Phase skip mid-plan."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design"), PhaseSpec("build"), PhaseSpec("test")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_skip_moves_to_next(self):
        state = self.pm.init_phases("g1", self.specs)
        ok = self.pm.skip_phase("g1", state, "not needed")
        self.assertTrue(ok)
        self.assertEqual(state.current_phase_index, 1)
        self.assertEqual(state.current_phase.name, "build")

    def test_skip_marks_skipped_in_db(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.skip_phase("g1", state, "already done")
        phases = self.pm.get_phases("g1")
        self.assertEqual(phases[0].status, "skipped")
        self.assertEqual(phases[1].status, "active")

    def test_skip_final_returns_false(self):
        state = self.pm.init_phases("g1", self.specs)
        state.current_phase_index = 2  # final phase
        ok = self.pm.skip_phase("g1", state, "trying to skip final")
        self.assertFalse(ok)

    def test_skip_records_modification(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.skip_phase("g1", state, "tests already written")
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0]["kind"], "skip_phase")
        detail = json.loads(mods[0]["detail_json"])
        self.assertEqual(detail["reason"], "tests already written")


class TestModificationAuditLog(unittest.TestCase):
    """Capability 4: Modification audit log."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("a"), PhaseSpec("b"), PhaseSpec("c")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_pivot_records_modification(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.pivot_phase("g1", state, "wrong approach")
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0]["kind"], "pivot")

    def test_multiple_modifications_ordered(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.add_phase("g1", state, PhaseSpec("d"))
        self.pm.skip_phase("g1", state, "skip a")
        self.pm.pivot_phase("g1", state, "pivot b")
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 3)
        # Most recent first
        self.assertEqual(mods[0]["kind"], "pivot")
        self.assertEqual(mods[1]["kind"], "skip_phase")
        self.assertEqual(mods[2]["kind"], "add_phase")

    def test_manual_record_modification(self):
        rec = ModificationRecord(
            goal_id="g1", kind="settings_change",
            detail_json=json.dumps({"checkin_interval": 10}),
        )
        mid = self.pm.record_modification(rec)
        self.assertIsNotNone(mid)
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)

    def test_limit_on_get_modifications(self):
        state = self.pm.init_phases("g1", self.specs)
        for i in range(5):
            self.pm.add_phase("g1", state, PhaseSpec(f"extra-{i}"))
        mods = self.pm.get_modifications("g1", limit=3)
        self.assertEqual(len(mods), 3)


class TestRestartContext(unittest.TestCase):
    """Capability 5: Restart recovery prose."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design", "schema decided"),
                      PhaseSpec("build", "code compiles"),
                      PhaseSpec("test", "all green")]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_basic_restart_context(self):
        state = self.pm.init_phases("g1", self.specs)
        state.cycle_count = 5
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("Phase 1 of 3", ctx)
        self.assertIn("design", ctx)
        self.assertIn("cycle 5", ctx)

    def test_restart_context_with_criteria(self):
        state = self.pm.init_phases("g1", self.specs)
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("schema decided", ctx)

    def test_restart_context_with_pivots(self):
        state = self.pm.init_phases("g1", self.specs)
        state.pivot_count = 2
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("2 pivot(s)", ctx)

    def test_restart_context_with_eval(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.record_cycle(CycleRecord(
            goal_id="g1", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "schema looks solid", "confidence": 0.8}),
        ))
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("schema looks solid", ctx)
        self.assertIn("0.8", ctx)

    def test_restart_context_with_insights(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.record_insight(InsightRecord(
            goal_id="g1", phase_name="design",
            insight="always test edge cases", is_live=True,
        ))
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("1 insight(s) this task", ctx)

    def test_restart_context_with_completed_phases(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.advance_phase("g1", state)
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("Completed: design", ctx)

    def test_restart_context_with_skipped_phases(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.skip_phase("g1", state, "not needed")
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("Skipped: design", ctx)

    def test_restart_context_with_modifications(self):
        state = self.pm.init_phases("g1", self.specs)
        self.pm.add_phase("g1", state, PhaseSpec("review"))
        ctx = self.pm.restart_context("g1", state)
        self.assertIn("Recent changes: add_phase", ctx)

    def test_restart_context_in_status(self):
        state = self.pm.init_phases("g1", self.specs)
        h = make_handlers(self.pm, lambda: ("g1", state))
        r = h["loop_status"]({})
        self.assertIn("restart_context", r)
        self.assertIsInstance(r["restart_context"], str)
        self.assertIn("recent_modifications", r)


class TestGateRunner(unittest.TestCase):
    """Capability 6: Gate runner."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_run_gates_passing(self):
        specs = [PhaseSpec("build", gates=["true"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state)
        self.assertEqual(len(results), 1)
        self.assertTrue(results[0]["passed"])
        self.assertEqual(results[0]["returncode"], 0)

    def test_run_gates_failing(self):
        specs = [PhaseSpec("build", gates=["false"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state)
        self.assertEqual(len(results), 1)
        self.assertFalse(results[0]["passed"])

    def test_run_gates_mixed(self):
        specs = [PhaseSpec("build", gates=["true", "false", "true"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state)
        self.assertEqual(len(results), 3)
        self.assertTrue(results[0]["passed"])
        self.assertFalse(results[1]["passed"])
        self.assertTrue(results[2]["passed"])

    def test_run_gates_no_gates(self):
        specs = [PhaseSpec("build")]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state)
        self.assertEqual(results, [])

    def test_run_gates_timeout_reports_still_running(self):
        specs = [PhaseSpec("build", gates=["sleep 10"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state, timeout=1)
        self.assertEqual(len(results), 1)
        self.assertFalse(results[0]["passed"])
        self.assertTrue(results[0]["still_running"])
        self.assertIsNotNone(results[0]["pid"])
        self.assertIn("still running", results[0]["note"])
        self.assertIsNone(results[0]["returncode"])

    def test_run_gates_captures_output(self):
        specs = [PhaseSpec("build", gates=["echo hello"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state)
        self.assertIn("hello", results[0]["output"])


class TestNewToolHandlers(unittest.TestCase):
    """Tool handler tests for the 3 new tools."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design"), PhaseSpec("build", gates=["true"]), PhaseSpec("test")]
        self.state = self.pm.init_phases("g1", self.specs)
        self.handlers = make_handlers(self.pm, lambda: ("g1", self.state))

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    # --- loop_add_phase ---

    def test_add_phase_handler(self):
        r = self.handlers["loop_add_phase"]({"name": "review", "criteria": "reviewed"})
        self.assertTrue(r["added"])
        self.assertEqual(r["name"], "review")
        self.assertEqual(r["at_index"], 1)
        self.assertEqual(r["total_phases"], 4)

    def test_add_phase_with_gates(self):
        r = self.handlers["loop_add_phase"]({"name": "lint", "gates": ["flake8 .", "mypy ."]})
        self.assertTrue(r["added"])
        self.assertEqual(self.state.phases[1].gates, ["flake8 .", "mypy ."])

    def test_add_phase_at_index(self):
        r = self.handlers["loop_add_phase"]({"name": "prep", "at_index": 0})
        self.assertTrue(r["added"])
        self.assertEqual(r["at_index"], 0)
        self.assertEqual(self.state.current_phase_index, 1)  # shifted

    def test_add_phase_no_goal(self):
        h = make_handlers(self.pm, lambda: (None, None))
        r = h["loop_add_phase"]({"name": "x"})
        self.assertIn("error", r)

    # --- loop_skip_phase ---

    def test_skip_phase_handler(self):
        r = self.handlers["loop_skip_phase"]({"reason": "already done"})
        self.assertTrue(r["skipped"])
        self.assertEqual(r["skipped_phase"], "design")
        self.assertEqual(r["now_on"], "build")

    def test_skip_phase_final_errors(self):
        self.state.current_phase_index = 2
        r = self.handlers["loop_skip_phase"]({"reason": "skip final"})
        self.assertIn("error", r)

    def test_skip_phase_no_goal(self):
        h = make_handlers(self.pm, lambda: (None, None))
        r = h["loop_skip_phase"]({"reason": "x"})
        self.assertIn("error", r)

    # --- loop_gate_check ---

    def test_gate_check_no_gates(self):
        r = self.handlers["loop_gate_check"]({})
        self.assertTrue(r["all_passed"])
        self.assertIn("No gates defined", r.get("note", ""))

    def test_gate_check_with_gates(self):
        self.pm.advance_phase("g1", self.state)  # move to "build" which has gates
        r = self.handlers["loop_gate_check"]({})
        self.assertTrue(r["all_passed"])
        self.assertEqual(r["phase"], "build")
        self.assertEqual(len(r["gates"]), 1)

    def test_gate_check_custom_timeout(self):
        self.pm.advance_phase("g1", self.state)
        r = self.handlers["loop_gate_check"]({"timeout": 30})
        self.assertTrue(r["all_passed"])

    def test_gate_check_no_goal(self):
        h = make_handlers(self.pm, lambda: (None, None))
        r = h["loop_gate_check"]({})
        self.assertIn("error", r)


class TestSchemaCompleteness(unittest.TestCase):
    """Verify all tools are properly wired."""

    def test_eleven_tools_in_toolset(self):
        self.assertEqual(len(TOOLSET_ENTRY["loop_engine"]["tools"]), 11)

    def test_eleven_schemas(self):
        self.assertEqual(len(ALL_SCHEMAS), 11)

    def test_all_schemas_have_names(self):
        names = {s["name"] for s in ALL_SCHEMAS}
        expected = {"loop_eval", "loop_plan", "loop_status", "loop_pivot",
                    "loop_insight", "loop_supersede", "loop_load_plan",
                    "loop_add_phase", "loop_skip_phase", "loop_gate_check",
                    "loop_gate_status"}
        self.assertEqual(names, expected)

    def test_all_handlers_returned(self):
        tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        conn = init_loop_db(tmp.name)
        pm = PhaseManager(conn)
        specs = [PhaseSpec("a")]
        state = pm.init_phases("g1", specs)
        h = make_handlers(pm, lambda: ("g1", state))
        self.assertEqual(len(h), 11)
        for schema in ALL_SCHEMAS:
            self.assertIn(schema["name"], h)
        conn.close()
        os.unlink(tmp.name)

    def test_new_schemas_have_required_fields(self):
        for schema in ALL_SCHEMAS:
            self.assertIn("name", schema)
            self.assertIn("description", schema)
            self.assertIn("input_schema", schema)
            self.assertIn("type", schema["input_schema"])


if __name__ == "__main__":
    unittest.main()
