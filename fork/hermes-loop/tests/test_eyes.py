"""
Pre-registered eyes tests — 7 test cases from EYES_LEGEND_DESIGN.md §7.

Each test has a known input grid and known expected output.
The pass bar is registered before the test runs.
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from eyes.parser import parse_grid
from eyes.legend import STANDARD_LEGEND


class TestEmptyRoom(unittest.TestCase):
    """Test 1: empty room — walls and floor only."""

    def test_empty_room(self):
        grid = [
            list("########"),
            list("#......#"),
            list("#......#"),
            list("#......#"),
            list("########"),
        ]
        result = parse_grid(grid)
        facts = result["facts"]
        walls = [f for f in facts if f["type"] == "wall"]
        floors = [f for f in facts if f["type"] == "floor"]
        animate = [f for f in facts if f["state"].get("animate")]
        self.assertEqual(len(walls), 22)  # 8+8+3+3 perimeter
        self.assertEqual(len(floors), 18)  # 6*3
        self.assertEqual(len(animate), 0)
        for f in facts:
            self.assertEqual(f["confidence"], 1.0)


class TestSinglePersonStationary(unittest.TestCase):
    """Test 2: single person, stationary, 3-row rendering."""

    def test_single_person_stationary(self):
        grid = [
            list("########"),
            list("#..@...#"),
            list("#..T...#"),
            list("#../\\..#"),
            list("########"),
        ]
        result = parse_grid(grid)
        persons = [f for f in result["facts"] if f["type"] == "person"]
        self.assertEqual(len(persons), 1)
        p = persons[0]
        self.assertEqual(p["position"], [3, 1])
        self.assertTrue(p["state"]["animate"])
        self.assertFalse(p["state"]["moving"])
        self.assertEqual(p["confidence"], 1.0)
        self.assertEqual(p["clothes_shape"], "T")


class TestSinglePersonMoving(unittest.TestCase):
    """Test 3: single person, moving (combining low line on @)."""

    def test_moving_from_combining_mark(self):
        grid = [
            list("########"),
            ["#", ".", ".", "@̲", ".", ".", ".", "#"],
            list("#..T...#"),
            ["#", ".", ".", "\\", "/", ".", ".", "#"],
            list("########"),
        ]
        result = parse_grid(grid)
        persons = [f for f in result["facts"] if f["type"] == "person"]
        self.assertEqual(len(persons), 1)
        p = persons[0]
        self.assertEqual(p["position"], [3, 1])
        self.assertTrue(p["state"]["moving"])
        self.assertIn("U+0332", p["marks"])
        self.assertEqual(p["confidence"], 1.0)


class TestDoorOpenClosed(unittest.TestCase):
    """Test 4: door open vs closed (combining caron)."""

    def test_door_closed(self):
        grid = [
            list("##+##"),
            list("#...#"),
            list("#...#"),
            list("#####"),
        ]
        result = parse_grid(grid)
        doors = [f for f in result["facts"] if f["type"] == "door"]
        self.assertEqual(len(doors), 1)
        self.assertEqual(doors[0]["position"], [2, 0])
        self.assertNotIn("open", doors[0]["state"])

    def test_door_open(self):
        grid = [
            ["#", "#", "+̌", "#", "#"],
            list("#...#"),
            list("#...#"),
            list("#####"),
        ]
        result = parse_grid(grid)
        doors = [f for f in result["facts"] if f["type"] == "door"]
        self.assertEqual(len(doors), 1)
        self.assertEqual(doors[0]["position"], [2, 0])
        self.assertTrue(doors[0]["state"].get("open"))
        self.assertIn("U+030C", doors[0]["marks"])


class TestTwoPeopleNoOverlap(unittest.TestCase):
    """Test 5: two people, not adjacent — deterministic, no resolver."""

    def test_two_people_separated(self):
        grid = [
            list("##########"),
            list("#..@..@..#"),
            list("#..T..Y..#"),
            list("#../\\.\\/.#"),
            list("##########"),
        ]
        result = parse_grid(grid)
        persons = [f for f in result["facts"] if f["type"] == "person"]
        self.assertEqual(len(persons), 2)
        positions = sorted([tuple(p["position"]) for p in persons])
        self.assertEqual(positions, [(3, 1), (6, 1)])
        for p in persons:
            self.assertEqual(p["confidence"], 1.0)
            self.assertFalse(p.get("overlap_note", ""))


class TestTwoPeopleAdjacent(unittest.TestCase):
    """Test 6: two people, adjacent — overlap resolver needed."""

    def test_adjacent_people(self):
        grid = [
            list("##########"),
            list("#..@@....#"),
            list("#..TY....#"),
            list("#../\\/\\..#"),
            list("##########"),
        ]
        result = parse_grid(grid)
        persons = [f for f in result["facts"] if f["type"] == "person"]
        self.assertEqual(len(persons), 2)
        for p in persons:
            self.assertLessEqual(p["confidence"], 0.99)
            self.assertGreaterEqual(p["confidence"], 0.7)
            self.assertTrue(p.get("overlap_note", ""))


class TestUnknownCharacter(unittest.TestCase):
    """Test 7: unknown character — reported as unknown, not guessed."""

    def test_unknown_char(self):
        grid = [
            list("########"),
            list("#..X...#"),
            list("#......#"),
            list("########"),
        ]
        result = parse_grid(grid)
        unknowns = [f for f in result["facts"] if f["type"] == "unknown"]
        self.assertEqual(len(unknowns), 1)
        self.assertEqual(unknowns[0]["base_char"], "X")
        self.assertEqual(unknowns[0]["position"], [3, 1])
        self.assertEqual(unknowns[0]["confidence"], 1.0)


if __name__ == "__main__":
    unittest.main()
