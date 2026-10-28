"""Tests for the hermes_ext MCP server."""

import json
import os
import tempfile
import unittest

from hermes_ext.mcp_server import HermesExtMCPServer, LOOP_NOTE_SCHEMA


class TestMCPServerInit(unittest.TestCase):
    """Server initialization and protocol."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.server = HermesExtMCPServer(self.tmp.name, goal_id="test-goal")

    def tearDown(self):
        self.server.conn.close()
        os.unlink(self.tmp.name)

    def test_initialize(self):
        result = self.server._handle_initialize({})
        self.assertEqual(result["protocolVersion"], "2024-11-05")
        self.assertEqual(result["serverInfo"]["name"], "hermes-loop")
        self.assertIn("tools", result["capabilities"])

    def test_tools_list_has_all_tools(self):
        result = self.server._handle_tools_list({})
        names = {t["name"] for t in result["tools"]}
        expected = {
            "loop_eval", "loop_plan", "loop_status", "loop_pivot",
            "loop_insight", "loop_supersede", "loop_load_plan",
            "loop_add_phase", "loop_skip_phase", "loop_gate_check",
            "loop_gate_status", "loop_note",
        }
        self.assertEqual(names, expected)

    def test_tools_list_count(self):
        result = self.server._handle_tools_list({})
        self.assertEqual(len(result["tools"]), 12)

    def test_dispatch_initialize(self):
        msg = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}
        resp = self.server._dispatch(msg)
        self.assertEqual(resp["id"], 1)
        self.assertIn("protocolVersion", resp["result"])

    def test_dispatch_unknown_method(self):
        msg = {"jsonrpc": "2.0", "id": 2, "method": "bogus", "params": {}}
        resp = self.server._dispatch(msg)
        self.assertIn("error", resp)
        self.assertEqual(resp["error"]["code"], -32601)

    def test_dispatch_notification_no_response(self):
        msg = {"jsonrpc": "2.0", "method": "initialized", "params": {}}
        resp = self.server._dispatch(msg)
        self.assertIsNone(resp)


class TestMCPToolCalls(unittest.TestCase):
    """Tool call dispatch via MCP protocol."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.server = HermesExtMCPServer(self.tmp.name, goal_id="test-goal")
        # Set up phases so tools work
        from hermes_ext.goal_phases import PhaseSpec
        self.server.state = self.server.pm.init_phases(
            "test-goal",
            [PhaseSpec("alpha", "first"), PhaseSpec("beta", "second")],
        )
        self.server.handlers = make_handlers_fresh(self.server)

    def tearDown(self):
        self.server.conn.close()
        os.unlink(self.tmp.name)

    def _call(self, name: str, args: dict) -> dict:
        result = self.server._handle_tools_call(
            {"name": name, "arguments": args}
        )
        return json.loads(result["content"][0]["text"])

    def test_eval_via_mcp(self):
        r = self._call("loop_eval", {"observations": "testing MCP path"})
        self.assertTrue(r["recorded"])
        self.assertEqual(r["phase"], "alpha")

    def test_plan_via_mcp(self):
        r = self._call("loop_plan", {"action": "do thing", "reasoning": "because"})
        self.assertTrue(r["recorded"])

    def test_status_via_mcp(self):
        r = self._call("loop_status", {})
        self.assertEqual(r["current_phase"], "alpha")

    def test_note_via_mcp(self):
        r = self._call("loop_note", {"text": "remember this"})
        self.assertTrue(r["noted"])
        self.assertIn("note", r["tags"])

    def test_note_with_extra_tags(self):
        r = self._call("loop_note", {"text": "important", "tags": ["urgent"]})
        self.assertIn("note", r["tags"])
        self.assertIn("urgent", r["tags"])

    def test_note_empty_errors(self):
        r = self._call("loop_note", {"text": ""})
        self.assertIn("error", r)

    def test_unknown_tool_errors(self):
        r = self._call("nonexistent_tool", {})
        self.assertIn("error", r)

    def test_eval_advance_via_mcp(self):
        r = self._call("loop_eval", {
            "observations": "alpha done", "advance": True,
        })
        self.assertTrue(r["advanced"])
        self.assertEqual(r["new_phase"], "beta")

    def test_insight_record_via_mcp(self):
        r = self._call("loop_insight", {
            "insight": "MCP works", "tags": ["test"],
        })
        self.assertTrue(r["recorded"])

    def test_note_persists_as_insight(self):
        self._call("loop_note", {"text": "my note", "tags": ["context"]})
        r = self._call("loop_insight", {"tags": ["note"]})
        self.assertEqual(len(r.get("this_task", [])), 1)
        self.assertIn("my note", r["this_task"][0]["insight"])


class TestMCPResumeState(unittest.TestCase):
    """Server loads state from existing DB."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)

    def tearDown(self):
        os.unlink(self.tmp.name)

    def test_resume_from_existing_db(self):
        # First server creates state
        s1 = HermesExtMCPServer(self.tmp.name, goal_id="persist-test")
        from hermes_ext.goal_phases import PhaseSpec
        s1.state = s1.pm.init_phases(
            "persist-test",
            [PhaseSpec("one"), PhaseSpec("two"), PhaseSpec("three")],
        )
        s1.handlers = make_handlers_fresh(s1)
        # Do work
        r = s1._handle_tools_call({"name": "loop_eval", "arguments": {
            "observations": "one done", "advance": True,
        }})
        s1.conn.close()

        # Second server resumes
        s2 = HermesExtMCPServer(self.tmp.name, goal_id="persist-test")
        self.assertEqual(s2.state.current_phase_index, 1)
        self.assertEqual(s2.state.current_phase.name, "two")
        self.assertEqual(s2.state.cycle_count, 1)
        s2.conn.close()

    def test_fresh_db_creates_empty_state(self):
        s = HermesExtMCPServer(self.tmp.name, goal_id="new-goal")
        self.assertFalse(s.state.has_phases)
        self.assertEqual(s.state.cycle_count, 0)
        s.conn.close()


class TestNoteSchema(unittest.TestCase):
    """Verify note schema shape."""

    def test_schema_has_required_fields(self):
        self.assertEqual(LOOP_NOTE_SCHEMA["name"], "loop_note")
        self.assertIn("description", LOOP_NOTE_SCHEMA)
        self.assertIn("input_schema", LOOP_NOTE_SCHEMA)
        self.assertEqual(LOOP_NOTE_SCHEMA["input_schema"]["required"], ["text"])


def make_handlers_fresh(server):
    """Rebind handlers to current server state."""
    from hermes_ext.tools import make_handlers
    return make_handlers(server.pm, server._get_goal_state)


if __name__ == "__main__":
    unittest.main()
