"""Tests for hermes_ext - phase-aware GoalManager, tools, and judge prompts.

Tests the Hermes fork extensions that implement the deliberate loop.
"""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import (
    PhaseSpec, PhasedGoalState, PhaseManager, CycleRecord, InsightRecord,
)
from hermes_ext.tools import (
    ALL_SCHEMAS, TOOLSET_ENTRY, make_handlers,
)
from hermes_ext.judge_prompts import (
    PHASE_JUDGE_SYSTEM_PROMPT,
    format_phase_judge_prompt,
    format_continuation_prompt,
    format_advance_prompt,
    format_pivot_prompt,
    format_restart_prompt,
)


class TestSchema(unittest.TestCase):
    def test_creates_tables(self):
        with tempfile.NamedTemporaryFile(suffix=".db") as f:
            conn = init_loop_db(f.name)
            tables = {r[0] for r in conn.execute(
                "SELECT name FROM sqlite_master WHERE type='table'"
            ).fetchall()}
            self.assertIn("loop_phases", tables)
            self.assertIn("loop_cycles", tables)
            self.assertIn("loop_insights", tables)
            conn.close()

    def test_idempotent(self):
        with tempfile.NamedTemporaryFile(suffix=".db") as f:
            conn = init_loop_db(f.name)
            from hermes_ext.schema import init_loop_schema
            init_loop_schema(conn)
            conn.close()

    def test_loop_cycles_has_insight_columns(self):
        with tempfile.NamedTemporaryFile(suffix=".db") as f:
            conn = init_loop_db(f.name)
            cols = [r[1] for r in conn.execute("PRAGMA table_info(loop_cycles)").fetchall()]
            self.assertIn("insight", cols)
            self.assertIn("is_live", cols)
            conn.close()


class TestPhasedGoalState(unittest.TestCase):
    def test_no_phases(self):
        state = PhasedGoalState()
        self.assertFalse(state.has_phases)
        self.assertIsNone(state.current_phase)
        self.assertFalse(state.is_final_phase)

    def test_with_phases(self):
        specs = [PhaseSpec("design", "decide shape"), PhaseSpec("build"), PhaseSpec("test")]
        state = PhasedGoalState(phases=specs)
        self.assertTrue(state.has_phases)
        self.assertEqual(state.current_phase.name, "design")
        self.assertFalse(state.is_final_phase)

    def test_final_phase(self):
        specs = [PhaseSpec("only-phase")]
        state = PhasedGoalState(phases=specs, current_phase_index=0)
        self.assertTrue(state.is_final_phase)

    def test_round_trip(self):
        specs = [PhaseSpec("a", "criteria-a", ["gate1"]), PhaseSpec("b")]
        state = PhasedGoalState(phases=specs, current_phase_index=1, pivot_count=2, cycle_count=5)
        d = state.to_dict()
        restored = PhasedGoalState.from_dict(d)
        self.assertEqual(restored.current_phase_index, 1)
        self.assertEqual(restored.pivot_count, 2)
        self.assertEqual(restored.phases[0].gates, ["gate1"])

    def test_settings_round_trip(self):
        specs = [PhaseSpec("a")]
        state = PhasedGoalState(
            phases=specs, checkin_interval=10,
            wait_timeout=900, wait_renewal=True,
        )
        d = state.to_dict()
        restored = PhasedGoalState.from_dict(d)
        self.assertEqual(restored.checkin_interval, 10)
        self.assertEqual(restored.wait_timeout, 900)
        self.assertTrue(restored.wait_renewal)

    def test_settings_defaults(self):
        state = PhasedGoalState()
        self.assertEqual(state.checkin_interval, 20)
        self.assertEqual(state.wait_timeout, 1800)
        self.assertFalse(state.wait_renewal)


