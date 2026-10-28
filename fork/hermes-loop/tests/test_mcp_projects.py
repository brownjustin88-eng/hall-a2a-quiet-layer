"""Tests for the loop_projects MCP tool."""

import json
import os
import tempfile
import unittest

from hermes_ext.mcp_server import HermesExtMCPServer
from hermes_ext.registry import Registry, Project


class TestMCPProjectsTool(unittest.TestCase):
    """Test loop_projects tool through the MCP server."""

    def setUp(self):
        self.db_tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.reg_tmp = tempfile.NamedTemporaryFile(suffix=".json", delete=False)
        self.reg_tmp.close()
        # Seed registry with a project
        reg = Registry.load(self.reg_tmp.name)
        reg.add(Project("alpha", db_path=self.db_tmp.name, description="first"))
        reg.save()
        self.server = HermesExtMCPServer(
            self.db_tmp.name, goal_id="test",
            registry_path=self.reg_tmp.name,
        )

    def tearDown(self):
        self.server.conn.close()
        os.unlink(self.db_tmp.name)
        os.unlink(self.reg_tmp.name)

    def _call(self, name, args):
        r = self.server._handle_tools_call({"name": name, "arguments": args})
        return json.loads(r["content"][0]["text"])

    def test_list_projects(self):
        r = self._call("loop_projects", {"action": "list"})
        self.assertEqual(r["count"], 1)
        self.assertEqual(r["projects"][0]["name"], "alpha")

    def test_get_project(self):
        r = self._call("loop_projects", {"action": "get", "name": "alpha"})
        self.assertEqual(r["name"], "alpha")
        self.assertEqual(r["description"], "first")

    def test_get_missing(self):
        r = self._call("loop_projects", {"action": "get", "name": "nope"})
        self.assertIn("error", r)

    def test_add_project(self):
        r = self._call("loop_projects", {
            "action": "add", "name": "beta",
            "db_path": "/data/beta.db",
            "tags": ["test"],
        })
        self.assertTrue(r["added"])
        r2 = self._call("loop_projects", {"action": "list"})
        self.assertEqual(r2["count"], 2)

    def test_remove_project(self):
        r = self._call("loop_projects", {"action": "remove", "name": "alpha"})
        self.assertTrue(r["removed"])
        r2 = self._call("loop_projects", {"action": "list"})
        self.assertEqual(r2["count"], 0)

    def test_switch_project(self):
        r = self._call("loop_projects", {"action": "switch", "name": "alpha"})
        self.assertTrue(r["switched"])
        self.assertIn("restart_context", r)

    def test_switch_missing_errors(self):
        r = self._call("loop_projects", {"action": "switch", "name": "nope"})
        self.assertIn("error", r)

    def test_list_by_tag(self):
        self._call("loop_projects", {
            "action": "add", "name": "tagged",
            "db_path": "/data/t.db", "tags": ["ai"],
        })
        r = self._call("loop_projects", {"action": "list", "tags": ["ai"]})
        self.assertEqual(r["count"], 1)
        self.assertEqual(r["projects"][0]["name"], "tagged")

    def test_tools_list_includes_projects(self):
        result = self.server._handle_tools_list({})
        names = {t["name"] for t in result["tools"]}
        self.assertIn("loop_projects", names)

    def test_unknown_action(self):
        r = self._call("loop_projects", {"action": "bogus"})
        self.assertIn("error", r)


class TestMCPNoRegistry(unittest.TestCase):
    """Without --registry, loop_projects errors."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.server = HermesExtMCPServer(self.tmp.name)

    def tearDown(self):
        self.server.conn.close()
        os.unlink(self.tmp.name)

    def test_no_registry_error(self):
        r = self.server._handle_tools_call({
            "name": "loop_projects",
            "arguments": {"action": "list"},
        })
        data = json.loads(r["content"][0]["text"])
        self.assertIn("error", data)
        self.assertIn("registry", data["error"].lower())

    def test_tools_list_excludes_projects(self):
        result = self.server._handle_tools_list({})
        names = {t["name"] for t in result["tools"]}
        self.assertNotIn("loop_projects", names)


if __name__ == "__main__":
    unittest.main()
