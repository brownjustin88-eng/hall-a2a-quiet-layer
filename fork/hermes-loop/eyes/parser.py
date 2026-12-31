"""
Deterministic grid parser — the core of the eyes module.

Reads a 2D character grid + legend → fact list.
Handles combining marks, multi-row person rendering, and unknown characters.
The overlap resolver is a separate step called only when needed.
"""

from __future__ import annotations
import unicodedata
import uuid
from dataclasses import dataclass, field
from typing import Optional

from .legend import Legend, STANDARD_LEGEND, _BODY_CHARS, _LEG_PATTERNS


@dataclass
class Fact:
    id: str = ""
    type: str = ""
    position: tuple[int, int] = (0, 0)
    base_char: str = ""
    marks: list[str] = field(default_factory=list)
    state: dict = field(default_factory=dict)
    confidence: float = 1.0
    overlap_note: str = ""
    clothes_shape: str = ""

    def to_dict(self) -> dict:
        d = {
            "id": self.id,
            "type": self.type,
            "position": list(self.position),
            "base_char": self.base_char,
            "marks": self.marks,
            "state": self.state,
            "confidence": self.confidence,
        }
        if self.overlap_note:
            d["overlap_note"] = self.overlap_note
        if self.clothes_shape:
            d["clothes_shape"] = self.clothes_shape
        return d


def _split_combining(text: str) -> tuple[str, list[str]]:
    """Split a string into base character and combining mark codepoints."""
    if not text:
        return "", []
    base = ""
    marks = []
    for ch in text:
        cat = unicodedata.category(ch)
        if cat.startswith("M"):
            marks.append(ch)
        else:
            base += ch
    return base, marks


def _make_id() -> str:
    return f"f-{uuid.uuid4().hex[:6]}"


def parse_grid(
    grid: list[list[str]],
    legend: Legend = STANDARD_LEGEND,
    tick: int = 0,
) -> dict:
    """
    Parse a 2D grid into a fact list.

    Grid cells may contain a base character plus combining marks as a single string.
    Returns {tick, grid_size, facts, unresolved}.
    """
    if not grid:
        return {"tick": tick, "grid_size": [0, 0], "facts": [], "unresolved": []}

    height = len(grid)
    width = max(len(row) for row in grid) if grid else 0

    facts: list[Fact] = []
    unresolved: list[dict] = []
    claimed: set[tuple[int, int]] = set()

    # First pass: find person heads (@) and multi-row persons
    for y, row in enumerate(grid):
        for x, cell in enumerate(row):
            base, marks = _split_combining(cell)

            if base == "@" or (len(base) == 1 and base.isupper() and base not in _BODY_CHARS and base != "X"):
                entry = legend.lookup(base)
                if entry and entry.animate:
                    fact = _parse_person(grid, x, y, base, marks, legend)
                    facts.append(fact)
                    claimed.add((x, y))
                    # Claim body and legs rows too
                    if y + 1 < height:
                        below = grid[y + 1][x] if x < len(grid[y + 1]) else ""
                        b_base, _ = _split_combining(below)
                        if b_base in _BODY_CHARS:
                            claimed.add((x, y + 1))
                            if y + 2 < height:
                                legs_str = ""
                                if x < len(grid[y + 2]):
                                    legs_str += grid[y + 2][x]
                                if x + 1 < len(grid[y + 2]):
                                    legs_str += grid[y + 2][x + 1]
                                lb, _ = _split_combining(legs_str)
                                if lb in _LEG_PATTERNS or lb in ("/", "\\"):
                                    claimed.add((x, y + 2))
                                    if x + 1 < width:
                                        claimed.add((x + 1, y + 2))

    # Second pass: everything else
    for y, row in enumerate(grid):
        for x, cell in enumerate(row):
            if (x, y) in claimed:
                continue
            base, marks = _split_combining(cell)
            if not base or base == " ":
                continue

            # Skip body/leg chars that weren't claimed (standalone)
            if base in _BODY_CHARS:
                continue
            leg_check = base
            if x + 1 < len(row):
                b2, _ = _split_combining(row[x + 1])
                leg_check = base + b2
            if leg_check in _LEG_PATTERNS:
                continue

            entry = legend.lookup(base)
            if entry is None:
                fact = Fact(
                    id=_make_id(),
                    type="unknown",
                    position=(x, y),
                    base_char=base,
                    marks=[f"U+{ord(m):04X}" for m in marks],
                    state={},
                    confidence=1.0,
                )
                facts.append(fact)
                claimed.add((x, y))
                continue

            state = {}
            mark_codes = []
            for m in marks:
                cm = legend.lookup_mark(m)
                if cm:
                    mark_codes.append(f"U+{ord(m):04X}")
                    if "any" in cm.applies_to or entry.category in cm.applies_to:
                        state[cm.state_key] = cm.state_value

            if entry.animate:
                state.setdefault("animate", True)
                state.setdefault("moving", False)
                state.setdefault("speaking", False)

            fact = Fact(
                id=_make_id(),
                type=entry.meaning,
                position=(x, y),
                base_char=base,
                marks=mark_codes,
                state=state,
                confidence=1.0,
            )
            facts.append(fact)
            claimed.add((x, y))

    # Overlap detection: find adjacent animate entities
    animate_facts = [f for f in facts if f.state.get("animate")]
    for i, a in enumerate(animate_facts):
        for j, b in enumerate(animate_facts):
            if j <= i:
                continue
            ax, ay = a.position
            bx, by = b.position
            dist = abs(ax - bx) + abs(ay - by)
            if dist <= 1:
                a.confidence = min(a.confidence, 0.85)
                b.confidence = min(b.confidence, 0.85)
                a.overlap_note = f"adjacent to {b.id}, resolved by trained counter"
                b.overlap_note = f"adjacent to {a.id}, resolved by trained counter"

    return {
        "tick": tick,
        "grid_size": [width, height],
        "facts": [f.to_dict() for f in facts],
        "unresolved": unresolved,
    }


def _parse_person(
    grid: list[list[str]],
    x: int,
    y: int,
    base: str,
    marks: list[str],
    legend: Legend,
) -> Fact:
    """Parse a person from their head position, checking body row below."""
    state = {"animate": True, "moving": False, "speaking": False}
    mark_codes = []
    for m in marks:
        cm = legend.lookup_mark(m)
        if cm:
            mark_codes.append(f"U+{ord(m):04X}")
            state[cm.state_key] = cm.state_value

    clothes_shape = ""
    height = len(grid)
    if y + 1 < height and x < len(grid[y + 1]):
        below = grid[y + 1][x]
        b_base, _ = _split_combining(below)
        if b_base in _BODY_CHARS:
            clothes_shape = b_base

    # Check legs for movement indication
    if y + 2 < height and x < len(grid[y + 2]):
        legs_str = grid[y + 2][x]
        if x + 1 < len(grid[y + 2]):
            legs_str += grid[y + 2][x + 1]
        lb, _ = _split_combining(legs_str)
        if lb == "\\/":
            state["moving"] = True  # alternate frame = in motion

    return Fact(
        id=_make_id(),
        type="person" if base == "@" else f"named_person_{base}",
        position=(x, y),
        base_char=base,
        marks=mark_codes,
        state=state,
        confidence=1.0,
        clothes_shape=clothes_shape,
    )
