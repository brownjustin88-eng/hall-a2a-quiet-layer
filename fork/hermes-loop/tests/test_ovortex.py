"""Tests for O-Vortex topic instance: schema, decisions, ingest."""

import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from ovortex.schema import init_topic_db
from ovortex.decisions import record_decision, query_decisions, get_decision, withdraw_decision
from ovortex.ingest import ingest_hall_lines, ingest_a2a_exchange, ingest_perception_facts


class TestSchema(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def test_init_creates_all_databases(self):
        conns = init_topic_db(self.tmpdir)
        self.assertIn("decisions", conns)
        self.assertIn("facts", conns)
        self.assertIn("exchanges", conns)
        for c in conns.values():
            c.close()

    def test_init_idempotent(self):
        init_topic_db(self.tmpdir)
        conns = init_topic_db(self.tmpdir)
        for c in conns.values():
            c.close()


class TestDecisions(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.conns = init_topic_db(self.tmpdir)
        self.db = self.conns["decisions"]

    def tearDown(self):
        for c in self.conns.values():
            c.close()
        shutil.rmtree(self.tmpdir)

    def test_record_and_get(self):
        did = record_decision(
            self.db,
            topic="api-design",
            seat="grokbot",
            what="Use REST for public API",
            why="Simpler caching, wider tooling",
            source_lines=[
                {"seat": "grokbot", "ts": "2026-10-26T10:00:00Z", "text": "REST is better for public APIs"},
                {"seat": "justin", "ts": "2026-10-26T10:01:00Z", "text": "agreed"},
            ],
            confidence=0.95,
        )
        decision = get_decision(self.db, did)
        self.assertIsNotNone(decision)
        self.assertEqual(decision["what"], "Use REST for public API")
        self.assertEqual(decision["seat"], "grokbot")
        self.assertEqual(len(decision["source_lines"]), 2)
        self.assertEqual(decision["confidence"], 0.95)
        self.assertEqual(decision["status"], "active")

    def test_query_by_topic(self):
        record_decision(self.db, "api-design", "grokbot", "Use REST", "reason1")
        record_decision(self.db, "api-design", "grokbot", "Version in URL", "reason2")
        record_decision(self.db, "other-topic", "grokbot", "Something else", "reason3")

        results = query_decisions(self.db, "api-design")
        self.assertEqual(len(results), 2)

    def test_query_by_seat(self):
        record_decision(self.db, "api-design", "grokbot", "d1", "r1")
        record_decision(self.db, "api-design", "claude-chat", "d2", "r2")

        results = query_decisions(self.db, "api-design", seat="grokbot")
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0]["seat"], "grokbot")

    def test_supersede(self):
        d1 = record_decision(self.db, "api-design", "grokbot", "Use GraphQL", "initial choice")
        d2 = record_decision(
            self.db, "api-design", "grokbot", "Use REST instead",
            "changed mind after discussion", supersedes=d1,
        )
        old = get_decision(self.db, d1)
        new = get_decision(self.db, d2)
        self.assertEqual(old["status"], "superseded")
        self.assertEqual(new["status"], "active")
        self.assertEqual(new["supersedes"], d1)

    def test_withdraw(self):
        did = record_decision(self.db, "api-design", "grokbot", "temp decision", "just testing")
        self.assertTrue(withdraw_decision(self.db, did))
        decision = get_decision(self.db, did)
        self.assertEqual(decision["status"], "withdrawn")

    def test_with_exchange_ids(self):
        did = record_decision(
            self.db,
            topic="api-design",
            seat="grokbot",
            what="Use REST",
            why="discussed in A2A",
            a2a_exchange_ids=["ex-001", "ex-002"],
        )
        decision = get_decision(self.db, did)
        self.assertEqual(decision["a2a_exchange_ids"], ["ex-001", "ex-002"])


