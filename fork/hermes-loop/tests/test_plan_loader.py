"""Tests for the plan-file loader."""

import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import pytest
from hermes_ext.plan_loader import load_plan
from hermes_ext.goal_phases import PhaseSpec


class TestPlanLoader:

    def _write_file(self, content, suffix=".yaml"):
        fd, path = tempfile.mkstemp(suffix=suffix)
        os.write(fd, content.encode("utf-8"))
        os.close(fd)
        return path

    def test_load_yaml_full(self):
        """Load a YAML plan with full phase specs."""
        path = self._write_file(
            'goal: "Build the API"\n'
            'phases:\n'
            '  - name: design\n'
            '    criteria: "Route shape decided"\n'
            '  - name: implement\n'
            '    criteria: "Code written"\n'
            '    gates:\n'
            '      - "python -m mypy endpoint.py"\n'
            '  - name: test\n'
            '    criteria: "Tests pass"\n'
        )
        result = load_plan(path)
        os.unlink(path)

        assert result["goal"] == "Build the API"
        assert len(result["phases"]) == 3
        assert result["phases"][0].name == "design"
        assert result["phases"][0].criteria == "Route shape decided"
        assert result["phases"][1].gates == ["python -m mypy endpoint.py"]
        assert result["phases"][2].name == "test"
        assert result["settings"] == {}

    def test_load_yaml_string_phases(self):
        """Phase names as plain strings."""
        path = self._write_file(
            'goal: "Quick task"\n'
            'phases:\n'
            '  - research\n'
            '  - build\n'
            '  - verify\n'
        )
        result = load_plan(path)
        os.unlink(path)

        assert len(result["phases"]) == 3
        assert result["phases"][0].name == "research"
        assert result["phases"][0].criteria == ""
        assert result["phases"][0].gates == []

    def test_load_json(self):
        """Load a JSON plan file."""
        data = {
            "goal": "JSON goal",
            "phases": [
                {"name": "alpha", "criteria": "Done"},
                {"name": "beta"}
            ]
        }
        path = self._write_file(json.dumps(data), suffix=".json")
        result = load_plan(path)
        os.unlink(path)

        assert result["goal"] == "JSON goal"
        assert len(result["phases"]) == 2
        assert result["phases"][1].name == "beta"
        assert result["phases"][1].criteria == ""

    def test_load_with_settings(self):
        """Settings parsed from plan file."""
        path = self._write_file(
            'goal: "With settings"\n'
            'phases:\n'
            '  - name: work\n'
            '    criteria: "Done"\n'
            'checkin_interval: 10\n'
            'wait_timeout: 900\n'
            'wait_renewal: true\n'
        )
        result = load_plan(path)
        os.unlink(path)

        assert result["settings"]["checkin_interval"] == 10
        assert result["settings"]["wait_timeout"] == 900
        assert result["settings"]["wait_renewal"] is True

    def test_missing_goal_raises(self):
        """Plan without goal string raises ValueError."""
        path = self._write_file(
            'phases:\n'
            '  - name: work\n'
        )
        with pytest.raises(ValueError, match="goal"):
            load_plan(path)
        os.unlink(path)

    def test_missing_phases_raises(self):
        """Plan without phases raises ValueError."""
        path = self._write_file(
            'goal: "No phases"\n'
        )
        with pytest.raises(ValueError, match="phase"):
            load_plan(path)
        os.unlink(path)

    def test_file_not_found(self):
        with pytest.raises(FileNotFoundError):
            load_plan("/nonexistent/plan.yaml")

    def test_phase_missing_name_raises(self):
        """Phase dict without name raises ValueError."""
        path = self._write_file(
            'goal: "Bad phase"\n'
            'phases:\n'
            '  - criteria: "No name given"\n'
        )
        with pytest.raises(ValueError, match="name"):
            load_plan(path)
        os.unlink(path)