class TestPhaseManager(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [
            PhaseSpec("design", "decide shape"),
            PhaseSpec("build", "write code", ["mypy"]),
            PhaseSpec("test", "pass tests", ["pytest"]),
        ]

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_init_phases(self):
        state = self.pm.init_phases("goal-1", self.specs)
        self.assertEqual(state.current_phase_index, 0)
        phases = self.pm.get_phases("goal-1")
        self.assertEqual(len(phases), 3)
        self.assertEqual(phases[0].status, "active")
        self.assertEqual(phases[1].status, "pending")

    def test_advance_phase(self):
        state = self.pm.init_phases("goal-1", self.specs)
        advanced = self.pm.advance_phase("goal-1", state)
        self.assertTrue(advanced)
        self.assertEqual(state.current_phase_index, 1)
        phases = self.pm.get_phases("goal-1")
        self.assertEqual(phases[0].status, "completed")
        self.assertEqual(phases[1].status, "active")

    def test_advance_past_final(self):
        state = self.pm.init_phases("goal-1", [PhaseSpec("only")])
        advanced = self.pm.advance_phase("goal-1", state)
        self.assertFalse(advanced)

    def test_pivot_phase(self):
        state = self.pm.init_phases("goal-1", self.specs)
        self.pm.pivot_phase("goal-1", state, "approach A failed")
        self.assertEqual(state.pivot_count, 1)
        phases = self.pm.get_phases("goal-1")
        self.assertEqual(phases[0].status, "active")
        cycles = self.pm.get_cycles("goal-1")
        self.assertEqual(len(cycles), 1)
        self.assertEqual(cycles[0]["verdict"], "pivot")

    def test_record_and_get_cycles(self):
        state = self.pm.init_phases("goal-1", self.specs)
        self.pm.record_cycle(CycleRecord(
            goal_id="goal-1", phase_index=0, cycle_num=1, step="evaluate",
            eval_json=json.dumps({"observations": "codebase is clean"}),
        ))
        self.pm.record_cycle(CycleRecord(
            goal_id="goal-1", phase_index=0, cycle_num=1, step="plan",
            plan_json=json.dumps({"action": "create schema"}),
        ))
        cycles = self.pm.get_cycles("goal-1", phase_index=0)
        self.assertEqual(len(cycles), 2)

    def test_get_status(self):
        state = self.pm.init_phases("goal-1", self.specs)
        state.cycle_count = 3
        status = self.pm.get_status("goal-1", state)
        self.assertEqual(status["total_phases"], 3)
        self.assertEqual(status["current_phase"], "design")
        self.assertEqual(status["cycle_count"], 3)
        self.assertIn("recent_insights", status)

    def test_full_lifecycle(self):
        state = self.pm.init_phases("goal-1", self.specs)
        self.pm.advance_phase("goal-1", state)
        self.assertEqual(state.current_phase.name, "build")
        self.pm.advance_phase("goal-1", state)
        self.assertEqual(state.current_phase.name, "test")
        self.assertFalse(self.pm.advance_phase("goal-1", state))
        phases = self.pm.get_phases("goal-1")
        completed = [p for p in phases if p.status == "completed"]
        self.assertEqual(len(completed), 2)

    def test_record_insight(self):
        self.pm.init_phases("goal-1", self.specs)
        record = InsightRecord(
            goal_id="goal-1", phase_name="design",
            insight="schema first, tools second", tags=["ordering"],
            is_live=True,
        )
        row_id = self.pm.record_insight(record)
        self.assertGreater(row_id, 0)
        insights = self.pm.get_insights(goal_id="goal-1")
        self.assertEqual(len(insights), 1)
        self.assertEqual(insights[0]["insight"], "schema first, tools second")

    def test_get_insights_by_tag(self):
        self.pm.init_phases("goal-1", self.specs)
        self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="design",
            insight="tagged one", tags=["arch"], is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="build",
            insight="untagged", tags=[], is_live=True,
        ))
        tagged = self.pm.get_insights(tags=["arch"])
        self.assertEqual(len(tagged), 1)
        self.assertEqual(tagged[0]["insight"], "tagged one")

    def test_cross_task_insights(self):
        self.pm.init_phases("goal-1", self.specs)
        self.pm.init_phases("goal-2", [PhaseSpec("only")])
        self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="design",
            insight="from task 1", is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="goal-2", phase_name="only",
            insight="from task 2", is_live=True,
        ))
        cross = self.pm.get_cross_task_insights(exclude_goal_id="goal-2")
        self.assertEqual(len(cross), 1)
        self.assertEqual(cross[0]["insight"], "from task 1")

    def test_supersede_insight(self):
        self.pm.init_phases("goal-1", self.specs)
        old_id = self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="design",
            insight="retries help with flaky calls", is_live=True,
        ))
        new_id = self.pm.supersede_insight(
            old_id, "retries mask connection pool bugs - fix the pool",
            tags=["database"], goal_id="goal-1", phase_name="build",
        )
        self.assertGreater(new_id, old_id)
        # Active query should only show the new insight
        active = self.pm.get_insights(goal_id="goal-1", active_only=True)
        self.assertEqual(len(active), 1)
        self.assertIn("mask connection pool", active[0]["insight"])
        # Including superseded should show both
        all_ins = self.pm.get_insights(goal_id="goal-1", active_only=False)
        self.assertEqual(len(all_ins), 2)

    def test_get_insights_by_query(self):
        self.pm.init_phases("goal-1", self.specs)
        self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="design",
            insight="schema changes before tool changes", is_live=True,
        ))
        self.pm.record_insight(InsightRecord(
            goal_id="goal-1", phase_name="build",
            insight="test first then refactor", is_live=True,
        ))
        results = self.pm.get_insights(query="schema")
        self.assertEqual(len(results), 1)
        self.assertIn("schema", results[0]["insight"])

    def test_get_insights_no_limit(self):
        self.pm.init_phases("goal-1", self.specs)
        for i in range(100):
            self.pm.record_insight(InsightRecord(
                goal_id="goal-1", phase_name="design",
                insight=f"insight number {i}", is_live=True,
            ))
        # No limit should return all
        all_ins = self.pm.get_insights(goal_id="goal-1")
        self.assertEqual(len(all_ins), 100)
        # With explicit limit
        limited = self.pm.get_insights(goal_id="goal-1", limit=5)
        self.assertEqual(len(limited), 5)


