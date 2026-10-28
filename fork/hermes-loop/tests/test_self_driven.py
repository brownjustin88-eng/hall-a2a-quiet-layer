"""Self-driven workflow test: use the deliberate loop tools on a real task.

This test simulates an AI working through a multi-phase task using the
loop_engine tools. It's not a unit test — it's a record of decisions
made through the tool interface, testing whether the tools support
genuine workflow rather than just passing schemas.

Task: Design and build an MCP bridge between A2A mailbox and Hermes tools.
"""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager, CycleRecord
from hermes_ext.tools import make_handlers
from hermes_ext.judge_prompts import (
    format_phase_judge_prompt,
    format_continuation_prompt,
    format_advance_prompt,
    format_pivot_prompt,
    format_restart_prompt,
)


class TestSelfDrivenWorkflow(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)

        self.specs = [
            PhaseSpec(
                "understand",
                "Map the integration surface: what does the A2A MCP server "
                "expose, what does Hermes registry expect, where do they meet",
            ),
            PhaseSpec(
                "design",
                "Decide the bridge shape: which A2A tools become Hermes-native "
                "tools, what translation layer is needed, what state is shared",
            ),
            PhaseSpec(
                "implement",
                "Write the bridge module with Hermes-compatible registration",
                ["python -I -m py_compile fork/hermes-loop/hermes_ext/a2a_bridge.py"],
            ),
            PhaseSpec(
                "test",
                "Tests pass for deposit, read, and peek through the bridge",
                ["python -I -m pytest tests/test_a2a_bridge.py -v"],
            ),
        ]

        self.state = self.pm.init_phases("bridge-task", self.specs)
        self.handlers = make_handlers(
            self.pm,
            lambda: ("bridge-task", self.state),
        )

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_phase1_understand_integration_surface(self):
        result = self.handlers["loop_eval"]({
            "observations": (
                "A2A MCP server (a2a_mailbox/mcp_server.py) exposes 4 tools: "
                "a2a_deposit, a2a_send, a2a_read, a2a_peek. They operate on "
                "JSONL files in a mailbox directory. Hermes registry expects "
                "register(name, toolset, schema, handler). The bridge needs to "
                "translate A2A tool schemas into Hermes JSON Schema format and "
                "wrap handlers to route through the mailbox module."
            ),
            "blockers": "",
            "confidence": 0.7,
        })
        self.assertTrue(result["recorded"])
        self.assertEqual(result["phase"], "understand")

        result = self.handlers["loop_plan"]({
            "action": "Read both tool schema formats side by side to map fields",
            "reasoning": (
                "Before designing the bridge, I need to know exactly what "
                "translates 1:1 and what needs adaptation. The A2A schemas "
                "use input_schema while Hermes uses schema with a different "
                "envelope. Better to discover mismatches now than mid-implementation."
            ),
        })
        self.assertTrue(result["recorded"])

        status = self.handlers["loop_status"]({})
        self.assertEqual(status["current_phase"], "understand")
        self.assertEqual(status["cycle_count"], 1)
        self.assertGreater(len(status["recent_cycles"]), 0)

    def test_phase2_design_with_pivot(self):
        self.pm.advance_phase("bridge-task", self.state)
        self.assertEqual(self.state.current_phase.name, "design")

        self.handlers["loop_eval"]({
            "observations": (
                "Initial approach: thin wrapper that re-exports A2A tools "
                "with Hermes-compatible schemas. Problem discovered: Hermes "
                "handlers receive (args, **kw) but A2A handlers expect a "
                "mailbox_dir parameter that comes from server config, not "
                "from the tool call args. The bridge needs to close over "
                "the mailbox_dir at registration time."
            ),
            "confidence": 0.5,
        })

        self.handlers["loop_plan"]({
            "action": "Wrap each A2A handler in a closure that binds mailbox_dir",
            "reasoning": (
                "First approach was direct re-export, but the config binding "
                "problem means we need a factory pattern. Each bridge tool "
                "gets a make_handler(mailbox_dir) that returns a Hermes-compatible "
                "handler(args, **kw). This is cleaner anyway — it means the "
                "bridge doesn't depend on MCP server config at all."
            ),
        })

        status = self.handlers["loop_status"]({})
        self.assertEqual(status["current_phase"], "design")
        cycles = status["recent_cycles"]
        plans = [c for c in cycles if c["step"] == "plan"]
        self.assertGreater(len(plans), 0)

    def test_phase3_implement_gate_check(self):
        self.pm.advance_phase("bridge-task", self.state)
        self.pm.advance_phase("bridge-task", self.state)
        self.assertEqual(self.state.current_phase.name, "implement")

        phase = self.state.current_phase
        self.assertEqual(len(phase.gates), 1)
        self.assertIn("py_compile", phase.gates[0])

        self.handlers["loop_plan"]({
            "action": "Write a2a_bridge.py with make_hermes_tools(mailbox_dir)",
            "reasoning": (
                "Factory function returns dict of {name: (schema, handler)} "
                "ready for Hermes registry. Keeps bridge independent of both "
                "the MCP server and the registry — pure translation layer."
            ),
        })

        judge_text = format_phase_judge_prompt(
            goal="Build A2A-to-Hermes bridge",
            phase_name="implement",
            phase_index=2,
            total_phases=4,
            phase_criteria=phase.criteria,
            gates=phase.gates,
            cycles=self.pm.get_cycles("bridge-task", phase_index=2),
            pivot_count=self.state.pivot_count,
            last_response="Wrote a2a_bridge.py with 4 tool wrappers.",
        )
        self.assertIn("py_compile", judge_text)
        self.assertIn("implement", judge_text)

    def test_cold_restart_recovery(self):
        self.handlers["loop_eval"]({"observations": "starting understand phase"})
        self.handlers["loop_plan"]({"action": "map schemas", "reasoning": "foundation"})
        self.pm.advance_phase("bridge-task", self.state)
        self.handlers["loop_eval"]({"observations": "designing bridge shape"})

        saved = self.state.to_dict()
        goal_id = "bridge-task"

        restored_state = PhasedGoalState.from_dict(saved)
        restored_handlers = make_handlers(
            self.pm,
            lambda: (goal_id, restored_state),
        )

        status = restored_handlers["loop_status"]({})
        self.assertEqual(status["current_phase"], "design")
        self.assertEqual(status["current_phase_index"], 1)
        self.assertGreater(len(status["recent_cycles"]), 0)

        restart_text = format_restart_prompt(
            goal="Build A2A-to-Hermes bridge",
            phase_name=status["current_phase"],
            phase_index=status["current_phase_index"],
            total_phases=status["total_phases"],
            phase_criteria=restored_state.current_phase.criteria,
            pivot_count=status["pivot_count"],
            cycle_count=status["cycle_count"],
            cycles=status["recent_cycles"],
        )
        self.assertIn("resuming after a restart", restart_text)
        self.assertIn("design", restart_text)
        self.assertIn("designing bridge shape", restart_text)

    def test_full_lifecycle_with_verdicts(self):
        goal = "Build A2A-to-Hermes bridge"
        verdicts = []

        for i, spec in enumerate(self.specs):
            self.handlers["loop_eval"]({
                "observations": f"Starting phase: {spec.name}",
                "confidence": 0.6 + (i * 0.1),
            })

            self.handlers["loop_plan"]({
                "action": f"Execute {spec.name} phase work",
                "reasoning": f"Phase {i+1} of {len(self.specs)}",
            })

            judge_text = format_phase_judge_prompt(
                goal=goal,
                phase_name=spec.name,
                phase_index=i,
                total_phases=len(self.specs),
                phase_criteria=spec.criteria,
                gates=spec.gates,
                cycles=self.pm.get_cycles("bridge-task", phase_index=i),
                pivot_count=self.state.pivot_count,
                last_response=f"Completed {spec.name} work.",
            )

            if i < len(self.specs) - 1:
                verdict = "advance_phase"
                continuation = format_advance_prompt(
                    goal=goal,
                    prev_phase_name=spec.name,
                    prev_phase_index=i,
                    phase_name=self.specs[i+1].name,
                    phase_index=i+1,
                    total_phases=len(self.specs),
                    phase_criteria=self.specs[i+1].criteria,
                )
                self.pm.advance_phase("bridge-task", self.state)
                self.assertIn("COMPLETE", continuation)
            else:
                verdict = "done"
                continuation = None

            verdicts.append(verdict)

        self.assertEqual(verdicts, ["advance_phase", "advance_phase", "advance_phase", "done"])

        final = self.handlers["loop_status"]({})
        self.assertEqual(final["current_phase"], "test")
        self.assertEqual(final["cycle_count"], 4)

        phases = final["phases"]
        completed = [p for p in phases if p["status"] == "completed"]
        self.assertEqual(len(completed), 3)

    def test_pivot_then_recover(self):
        self.handlers["loop_eval"]({"observations": "first attempt at understand"})

        result = self.handlers["loop_pivot"]({
            "reason": (
                "Started by reading the MCP spec but should have read the "
                "actual tool handlers first — the spec doesn't show the "
                "mailbox_dir binding pattern I need to bridge."
            ),
        })
        self.assertTrue(result["pivoted"])
        self.assertEqual(result["pivot_count"], 1)

        self.handlers["loop_eval"]({
            "observations": (
                "After pivot: read the handler source directly. Found that "
                "deposit() takes mailbox_dir as first arg, which the MCP server "
                "binds from config. Bridge needs the same binding."
            ),
            "confidence": 0.85,
        })

        pivot_text = format_pivot_prompt(
            goal="Build bridge",
            phase_name="understand",
            phase_index=0,
            phase_criteria=self.specs[0].criteria,
            pivot_reason=result["reason"],
            pivot_count=1,
        )
        self.assertIn("PIVOT", pivot_text)
        self.assertIn("reading the MCP spec", pivot_text)

        status = self.handlers["loop_status"]({})
        self.assertEqual(status["pivot_count"], 1)

    def test_insight_during_workflow(self):
        """Record insights while working — they persist for future tasks."""
        self.handlers["loop_eval"]({
            "observations": "A2A handlers bind config at registration time",
            "insight": "closure-based config binding is the bridge pattern",
            "is_live": True,
        })

        result = self.handlers["loop_insight"]({
            "insight": "Hermes registry expects (args, **kw) signature",
            "tags": ["hermes", "registry"],
        })
        self.assertTrue(result["recorded"])
        self.assertEqual(result["tags"], ["hermes", "registry"])

        status = self.handlers["loop_status"]({})
        self.assertGreater(len(status["recent_insights"]), 0)

        cycles = self.pm.get_cycles("bridge-task")
        eval_cycles = [c for c in cycles if c["step"] == "evaluate" and c["insight"]]
        self.assertEqual(len(eval_cycles), 1)
        self.assertEqual(eval_cycles[0]["is_live"], 1)



    def test_supersede_during_workflow(self):
        """Supersede an insight mid-workflow — old one disappears from active queries."""
        self.handlers["loop_eval"]({
            "observations": "Initial understanding of the pattern",
            "insight": "retries help with flaky network calls",
            "is_live": True,
        })
        # Get the insight id from the cycle
        insights = self.pm.get_insights(goal_id="bridge-task")
        # Record a standalone insight
        result1 = self.handlers["loop_insight"]({
            "insight": "thin wrappers are sufficient for bridging",
            "tags": ["architecture"],
        })
        self.assertTrue(result1["recorded"])
        # Later, discover the wrapper insight was wrong
        insights = self.pm.get_insights(goal_id="bridge-task")
        wrapper_insight = [i for i in insights if "thin wrappers" in i["insight"]][0]
        result2 = self.handlers["loop_supersede"]({
            "old_insight_id": wrapper_insight["id"],
            "new_insight": "closures over config are needed, not thin wrappers",
            "tags": ["architecture", "refined"],
        })
        self.assertTrue(result2["superseded"])
        # Active insights should not include the old one
        active = self.pm.get_insights(goal_id="bridge-task", active_only=True)
        active_texts = [i["insight"] for i in active]
        self.assertNotIn("thin wrappers are sufficient for bridging", active_texts)
        self.assertIn("closures over config are needed, not thin wrappers", active_texts)

    def test_query_insights_during_workflow(self):
        """Use query mode to search insights semantically by content."""
        self.handlers["loop_insight"]({
            "insight": "schema changes should precede tool changes",
            "tags": ["ordering"],
        })
        self.handlers["loop_insight"]({
            "insight": "always validate input at system boundaries",
            "tags": ["validation"],
        })
        # Query for schema-related insights
        result = self.handlers["loop_insight"]({"query": "schema"})
        self.assertIn("query", result)
        self.assertEqual(len(result["this_task"]), 1)
        self.assertIn("schema", result["this_task"][0]["insight"])

if __name__ == "__main__":
    unittest.main()
