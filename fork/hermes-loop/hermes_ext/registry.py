"""Project registry — maps project names to their resources.

Each project is its own identity: its own DB, its own o-vortex,
its own git repo. The registry is how the AI finds and switches
between projects.

Stored as JSON. One file, readable by humans and machines.
Editable on the fly — add a project, change a path, the next
load picks it up.

Usage:
    reg = Registry.load("/path/to/registry.json")
    proj = reg.get("hermes-loop")
    print(proj.db_path, proj.vortex_url, proj.git_repo)

    reg.add(Project("new-idea", db_path="/data/new-idea.db"))
    reg.save()
"""

from __future__ import annotations
import json
import os
import time
from dataclasses import dataclass, field, asdict
from pathlib import Path
from typing import Optional


@dataclass
class Project:
    """One project identity."""
    name: str
    db_path: str = ""
    vortex_url: str = ""
    git_repo: str = ""
    goal_id: str = "default"
    description: str = ""
    tags: list[str] = field(default_factory=list)
    created_at: float = 0.0
    last_accessed: float = 0.0

    def to_dict(self) -> dict:
        return asdict(self)

    @classmethod
    def from_dict(cls, d: dict) -> "Project":
        return cls(
            name=d["name"],
            db_path=d.get("db_path", ""),
            vortex_url=d.get("vortex_url", ""),
            git_repo=d.get("git_repo", ""),
            goal_id=d.get("goal_id", "default"),
            description=d.get("description", ""),
            tags=d.get("tags", []),
            created_at=d.get("created_at", 0.0),
            last_accessed=d.get("last_accessed", 0.0),
        )


class Registry:
    """Map of project names to their resources."""

    def __init__(self, path: str, projects: dict[str, Project] = None):
        self.path = path
        self._projects: dict[str, Project] = projects or {}

    @classmethod
    def load(cls, path: str) -> "Registry":
        """Load from JSON file. Creates empty registry if file doesn't exist or is empty."""
        projects = {}
        if os.path.exists(path) and os.path.getsize(path) > 0:
            with open(path, "r") as f:
                data = json.load(f)
            for entry in data.get("projects", []):
                proj = Project.from_dict(entry)
                projects[proj.name] = proj
        return cls(path=path, projects=projects)

    def save(self) -> None:
        """Write registry to JSON."""
        data = {
            "version": 1,
            "updated_at": time.time(),
            "projects": [p.to_dict() for p in self._projects.values()],
        }
        os.makedirs(os.path.dirname(self.path) or ".", exist_ok=True)
        with open(self.path, "w") as f:
            json.dump(data, f, indent=2)

    def get(self, name: str) -> Optional[Project]:
        """Look up a project by name."""
        proj = self._projects.get(name)
        if proj:
            proj.last_accessed = time.time()
        return proj

    def add(self, project: Project) -> None:
        """Add or update a project."""
        if project.created_at == 0.0:
            project.created_at = time.time()
        self._projects[project.name] = project

    def remove(self, name: str) -> bool:
        """Remove a project. Returns False if not found."""
        if name in self._projects:
            del self._projects[name]
            return True
        return False

    def list_projects(self) -> list[Project]:
        """All projects, most recently accessed first."""
        return sorted(
            self._projects.values(),
            key=lambda p: p.last_accessed,
            reverse=True,
        )

    def list_by_tag(self, tag: str) -> list[Project]:
        """Projects matching a tag."""
        return [p for p in self._projects.values() if tag in p.tags]

    @property
    def count(self) -> int:
        return len(self._projects)

    def __contains__(self, name: str) -> bool:
        return name in self._projects

    def __len__(self) -> int:
        return len(self._projects)