class TestTools(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design", "decide"), PhaseSpec("build")]
        self.state = self.pm.init_phases("goal-1", self.specs)
        self.handlers = make_handlers(
            self.pm,
            lambda: ("goal-1", self.state),
        )

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_schemas_valid(self):
        for s in ALL_SCHEMAS:
            self.assertIn("name", s)
            self.assertIn("input_schema", s)
            self.assertIn("type", s["input_schema"])

    def test_toolset_entry(self):
        self.assertIn("loop_engine", TOOLSET_ENTRY)
        self.assertEqual(len(TOOLSET_ENTRY["loop_engine"]["tools"]), 10)

    def test_loop_eval(self):
        result = self.handlers["loop_eval"]({"observations": "looks good", "confidence": 0.8})
        self.assertTrue(result["recorded"])
        self.assertEqual(result["phase"], "design")
        self.assertEqual(self.state.cycle_count, 1)

    def test_loop_eval_with_insight(self):
        result = self.handlers["loop_eval"]({
            "observations": "found a key pattern",
            "insight": "always check gates before advancing",
            "is_live": True,
        })
        self.assertTrue(result["recorded"])
        cycles = self.pm.get_cycles("goal-1")
        latest = cycles[0]
        self.assertEqual(latest["insight"], "always check gates before advancing")
        self.assertEqual(latest["is_live"], 1)

    def test_loop_plan(self):
        self.state.cycle_count = 1
        result = self.handlers["loop_plan"]({"action": "create schema", "reasoning": "foundation first"})
        self.assertTrue(result["recorded"])

    def test_loop_status(self):
        self.handlers["loop_eval"]({"observations": "start"})
        result = self.handlers["loop_status"]({})
        self.assertEqual(result["current_phase"], "design")
        self.assertIn("recent_cycles", result)
        self.assertIn("recent_insights", result)
        self.assertIn("settings", result)
        self.assertEqual(result["settings"]["checkin_interval"], 20)

    def test_loop_pivot(self):
        result = self.handlers["loop_pivot"]({"reason": "approach A too complex"})
        self.assertTrue(result["pivoted"])
        self.assertEqual(result["pivot_count"], 1)

    def test_loop_insight(self):
        result = self.handlers["loop_insight"]({
            "insight": "standalone pattern",
            "tags": ["meta", "schema"],
        })
        self.assertTrue(result["recorded"])
        self.assertEqual(result["insight"], "standalone pattern")
        insights = self.pm.get_insights(goal_id="goal-1")
        self.assertEqual(len(insights), 1)

    def test_loop_supersede(self):
        # Record an initial insight
        result = self.handlers["loop_insight"]({
            "insight": "old understanding",
            "tags": ["test"],
        })
        self.assertTrue(result["recorded"])
        insights = self.pm.get_insights(goal_id="goal-1")
        old_id = insights[0]["id"]
        # Supersede it
        result = self.handlers["loop_supersede"]({
            "old_insight_id": old_id,
            "new_insight": "corrected understanding",
            "tags": ["test", "refined"],
        })
        self.assertTrue(result["superseded"])
        self.assertEqual(result["old_insight_id"], old_id)
        # Only new insight should be active
        active = self.pm.get_insights(goal_id="goal-1", active_only=True)
        self.assertEqual(len(active), 1)
        self.assertIn("corrected", active[0]["insight"])

    def test_loop_insight_query_mode(self):
        self.handlers["loop_insight"]({
            "insight": "semantic search is better than tags",
            "tags": ["architecture"],
        })
        # Query mode
        result = self.handlers["loop_insight"]({"query": "semantic"})
        self.assertIn("query", result)
        self.assertGreater(len(result["this_task"]), 0)

    def test_no_active_goal(self):
        handlers = make_handlers(self.pm, lambda: (None, None))
        result = handlers["loop_eval"]({"observations": "test"})
        self.assertIn("error", result)

    def test_loop_load_plan(self):
        # Write a temporary plan file
        import yaml
        plan = {
            "goal": "Test goal",
            "phases": [
                {"name": "alpha", "criteria": "done alpha"},
                {"name": "beta", "criteria": "done beta"},
            ],
            "checkin_interval": 5,
            "wait_timeout": 600,
        }
        fd, path = tempfile.mkstemp(suffix=".yaml")
        os.write(fd, yaml.dump(plan).encode())
        os.close(fd)

        result = self.handlers["loop_load_plan"]({"path": path})
        os.unlink(path)

        self.assertTrue(result["loaded"])
        self.assertEqual(result["goal"], "Test goal")
        self.assertEqual(result["phases"], ["alpha", "beta"])
        self.assertEqual(result["settings"]["checkin_interval"], 5)
        self.assertEqual(self.state.checkin_interval, 5)
        self.assertEqual(self.state.wait_timeout, 600)


class TestJudgePrompts(unittest.TestCase):
    def test_system_prompt_has_verdicts(self):
        for v in ["done", "advance_phase", "continue", "pivot", "blocked", "wait"]:
            self.assertIn(v, PHASE_JUDGE_SYSTEM_PROMPT)

    def test_format_judge_prompt(self):
        text = format_phase_judge_prompt(
            goal="build API",
            phase_name="design",
            phase_index=0,
            total_phases=3,
            phase_criteria="route shape decided",
            gates=["mypy"],
            cycles=[{"cycle_num": 1, "step": "evaluate", "verdict": None}],
            pivot_count=0,
            last_response="I've reviewed the codebase.",
        )
        self.assertIn("design", text)
        self.assertIn("1/3", text)
        self.assertIn("route shape decided", text)
        self.assertIn("mypy", text)

    def test_format_continuation(self):
        text = format_continuation_prompt(
            goal="build API",
            phase_name="design",
            phase_index=0,
            total_phases=3,
            phase_criteria="decide shape",
            verdict="continue",
            reason="not done yet",
        )
        self.assertIn("phase 1 of 3", text)
        self.assertIn("continue", text)

    def test_format_advance(self):
        text = format_advance_prompt(
            goal="build API",
            prev_phase_name="design",
            prev_phase_index=0,
            phase_name="build",
            phase_index=1,
            total_phases=3,
            phase_criteria="write code",
        )
        self.assertIn("COMPLETE", text)
        self.assertIn("build", text)

    def test_format_pivot(self):
        text = format_pivot_prompt(
            goal="build API",
            phase_name="design",
            phase_index=0,
            phase_criteria="decide shape",
            pivot_reason="approach A too complex",
            pivot_count=1,
        )
        self.assertIn("PIVOT", text)
        self.assertIn("approach A too complex", text)

    def test_format_restart(self):
        text = format_restart_prompt(
            goal="build API",
            phase_name="build",
            phase_index=1,
            total_phases=3,
            phase_criteria="write code",
            pivot_count=0,
            cycle_count=5,
            cycles=[{"cycle_num": 5, "step": "plan", "verdict": None}],
        )
        self.assertIn("resuming after a restart", text)
        self.assertIn("Phase 2 of 3", text)


if __name__ == "__main__":
    unittest.main()
