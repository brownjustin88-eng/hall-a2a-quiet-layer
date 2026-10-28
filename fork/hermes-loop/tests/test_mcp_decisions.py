"""Tests for loop_decision MCP tool (o-vortex integration)."""
import json
import os
import sys
import sqlite3
import tempfile
import shutil
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.mcp_server import HermesExtMCPServer, LOOP_DECISION_SCHEMA


class TestMCPDecisionTool(unittest.TestCase):
    """Test the loop_decision MCP tool with a live vortex dir."""

    def setUp(self):
        self.db_fd, self.db_path = tempfile.mkstemp(suffix=".db")
        self.vortex_dir = tempfile.mkdtemp()
        self.server = HermesExtMCPServer(
            db_path=self.db_path, vortex_dir=self.vortex_dir
        )

    def tearDown(self):
        os.close(self.db_fd)
        os.unlink(self.db_path)
        shutil.rmtree(self.vortex_dir)

    def _call(self, args):
        result = self.server._handle_tools_call(
            {"name": "loop_decision", "arguments": args}
        )
        return json.loads(result["content"][0]["text"])

    def test_tools_list_includes_decision(self):
        tools = self.server._handle_tools_list({})
        names = [t["name"] for t in tools["tools"]]
        self.assertIn("loop_decision", names)

    def test_record(self):
        r = self._call({
            "action": "record",
            "topic": "architecture",
            "seat": "loop-engine",
            "what": "Use MCP as primary interface",
            "why": "One surface for loop + decisions",
        })
        self.assertTrue(r["recorded"])
        self.assertIn("decision_id", r)
        self.assertEqual(r["topic"], "architecture")

    def test_record_with_confidence(self):
        r = self._call({
            "action": "record",
            "topic": "design",
            "seat": "session-1",
            "what": "Phase timeouts based on BB(5)",
            "why": "Non-trivial halting patterns",
            "confidence": 0.7,
        })
        self.assertTrue(r["recorded"])

    def test_record_missing_fields(self):
        r = self._call({"action": "record", "topic": "x"})
        self.assertIn("error", r)

    def test_query(self):
        self._call({
            "action": "record",
            "topic": "test-topic",
            "seat": "s1",
            "what": "Decision A",
            "why": "Reason A",
        })
        self._call({
            "action": "record",
            "topic": "test-topic",
            "seat": "s2",
            "what": "Decision B",
            "why": "Reason B",
        })
        r = self._call({"action": "query", "topic": "test-topic"})
        self.assertEqual(r["count"], 2)
        self.assertEqual(r["topic"], "test-topic")

    def test_query_filter_seat(self):
        self._call({
            "action": "record",
            "topic": "t",
            "seat": "alpha",
            "what": "X",
            "why": "Y",
        })
        self._call({
            "action": "record",
            "topic": "t",
            "seat": "beta",
            "what": "Z",
            "why": "W",
        })
        r = self._call({"action": "query", "topic": "t", "seat": "alpha"})
        self.assertEqual(r["count"], 1)

    def test_query_missing_topic(self):
        r = self._call({"action": "query"})
        self.assertIn("error", r)

    def test_get(self):
        rec = self._call({
            "action": "record",
            "topic": "t",
            "seat": "s",
            "what": "W",
            "why": "Y",
        })
        r = self._call({"action": "get", "decision_id": rec["decision_id"]})
        self.assertEqual(r["what"], "W")
        self.assertEqual(r["why"], "Y")

    def test_get_not_found(self):
        r = self._call({"action": "get", "decision_id": "nope"})
        self.assertIn("error", r)

    def test_withdraw(self):
        rec = self._call({
            "action": "record",
            "topic": "t",
            "seat": "s",
            "what": "W",
            "why": "Y",
        })
        r = self._call({"action": "withdraw", "decision_id": rec["decision_id"]})
        self.assertTrue(r["withdrawn"])
        # Should not appear in active query
        q = self._call({"action": "query", "topic": "t", "status": "active"})
        self.assertEqual(q["count"], 0)
        # Should appear in withdrawn query
        q = self._call({"action": "query", "topic": "t", "status": "withdrawn"})
        self.assertEqual(q["count"], 1)

    def test_supersede(self):
        rec1 = self._call({
            "action": "record",
            "topic": "t",
            "seat": "s",
            "what": "Old way",
            "why": "First try",
        })
        rec2 = self._call({
            "action": "record",
            "topic": "t",
            "seat": "s",
            "what": "New way",
            "why": "Better",
            "supersedes": rec1["decision_id"],
        })
        # Old decision should be superseded
        old = self._call({"action": "get", "decision_id": rec1["decision_id"]})
        self.assertEqual(old["status"], "superseded")
        # Active query should only show new
        q = self._call({"action": "query", "topic": "t", "status": "active"})
        self.assertEqual(q["count"], 1)
        self.assertEqual(q["decisions"][0]["what"], "New way")

    def test_unknown_action(self):
        r = self._call({"action": "nope"})
        self.assertIn("error", r)


class TestMCPNoVortex(unittest.TestCase):
    """Test behavior when no vortex dir is configured."""

    def setUp(self):
        self.db_fd, self.db_path = tempfile.mkstemp(suffix=".db")
        self.server = HermesExtMCPServer(db_path=self.db_path)

    def tearDown(self):
        os.close(self.db_fd)
        os.unlink(self.db_path)

    def test_tools_list_excludes_decision(self):
        tools = self.server._handle_tools_list({})
        names = [t["name"] for t in tools["tools"]]
        self.assertNotIn("loop_decision", names)

    def test_call_returns_error(self):
        result = self.server._handle_tools_call(
            {"name": "loop_decision", "arguments": {"action": "query", "topic": "x"}}
        )
        data = json.loads(result["content"][0]["text"])
        self.assertIn("error", data)


class TestDecisionSchema(unittest.TestCase):
    """Test the schema definition."""

    def test_schema_name(self):
        self.assertEqual(LOOP_DECISION_SCHEMA["name"], "loop_decision")

    def test_actions(self):
        actions = LOOP_DECISION_SCHEMA["input_schema"]["properties"]["action"]["enum"]
        self.assertEqual(actions, ["record", "query", "get", "withdraw"])

    def test_required_field(self):
        self.assertEqual(LOOP_DECISION_SCHEMA["input_schema"]["required"], ["action"])


if __name__ == "__main__":
    unittest.main()
