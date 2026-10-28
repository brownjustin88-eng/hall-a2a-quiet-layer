"""Tests for audit log individual/reason columns and gate status tool."""

import json
import os
import signal
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import (
    ModificationRecord, PhaseManager, PhaseSpec, PhasedGoalState,
)
from hermes_ext.tools import (
    ALL_SCHEMAS, TOOLSET_ENTRY, make_handlers,
)


class TestModificationIndividualReason(unittest.TestCase):
    """Audit log: individual (author) and reason columns."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("design"), PhaseSpec("build")]
        self.state = self.pm.init_phases("g1", self.specs)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_record_with_individual_and_reason(self):
        rec = ModificationRecord(
            goal_id="g1", kind="settings_change",
            detail_json=json.dumps({"checkin_interval": 5}),
            individual="claude-chat",
            reason="user asked for faster check-ins",
        )
        mid = self.pm.record_modification(rec)
        self.assertIsNotNone(mid)
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0]["individual"], "claude-chat")
        self.assertEqual(mods[0]["reason"], "user asked for faster check-ins")

    def test_record_without_individual_defaults_empty(self):
        rec = ModificationRecord(
            goal_id="g1", kind="add_phase",
            detail_json=json.dumps({"name": "extra"}),
        )
        self.pm.record_modification(rec)
        mods = self.pm.get_modifications("g1")
        self.assertEqual(mods[0]["individual"], "")
        self.assertEqual(mods[0]["reason"], "")

    def test_existing_callers_still_work(self):
        self.pm.add_phase("g1", self.state, PhaseSpec("extra"))
        mods = self.pm.get_modifications("g1")
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0]["kind"], "add_phase")
        self.assertEqual(mods[0]["individual"], "")

    def test_schema_has_individual_and_reason_columns(self):
        cols = [r[1] for r in self.conn.execute(
            "PRAGMA table_info(loop_modifications)"
        ).fetchall()]
        self.assertIn("individual", cols)
        self.assertIn("reason", cols)


class TestCheckGatePid(unittest.TestCase):
    """Gate runner: check_gate_pid static method."""

    def test_finished_process(self):
        proc = subprocess.Popen(
            ["echo", "hello"], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        proc.wait()
        result = PhaseManager.check_gate_pid(proc.pid)
        self.assertFalse(result["alive"])

    def test_not_found_process(self):
        result = PhaseManager.check_gate_pid(99999999)
        self.assertFalse(result["alive"])

    def test_reads_output_file(self):
        fd, path = tempfile.mkstemp(suffix=".log")
        os.write(fd, b"gate output line 1\ngate output line 2\n")
        os.close(fd)
        result = PhaseManager.check_gate_pid(99999999, output_path=path)
        self.assertIn("gate output line", result["output_tail"])
        os.unlink(path)

    def test_missing_output_file(self):
        result = PhaseManager.check_gate_pid(99999999, output_path="/nonexistent")
        self.assertEqual(result["output_tail"], "")


class TestGateStatusTool(unittest.TestCase):
    """Tool handler: loop_gate_status."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.specs = [PhaseSpec("build", gates=["echo ok"])]
        self.state = self.pm.init_phases("g1", self.specs)
        self.handlers = make_handlers(self.pm, lambda: ("g1", self.state))

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_gate_status_handler_exists(self):
        self.assertIn("loop_gate_status", self.handlers)

    def test_gate_status_for_dead_pid(self):
        result = self.handlers["loop_gate_status"]({"pid": 99999999})
        self.assertFalse(result["alive"])
        self.assertEqual(result["pid"], 99999999)

    def test_gate_status_with_output_path(self):
        fd, path = tempfile.mkstemp(suffix=".log")
        os.write(fd, b"test output\n")
        os.close(fd)
        result = self.handlers["loop_gate_status"](
            {"pid": 99999999, "output_path": path}
        )
        self.assertIn("output_path", result)
        self.assertIn("test output", result["output_tail"])
        os.unlink(path)


class TestGateRunnerFileOutput(unittest.TestCase):
    """Gate runner: output goes to file, not pipes."""

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.pm = PhaseManager(self.conn)
        self.output_dir = tempfile.mkdtemp()

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)
        import shutil
        shutil.rmtree(self.output_dir, ignore_errors=True)

    def test_passing_gate_creates_output_file(self):
        specs = [PhaseSpec("build", gates=["echo hello_gate"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state, output_dir=self.output_dir)
        self.assertEqual(len(results), 1)
        self.assertTrue(results[0]["passed"])
        self.assertIn("output_path", results[0])
        self.assertTrue(os.path.exists(results[0]["output_path"]))
        with open(results[0]["output_path"]) as f:
            self.assertIn("hello_gate", f.read())

    def test_failing_gate_captures_output(self):
        specs = [PhaseSpec("build", gates=["echo fail_msg && exit 1"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates("g1", state, output_dir=self.output_dir)
        self.assertFalse(results[0]["passed"])
        self.assertEqual(results[0]["returncode"], 1)
        self.assertIn("fail_msg", results[0]["output"])

    def test_timeout_returns_output_path_and_pid(self):
        specs = [PhaseSpec("build", gates=["sleep 60"])]
        state = self.pm.init_phases("g1", specs)
        results = self.pm.run_gates(
            "g1", state, timeout=1, output_dir=self.output_dir,
        )
        self.assertTrue(results[0]["still_running"])
        self.assertIn("output_path", results[0])
        self.assertIn("pid", results[0])
        self.assertIsInstance(results[0]["pid"], int)
        # Clean up the sleeping process
        try:
            os.kill(results[0]["pid"], signal.SIGTERM)
        except ProcessLookupError:
            pass


if __name__ == "__main__":
    unittest.main()
