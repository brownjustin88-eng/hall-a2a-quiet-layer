"""
State models for the deliberate loop engine.

These are the data structures the AI works with. They map directly
to the sqlite tables but are easier to use in Python.
"""

from __future__ import annotations
import json
import time
import uuid
from dataclasses import dataclass, field
from enum import Enum
from pathlib import Path
from typing import Optional


class PlanStatus(str, Enum):
    ACTIVE = "active"
    PAUSED = "paused"
    COMPLETED = "completed"
    ABANDONED = "abandoned"


class PhaseStatus(str, Enum):
    PENDING = "pending"
    ACTIVE = "active"
    PASSED = "passed"
    PIVOTED = "pivoted"
    SKIPPED = "skipped"


class CycleStep(str, Enum):
    EVALUATE = "evaluate"
    RESEARCH = "research"
    PLAN = "plan"
    EXECUTE = "execute"
    JUDGE = "judge"


class Verdict(str, Enum):
    ADVANCE = "advance"
    CONTINUE = "continue"
    PIVOT = "pivot"
    BLOCKED = "blocked"


def _uid() -> str:
    return uuid.uuid4().hex[:12]


def _now() -> float:
    return time.time()


@dataclass
class Phase:
    """One phase in a master plan."""
    phase_id: str = field(default_factory=lambda: f"ph-{_uid()}")
    plan_id: str = ""
    parent_phase: Optional[str] = None
    name: str = ""
    goal: str = ""
    pass_criteria: list[str] = field(default_factory=list)
    gates: list[str] = field(default_factory=list)
    sequence: int = 0
    status: PhaseStatus = PhaseStatus.PENDING
    iteration: int = 0
    pivot_count: int = 0
    created_at: float = field(default_factory=_now)
    updated_at: float = field(default_factory=_now)
    skip_reason: Optional[str] = None
    pivot_reason: Optional[str] = None

    def to_row(self) -> dict:
        return {
            "phase_id": self.phase_id,
            "plan_id": self.plan_id,
            "parent_phase": self.parent_phase,
            "name": self.name,
            "goal": self.goal,
            "pass_criteria": json.dumps(self.pass_criteria),
            "gates": json.dumps(self.gates) if self.gates else None,
            "sequence": self.sequence,
            "status": self.status.value,
            "iteration": self.iteration,
            "pivot_count": self.pivot_count,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "skip_reason": self.skip_reason,
            "pivot_reason": self.pivot_reason,
        }

    @classmethod
    def from_row(cls, row: dict) -> Phase:
        return cls(
            phase_id=row["phase_id"],
            plan_id=row["plan_id"],
            parent_phase=row["parent_phase"],
            name=row["name"],
            goal=row["goal"],
            pass_criteria=json.loads(row["pass_criteria"]),
            gates=json.loads(row["gates"]) if row["gates"] else [],
            sequence=row["sequence"],
            status=PhaseStatus(row["status"]),
            iteration=row["iteration"],
            pivot_count=row["pivot_count"],
            created_at=row["created_at"],
            updated_at=row["updated_at"],
            skip_reason=row["skip_reason"],
            pivot_reason=row["pivot_reason"],
        )


@dataclass
class CycleRecord:
    """One step in the evaluate-research-plan-execute-judge cycle."""
    cycle_id: str = field(default_factory=lambda: f"cy-{_uid()}")
    plan_id: str = ""
    phase_id: str = ""
    iteration: int = 0
    step: CycleStep = CycleStep.EVALUATE
    content: dict = field(default_factory=dict)
    confidence: Optional[float] = None
    tag: Optional[str] = None
    created_at: float = field(default_factory=_now)

    def to_row(self) -> dict:
        return {
            "cycle_id": self.cycle_id,
            "plan_id": self.plan_id,
            "phase_id": self.phase_id,
            "iteration": self.iteration,
            "step": self.step.value,
            "content": json.dumps(self.content),
            "confidence": self.confidence,
            "tag": self.tag,
            "created_at": self.created_at,
        }

    @classmethod
    def from_row(cls, row: dict) -> CycleRecord:
        return cls(
            cycle_id=row["cycle_id"],
            plan_id=row["plan_id"],
            phase_id=row["phase_id"],
            iteration=row["iteration"],
            step=CycleStep(row["step"]),
            content=json.loads(row["content"]),
            confidence=row["confidence"],
            tag=row["tag"],
            created_at=row["created_at"],
        )


