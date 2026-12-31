"""Tests for the project registry."""

import json
import os
import tempfile
import time
import unittest

from hermes_ext.registry import Registry, Project


class TestProject(unittest.TestCase):

    def test_create_project(self):
        p = Project("test", db_path="/data/test.db")
        self.assertEqual(p.name, "test")
        self.assertEqual(p.db_path, "/data/test.db")
        self.assertEqual(p.goal_id, "default")

    def test_roundtrip_dict(self):
        p = Project("test", db_path="/data/test.db", vortex_url="http://v/test",
                    git_repo="org/test", tags=["ai", "loop"])
        d = p.to_dict()
        p2 = Project.from_dict(d)
        self.assertEqual(p2.name, "test")
        self.assertEqual(p2.db_path, "/data/test.db")
        self.assertEqual(p2.vortex_url, "http://v/test")
        self.assertEqual(p2.tags, ["ai", "loop"])

    def test_defaults(self):
        p = Project("minimal")
        self.assertEqual(p.db_path, "")
        self.assertEqual(p.vortex_url, "")
        self.assertEqual(p.git_repo, "")
        self.assertEqual(p.goal_id, "default")
        self.assertEqual(p.tags, [])


class TestRegistry(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".json", delete=False)
        self.tmp.close()

    def tearDown(self):
        if os.path.exists(self.tmp.name):
            os.unlink(self.tmp.name)

    def test_load_empty(self):
        os.unlink(self.tmp.name)
        reg = Registry.load(self.tmp.name)
        self.assertEqual(reg.count, 0)

    def test_add_and_get(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("proj1", db_path="/data/p1.db"))
        p = reg.get("proj1")
        self.assertIsNotNone(p)
        self.assertEqual(p.db_path, "/data/p1.db")

    def test_get_missing(self):
        reg = Registry.load(self.tmp.name)
        self.assertIsNone(reg.get("nope"))

    def test_save_and_reload(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("alpha", db_path="/a.db", vortex_url="http://v/a"))
        reg.add(Project("beta", db_path="/b.db", git_repo="org/beta"))
        reg.save()

        reg2 = Registry.load(self.tmp.name)
        self.assertEqual(reg2.count, 2)
        self.assertEqual(reg2.get("alpha").vortex_url, "http://v/a")
        self.assertEqual(reg2.get("beta").git_repo, "org/beta")

    def test_remove(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("x"))
        self.assertTrue(reg.remove("x"))
        self.assertFalse(reg.remove("x"))
        self.assertIsNone(reg.get("x"))

    def test_list_projects_order(self):
        reg = Registry.load(self.tmp.name)
        p1 = Project("old", last_accessed=100)
        p2 = Project("new", last_accessed=200)
        reg.add(p1)
        reg.add(p2)
        projects = reg.list_projects()
        self.assertEqual(projects[0].name, "new")
        self.assertEqual(projects[1].name, "old")

    def test_list_by_tag(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("a", tags=["ai", "loop"]))
        reg.add(Project("b", tags=["web"]))
        reg.add(Project("c", tags=["ai"]))
        ai_projects = reg.list_by_tag("ai")
        self.assertEqual(len(ai_projects), 2)
        names = {p.name for p in ai_projects}
        self.assertEqual(names, {"a", "c"})

    def test_contains(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("here"))
        self.assertIn("here", reg)
        self.assertNotIn("there", reg)

    def test_len(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("one"))
        reg.add(Project("two"))
        self.assertEqual(len(reg), 2)

    def test_created_at_auto(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("auto"))
        p = reg.get("auto")
        self.assertGreater(p.created_at, 0)

    def test_last_accessed_updates(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("touch"))
        before = reg.get("touch").last_accessed
        time.sleep(0.01)
        after = reg.get("touch").last_accessed
        self.assertGreaterEqual(after, before)

    def test_save_format(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("fmt", db_path="/db"))
        reg.save()
        with open(self.tmp.name) as f:
            data = json.load(f)
        self.assertEqual(data["version"], 1)
        self.assertIn("updated_at", data)
        self.assertEqual(len(data["projects"]), 1)
        self.assertEqual(data["projects"][0]["name"], "fmt")

    def test_update_existing_project(self):
        reg = Registry.load(self.tmp.name)
        reg.add(Project("up", db_path="/old.db"))
        reg.add(Project("up", db_path="/new.db"))
        self.assertEqual(reg.count, 1)
        self.assertEqual(reg.get("up").db_path, "/new.db")


class TestRegistryMCPIntegration(unittest.TestCase):
    """Registry works with the MCP server pattern."""

    def test_project_to_mcp_server_args(self):
        p = Project("myproj", db_path="/data/myproj.db", goal_id="main")
        # These are the args you'd pass to HermesExtMCPServer
        self.assertEqual(p.db_path, "/data/myproj.db")
        self.assertEqual(p.goal_id, "main")


if __name__ == "__main__":
    unittest.main()
