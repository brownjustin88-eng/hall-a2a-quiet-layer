"""Load phase plans from YAML or JSON files.

The AI writes a plan file, this module reads it back into PhaseSpec objects.
Supports both YAML and JSON. The format matches what SKILL.md documents:

    goal: "Build the API endpoint"
    phases:
      - name: design
        criteria: "Route shape decided"
      - name: implement
        criteria: "Code written"
        gates: ["python -m mypy endpoint.py"]

Settings (optional, AI-controlled):
    checkin_interval: 20   # cycles between self-check-ins (never a stop)
    wait_timeout: 1800     # seconds before a wait check-in (not a cancel)
    wait_renewal: false    # whether the AI can renew the wait window
"""

from __future__ import annotations
import json
from pathlib import Path
from typing import Union

from .goal_phases import PhaseSpec


def load_plan(path: Union[str, Path]) -> dict:
    """Read a plan file and return parsed structure.

    Returns dict with goal (str), phases (list[PhaseSpec]), settings (dict).
    """
    path = Path(path)
    if not path.exists():
        raise FileNotFoundError(f"Plan file not found: {path}")

    text = path.read_text(encoding="utf-8")
    ext = path.suffix.lower()

    if ext in (".yaml", ".yml"):
        import yaml
        data = yaml.safe_load(text)
    elif ext == ".json":
        data = json.loads(text)
    else:
        try:
            import yaml
            data = yaml.safe_load(text)
        except Exception:
            data = json.loads(text)

    if not isinstance(data, dict):
        raise ValueError("Plan file must be a mapping with goal and phases keys.")

    goal = data.get("goal")
    if not goal or not isinstance(goal, str):
        raise ValueError("Plan file must have a goal string.")

    raw_phases = data.get("phases", [])
    if not raw_phases:
        raise ValueError("Plan file must have at least one phase.")

    phases = []
    for i, p in enumerate(raw_phases):
        if isinstance(p, str):
            phases.append(PhaseSpec(name=p))
        elif isinstance(p, dict):
            name = p.get("name")
            if not name:
                raise ValueError(f"Phase {i} missing name.")
            phases.append(PhaseSpec(
                name=name,
                criteria=p.get("criteria", ""),
                gates=p.get("gates", []),
            ))
        else:
            raise ValueError(f"Phase {i} must be a string or mapping.")

    settings = {}
    if "checkin_interval" in data:
        settings["checkin_interval"] = int(data["checkin_interval"])
    if "wait_timeout" in data:
        settings["wait_timeout"] = int(data["wait_timeout"])
    if "wait_renewal" in data:
        settings["wait_renewal"] = bool(data["wait_renewal"])

    return {
        "goal": goal,
        "phases": phases,
        "settings": settings,
    }