class TestIngest(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.conns = init_topic_db(self.tmpdir)

    def tearDown(self):
        for c in self.conns.values():
            c.close()
        shutil.rmtree(self.tmpdir)

    def test_ingest_hall_lines(self):
        count = ingest_hall_lines(
            self.conns["decisions"],
            "api-design",
            [
                {"seat": "grokbot", "text": "I think REST is better"},
                {"seat": "justin", "text": "agreed, let's go with REST"},
            ],
        )
        self.assertEqual(count, 2)
        rows = self.conns["decisions"].execute(
            "SELECT * FROM hall_lines WHERE topic = 'api-design'"
        ).fetchall()
        self.assertEqual(len(rows), 2)

    def test_ingest_a2a_exchange(self):
        eid = ingest_a2a_exchange(
            self.conns["exchanges"],
            "api-design",
            {
                "from_seat": "grokbot",
                "to_seat": "claude-chat",
                "subject": "API decision",
                "content": "Let's use REST",
                "body_type": "decision",
            },
        )
        self.assertTrue(eid)
        rows = self.conns["exchanges"].execute(
            "SELECT * FROM exchanges WHERE topic = 'api-design'"
        ).fetchall()
        self.assertEqual(len(rows), 1)
        self.assertEqual(dict(rows[0])["body_type"], "decision")

    def test_ingest_perception_facts(self):
        facts = [
            {"id": "f-001", "type": "person", "position": [3, 1],
             "base_char": "@", "state": {"animate": True}, "confidence": 1.0},
            {"id": "f-002", "type": "wall", "position": [0, 0],
             "base_char": "#", "state": {}, "confidence": 1.0},
        ]
        count = ingest_perception_facts(
            self.conns["facts"], "world-state", facts, tick=42
        )
        self.assertEqual(count, 2)
        rows = self.conns["facts"].execute(
            "SELECT * FROM perception_facts WHERE topic = 'world-state'"
        ).fetchall()
        self.assertEqual(len(rows), 2)


class TestEndToEnd(unittest.TestCase):
    """Full flow: Hall lines → decision with traceability."""

    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()
        self.conns = init_topic_db(self.tmpdir)

    def tearDown(self):
        for c in self.conns.values():
            c.close()
        shutil.rmtree(self.tmpdir)

    def test_hall_lines_to_decision(self):
        lines = [
            {"seat": "grokbot", "text": "REST is simpler for public APIs",
             "timestamp": "2026-10-26T10:00:00Z"},
            {"seat": "justin", "text": "agreed, and better caching",
             "timestamp": "2026-10-26T10:01:00Z"},
            {"seat": "grokbot", "text": "decided: use REST for the public API",
             "timestamp": "2026-10-26T10:02:00Z"},
        ]
        ingest_hall_lines(self.conns["decisions"], "api-design", lines)

        eid = ingest_a2a_exchange(
            self.conns["exchanges"],
            "api-design",
            {
                "from_seat": "grokbot",
                "to_seat": "claude-chat",
                "subject": "API decision",
                "content": "Using REST for public API",
                "body_type": "decision",
            },
        )

        did = record_decision(
            self.conns["decisions"],
            topic="api-design",
            seat="grokbot",
            what="Use REST for the public API",
            why="Simpler caching, wider tooling. Agreed in Hall discussion.",
            source_lines=[dict(l) for l in lines],
            a2a_exchange_ids=[eid],
            confidence=0.95,
        )

        decision = get_decision(self.conns["decisions"], did)
        self.assertEqual(decision["what"], "Use REST for the public API")
        self.assertEqual(len(decision["source_lines"]), 3)
        self.assertEqual(len(decision["a2a_exchange_ids"]), 1)
        self.assertEqual(decision["source_lines"][0]["seat"], "grokbot")

        # Query: "Show me every decision grokbot made about api-design"
        results = query_decisions(
            self.conns["decisions"], "api-design", seat="grokbot"
        )
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0]["decision_id"], did)


if __name__ == "__main__":
    unittest.main()