@dataclass
class VerdictRecord:
    """A judge's verdict on a phase iteration, with the AI's response."""
    verdict_id: str = field(default_factory=lambda: f"vd-{_uid()}")
    plan_id: str = ""
    phase_id: str = ""
    iteration: int = 0
    verdict: Verdict = Verdict.CONTINUE
    reasoning: str = ""
    ai_agrees: Optional[bool] = None
    ai_disagreement: Optional[str] = None
    gate_results: Optional[dict] = None
    created_at: float = field(default_factory=_now)

    def to_row(self) -> dict:
        return {
            "verdict_id": self.verdict_id,
            "plan_id": self.plan_id,
            "phase_id": self.phase_id,
            "iteration": self.iteration,
            "verdict": self.verdict.value,
            "reasoning": self.reasoning,
            "ai_agrees": self.ai_agrees,
            "ai_disagreement": self.ai_disagreement,
            "gate_results": json.dumps(self.gate_results) if self.gate_results else None,
            "created_at": self.created_at,
        }

    @classmethod
    def from_row(cls, row: dict) -> VerdictRecord:
        return cls(
            verdict_id=row["verdict_id"],
            plan_id=row["plan_id"],
            phase_id=row["phase_id"],
            iteration=row["iteration"],
            verdict=Verdict(row["verdict"]),
            reasoning=row["reasoning"],
            ai_agrees=row["ai_agrees"],
            ai_disagreement=row["ai_disagreement"],
            gate_results=json.loads(row["gate_results"]) if row["gate_results"] else None,
            created_at=row["created_at"],
        )


@dataclass
class LoopState:
    """The full state of a master plan — what loop_status returns."""
    plan_id: str = ""
    goal: str = ""
    plan_file: Optional[str] = None
    status: PlanStatus = PlanStatus.ACTIVE
    phases: list[Phase] = field(default_factory=list)
    current_phase: Optional[Phase] = None
    total_iterations: int = 0
    created_at: float = 0.0
    updated_at: float = 0.0

    def summary(self) -> str:
        """Human-readable summary for the AI to read after restart."""
        lines = [
            f"Plan: {self.goal}",
            f"Status: {self.status.value}",
            f"Total iterations across all phases: {self.total_iterations}",
            "",
        ]
        for i, ph in enumerate(self.phases):
            marker = "→ " if ph.status == PhaseStatus.ACTIVE else "  "
            lines.append(
                f"{marker}Phase {i+1}/{len(self.phases)}: {ph.name} "
                f"[{ph.status.value}] (iteration {ph.iteration}, "
                f"{ph.pivot_count} pivots)"
            )
            if ph.status == PhaseStatus.ACTIVE:
                lines.append(f"    Goal: {ph.goal}")
                lines.append(f"    Pass criteria:")
                for c in ph.pass_criteria:
                    lines.append(f"      - {c}")
                if ph.gates:
                    lines.append(f"    Gates: {', '.join(ph.gates)}")
        if self.current_phase:
            lines.append("")
            lines.append(
                f"Current: phase {self.current_phase.sequence + 1} "
                f"'{self.current_phase.name}', iteration {self.current_phase.iteration}"
            )
        return "\n".join(lines)


@dataclass
class PlanFile:
    """A YAML plan file the AI writes and edits."""
    goal: str = ""
    phases: list[dict] = field(default_factory=list)

    def to_yaml(self) -> str:
        """Simple YAML serialization (no pyyaml dependency)."""
        lines = [f"goal: {self.goal}", "", "phases:"]
        for ph in self.phases:
            lines.append(f"  - name: {ph['name']}")
            lines.append(f"    goal: {ph['goal']}")
            lines.append(f"    pass_criteria:")
            for c in ph.get("pass_criteria", []):
                lines.append(f"      - {c}")
            if ph.get("gates"):
                lines.append(f"    gates:")
                for g in ph["gates"]:
                    lines.append(f"      - {g}")
        return "\n".join(lines) + "\n"

    @classmethod
    def from_yaml(cls, text: str) -> PlanFile:
        """Simple YAML parser (handles our subset without pyyaml)."""
        pf = cls()
        current_phase = None
        current_list = None

        for line in text.split("\n"):
            stripped = line.strip()
            if not stripped or stripped.startswith("#"):
                continue

            if stripped.startswith("goal:") and current_phase is None:
                pf.goal = stripped[5:].strip()
            elif stripped == "phases:":
                continue
            elif stripped.startswith("- name:"):
                if current_phase is not None:
                    pf.phases.append(current_phase)
                current_phase = {
                    "name": stripped[7:].strip(),
                    "goal": "",
                    "pass_criteria": [],
                    "gates": [],
                }
                current_list = None
            elif current_phase is not None:
                if stripped.startswith("goal:"):
                    current_phase["goal"] = stripped[5:].strip()
                    current_list = None
                elif stripped == "pass_criteria:":
                    current_list = "pass_criteria"
                elif stripped == "gates:":
                    current_list = "gates"
                elif stripped.startswith("- ") and current_list:
                    current_phase[current_list].append(stripped[2:].strip())

        if current_phase is not None:
            pf.phases.append(current_phase)

        return pf
