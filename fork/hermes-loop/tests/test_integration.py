"""
Integration test: eyes → A2A mailbox → O-Vortex topic instance.

Full pipeline: parse a grid, deposit perception facts via A2A,
ingest into O-Vortex, and record a decision based on the facts.
"""

import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from eyes.parser import parse_grid
from eyes.legend import STANDARD_LEGEND
from a2a_mailbox.message import A2AMessage, Pacing
from a2a_mailbox.deposit import deposit_message
from a2a_mailbox.reader import read_mailbox
from ovortex.schema import init_topic_db
from ovortex.decisions import record_decision, query_decisions
from ovortex.ingest import ingest_perception_facts, ingest_a2a_exchange


class TestEyesToMailboxToVortex(unittest.TestCase):
    """Full pipeline: grid → eyes → A2A → O-Vortex → decision."""

    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.mailbox_dir = os.path.join(self.tmpdir, "mailboxes")
        self.state_dir = os.path.join(self.tmpdir, "vortex_state")
        self.conns = init_topic_db(self.state_dir)

    def tearDown(self):
        for c in self.conns.values():
            c.close()
        shutil.rmtree(self.tmpdir)

    def test_full_pipeline(self):
        # Step 1: Eyes parse a grid with a person and a door
        grid = [
            list("########"),
            ["#", ".", ".", "@́", ".", ".", ".", "#"],  # person speaking
            list("#..T...#"),
            list("#../\\..#"),
            ["#", "#", "+̌", "#", "#", "#", "#", "#"],  # door open
        ]
        result = parse_grid(grid, tick=100)
        facts = result["facts"]

        persons = [f for f in facts if f["type"] == "person"]
        doors = [f for f in facts if f["type"] == "door"]
        self.assertEqual(len(persons), 1)
        self.assertTrue(persons[0]["state"]["speaking"])
        self.assertEqual(len(doors), 1)
        self.assertTrue(doors[0]["state"].get("open"))

        # Step 2: Deposit perception facts via A2A mailbox
        import json
        perception_msg = A2AMessage(
            from_seat="eyes-module",
            to_seat="grokbot",
            subject="perception tick 100",
            content=json.dumps({"tick": 100, "facts": facts}),
            body_type="notice",
            pacing=Pacing(urgency="next-idle", ttl_seconds=300),
        )
        receipt = deposit_message(perception_msg, self.mailbox_dir)
        self.assertEqual(receipt["status"], "deposited")

        # Step 3: Grokbot reads its mailbox
        inbox = read_mailbox("grokbot", self.mailbox_dir)
        self.assertEqual(inbox["count"], 1)
        msg_content = json.loads(inbox["messages"][0]["body"]["content"])
        self.assertEqual(msg_content["tick"], 100)
        self.assertEqual(len(msg_content["facts"]), len(facts))

        # Step 4: Ingest perception facts into O-Vortex
        count = ingest_perception_facts(
            self.conns["facts"], "world-observation", facts, tick=100
        )
        self.assertEqual(count, len(facts))

        # Step 5: Ingest the A2A exchange
        eid = ingest_a2a_exchange(
            self.conns["exchanges"],
            "world-observation",
            {
                "from_seat": "eyes-module",
                "to_seat": "grokbot",
                "subject": "perception tick 100",
                "content": "perception data delivered",
                "body_type": "notice",
                "a2a_message_id": receipt["id"],
            },
        )

        # Step 6: Grokbot makes a decision based on the perception
        did = record_decision(
            self.conns["decisions"],
            topic="world-observation",
            seat="grokbot",
            what="Approach the speaking person near the open door",
            why="Person at (3,1) is speaking (mark U+0301), door at (2,4) is open — "
                "this suggests an invitation to enter",
            source_lines=[
                {"seat": "eyes-module", "ts": "tick-100",
                 "text": "person at (3,1) speaking, door at (2,4) open"},
            ],
            a2a_exchange_ids=[eid],
            confidence=0.8,
        )

        # Step 7: Verify the full chain is traceable
        decisions = query_decisions(
            self.conns["decisions"], "world-observation", seat="grokbot"
        )
        self.assertEqual(len(decisions), 1)
        d = decisions[0]
        self.assertEqual(d["what"], "Approach the speaking person near the open door")
        self.assertEqual(len(d["source_lines"]), 1)
        self.assertEqual(d["source_lines"][0]["seat"], "eyes-module")
        self.assertEqual(len(d["a2a_exchange_ids"]), 1)
        self.assertEqual(d["confidence"], 0.8)

        # Verify facts are in the facts db
        fact_rows = self.conns["facts"].execute(
            "SELECT * FROM perception_facts WHERE topic='world-observation' AND tick=100"
        ).fetchall()
        self.assertGreater(len(fact_rows), 0)

    def test_loop_engine_drives_decision_process(self):
        """Use the loop engine to track the decision-making process."""
        from loop_engine.manager import LoopManager

        db_path = os.path.join(self.tmpdir, "loop.db")
        mgr = LoopManager(db_path)

        state = mgr.create_plan(
            "world-observation-decision",
            [{"name": "perceive"}, {"name": "analyze"}, {"name": "decide"}],
        )
        pid = state.plan_id

        # Phase 1: Perceive
        mgr.eval(pid, "Grid parsed at tick 100, 1 person speaking, 1 door open")
        mgr.record_verdict(pid, "advance", "Perception complete")

        # Phase 2: Analyze
        mgr.eval(pid, "Person is speaking near open door — likely invitation")
        mgr.plan(pid, "Correlate with previous observations", "Check if person was here before")
        mgr.record_verdict(pid, "advance", "Analysis supports approach")

        # Phase 3: Decide
        mgr.eval(pid, "Strong signal: speaking + open door")
        did = record_decision(
            self.conns["decisions"],
            topic="world-observation",
            seat="grokbot",
            what="Enter through the open door",
            why="Speaking person + open door = invitation pattern",
            confidence=0.9,
        )
        mgr.record_verdict(pid, "advance", f"Decision recorded: {did}")

        s = mgr.status(pid)
        self.assertEqual(s["status"], "completed")
        self.assertEqual(s["phases_passed"], 3)


if __name__ == "__main__":
    unittest.main()
