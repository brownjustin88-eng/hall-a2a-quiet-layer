"""
Legend data — maps characters (with optional combining marks) to meanings.

The legend is data, not code. The standard legend follows EYES_LEGEND_DESIGN.md §3.
"""

from __future__ import annotations
import json
from dataclasses import dataclass, field
from typing import Optional


@dataclass
class LegendEntry:
    char: str
    meaning: str
    animate: bool = False
    category: str = "unknown"
    is_body: bool = False
    is_legs: bool = False


@dataclass
class CombiningMark:
    codepoint: str
    char: str
    meaning: str
    state_key: str
    state_value: bool = True
    applies_to: list[str] = field(default_factory=lambda: ["any"])


COMBINING_MARKS: dict[str, CombiningMark] = {
    "̲": CombiningMark("̲", "̲", "moving", "moving", True, ["animate"]),
    "̅": CombiningMark("̅", "̅", "highlighted", "highlighted", True, ["any"]),
    "̃": CombiningMark("̃", "̃", "damaged", "damaged", True, ["any"]),
    "̊": CombiningMark("̊", "̊", "active", "active", True, ["object", "structure"]),
    "̣": CombiningMark("̣", "̣", "hidden", "hidden", True, ["any"]),
    "́": CombiningMark("́", "́", "speaking", "speaking", True, ["animate"]),
    "̌": CombiningMark("̌", "̌", "open", "open", True, ["structure", "object"]),
}

_BASE_ENTRIES = [
    LegendEntry("@", "person", True, "being"),
    LegendEntry("#", "wall", False, "structure"),
    LegendEntry(".", "floor", False, "terrain"),
    LegendEntry("+", "door", False, "structure"),
    LegendEntry("-", "door_or_hwall", False, "structure"),
    LegendEntry("|", "vwall", False, "structure"),
    LegendEntry("~", "water", False, "terrain"),
    LegendEntry("*", "light", False, "object"),
    LegendEntry("!", "alert", False, "object"),
    LegendEntry("?", "unknown", False, "unknown"),
    LegendEntry(">", "facing_right", False, "marker"),
    LegendEntry("<", "facing_left", False, "marker"),
    LegendEntry("^", "facing_up", False, "marker"),
    LegendEntry("v", "facing_down", False, "marker"),
    LegendEntry("$", "valuable", False, "object"),
    LegendEntry("&", "machine", False, "object"),
    LegendEntry("%", "vegetation", False, "terrain"),
    LegendEntry(":", "npc", True, "being"),
    LegendEntry(";", "inactive_npc", True, "being"),
]

_BODY_CHARS = {"T", "Y", "I"}
_LEG_PATTERNS = {"/\\", "\\/"}

for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ":
    if c not in ("T", "Y", "I", "X"):
        _BASE_ENTRIES.append(LegendEntry(c, f"named_person_{c}", True, "being"))

for c in _BODY_CHARS:
    _BASE_ENTRIES.append(LegendEntry(c, f"body_{c}", False, "body", is_body=True))


@dataclass
class Legend:
    entries: dict[str, LegendEntry]
    combining: dict[str, CombiningMark]

    def lookup(self, char: str) -> Optional[LegendEntry]:
        return self.entries.get(char)

    def lookup_mark(self, mark: str) -> Optional[CombiningMark]:
        return self.combining.get(mark)


def _build_standard() -> Legend:
    entries = {e.char: e for e in _BASE_ENTRIES}
    return Legend(entries=entries, combining=COMBINING_MARKS)


STANDARD_LEGEND = _build_standard()


def load_legend(path: str) -> Legend:
    """Load a custom legend from JSON (future use)."""
    with open(path) as f:
        data = json.load(f)
    entries = {}
    for item in data.get("entries", []):
        entries[item["char"]] = LegendEntry(**item)
    marks = {}
    for item in data.get("combining_marks", []):
        marks[item["codepoint"]] = CombiningMark(**item)
    return Legend(entries=entries, combining=marks)
