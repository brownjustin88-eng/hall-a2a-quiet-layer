"""Tests for A2A mailbox: message, deposit, reader."""

import json
import os
import shutil
import tempfile
import time
import unittest

import sys
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from a2a_mailbox.message import A2AMessage, Pacing, LoopGuard
from a2a_mailbox.deposit import deposit_message
from a2a_mailbox.reader import read_mailbox, peek_mailbox


class TestMessage(unittest.TestCase):
    def test_roundtrip_json(self):
        msg = A2AMessage(
            from_seat="agent-alpha",
            to_seat="agent-beta",
            subject="hello",
            content="first contact",
        )
        js = msg.to_json()
        parsed = A2AMessage.from_json(js)
        self.assertEqual(parsed.from_seat, "agent-alpha")
        self.assertEqual(parsed.to_seat, "agent-beta")
        self.assertEqual(parsed.subject, "hello")
        self.assertEqual(parsed.content, "first contact")
        self.assertEqual(parsed.kind, "a2a")

    def test_validate_missing_seats(self):
        msg = A2AMessage()
        errors = msg.validate()
        self.assertIn("missing from_seat", errors)
        self.assertIn("missing to_seat", errors)

    def test_validate_bad_urgency(self):
        msg = A2AMessage(from_seat="a", to_seat="b")
        msg.pacing.urgency = "RIGHT_NOW"
        errors = msg.validate()
        self.assertTrue(any("urgency" in e for e in errors))

    def test_loop_guard_from_content(self):
        lg = LoopGuard.from_content("test content", prior_count=2)
        self.assertEqual(len(lg.novelty_hash), 16)
        self.assertEqual(lg.prior_exchange_count, 2)

    def test_loop_guard_cap(self):
        lg = LoopGuard(prior_exchange_count=4, exchange_cap=4)
        self.assertTrue(lg.would_exceed_cap())
        lg2 = LoopGuard(prior_exchange_count=3, exchange_cap=4)
        self.assertFalse(lg2.would_exceed_cap())


class TestDeposit(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def test_deposit_creates_file(self):
        msg = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="test",
            content="hello beta",
        )
        receipt = deposit_message(msg, self.tmpdir)
        self.assertEqual(receipt["status"], "deposited")
        self.assertEqual(receipt["to_seat"], "beta")
        mailbox_path = os.path.join(self.tmpdir, "beta.jsonl")
        self.assertTrue(os.path.exists(mailbox_path))
        with open(mailbox_path) as f:
            lines = f.readlines()
        self.assertEqual(len(lines), 1)
        parsed = json.loads(lines[0])
        self.assertEqual(parsed["body"]["content"], "hello beta")

    def test_deposit_appends(self):
        for i in range(3):
            msg = A2AMessage(
                from_seat="alpha",
                to_seat="beta",
                subject=f"msg-{i}",
                content=f"content-{i}",
            )
            deposit_message(msg, self.tmpdir)
        with open(os.path.join(self.tmpdir, "beta.jsonl")) as f:
            lines = f.readlines()
        self.assertEqual(len(lines), 3)

    def test_deposit_rejects_invalid(self):
        msg = A2AMessage(to_seat="beta")  # missing from_seat
        with self.assertRaises(ValueError):
            deposit_message(msg, self.tmpdir)

    def test_loop_guard_blocks_excess(self):
        msg = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="ping",
            content="again",
            loop_guard=LoopGuard(prior_exchange_count=5, exchange_cap=4),
        )
        with self.assertRaises(ValueError) as ctx:
            deposit_message(msg, self.tmpdir)
        self.assertIn("loop guard", str(ctx.exception))

    def test_loop_guard_bypass(self):
        msg = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="override",
            content="forced",
            loop_guard=LoopGuard(prior_exchange_count=10, exchange_cap=4),
        )
        receipt = deposit_message(msg, self.tmpdir, enforce_loop_guard=False)
        self.assertEqual(receipt["status"], "deposited")

    def test_short_ttl_warning(self):
        msg = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="urgent",
            content="quick",
            pacing=Pacing(ttl_seconds=30),
        )
        receipt = deposit_message(msg, self.tmpdir)
        self.assertIn("warnings", receipt)


class TestReader(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def _deposit(self, from_seat, to_seat, subject, content, **kwargs):
        msg = A2AMessage(
            from_seat=from_seat,
            to_seat=to_seat,
            subject=subject,
            content=content,
            **kwargs,
        )
        return deposit_message(msg, self.tmpdir)

    def test_read_empty_mailbox(self):
        result = read_mailbox("nobody", self.tmpdir)
        self.assertEqual(result["count"], 0)
        self.assertEqual(result["messages"], [])

    def test_read_deposited_messages(self):
        self._deposit("alpha", "beta", "s1", "c1")
        self._deposit("gamma", "beta", "s2", "c2")
        result = read_mailbox("beta", self.tmpdir)
        self.assertEqual(result["count"], 2)
        subjects = [m["body"]["subject"] for m in result["messages"]]
        self.assertEqual(subjects, ["s1", "s2"])

    def test_filter_by_from_seat(self):
        self._deposit("alpha", "beta", "s1", "c1")
        self._deposit("gamma", "beta", "s2", "c2")
        result = read_mailbox("beta", self.tmpdir, from_seat="gamma")
        self.assertEqual(result["count"], 1)
        self.assertEqual(result["messages"][0]["from_seat"], "gamma")

    def test_filter_by_subject(self):
        self._deposit("alpha", "beta", "urgent: fix bug", "c1")
        self._deposit("alpha", "beta", "weekly update", "c2")
        result = read_mailbox("beta", self.tmpdir, subject_contains="urgent")
        self.assertEqual(result["count"], 1)

    def test_limit(self):
        for i in range(10):
            self._deposit("alpha", "beta", f"s{i}", f"c{i}")
        result = read_mailbox("beta", self.tmpdir, limit=3)
        self.assertEqual(result["count"], 3)

    def test_expired_messages_purged(self):
        msg = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="old",
            content="expired",
            timestamp=time.time() - 7200,
            pacing=Pacing(ttl_seconds=3600),
        )
        deposit_message(msg, self.tmpdir)
        self._deposit("gamma", "beta", "fresh", "still valid")
        result = read_mailbox("beta", self.tmpdir, purge_expired=True)
        self.assertEqual(result["count"], 1)
        self.assertEqual(result["expired_purged"], 1)
        self.assertEqual(result["messages"][0]["body"]["subject"], "fresh")

    def test_unread_only(self):
        self._deposit("alpha", "beta", "first", "c1")
        read_mailbox("beta", self.tmpdir, mark_read=True)
        self._deposit("alpha", "beta", "second", "c2")
        result = read_mailbox("beta", self.tmpdir, unread_only=True)
        self.assertEqual(result["count"], 1)
        self.assertEqual(result["messages"][0]["body"]["subject"], "second")

    def test_peek_mailbox(self):
        self._deposit("alpha", "beta", "s1", "c1")
        self._deposit("gamma", "beta", "s2", "c2")
        result = peek_mailbox("beta", self.tmpdir)
        self.assertEqual(result["pending"], 2)

    def test_peek_empty(self):
        result = peek_mailbox("nobody", self.tmpdir)
        self.assertEqual(result["pending"], 0)


class TestMultiSeat(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.tmpdir)

    def test_separate_mailboxes(self):
        for seat in ["alpha", "beta", "gamma"]:
            msg = A2AMessage(
                from_seat="system",
                to_seat=seat,
                subject=f"hello {seat}",
                content=f"welcome {seat}",
            )
            deposit_message(msg, self.tmpdir)

        for seat in ["alpha", "beta", "gamma"]:
            result = read_mailbox(seat, self.tmpdir)
            self.assertEqual(result["count"], 1)
            self.assertEqual(
                result["messages"][0]["body"]["subject"], f"hello {seat}"
            )

    def test_exchange_with_loop_guard_increment(self):
        """Simulate a 3-round exchange between two agents, tracking loop guard."""
        for round_num in range(3):
            msg_a = A2AMessage(
                from_seat="alpha",
                to_seat="beta",
                subject=f"round-{round_num}",
                content=f"alpha says {round_num}",
                loop_guard=LoopGuard(
                    prior_exchange_count=round_num * 2, exchange_cap=8
                ),
            )
            deposit_message(msg_a, self.tmpdir)

            msg_b = A2AMessage(
                from_seat="beta",
                to_seat="alpha",
                subject=f"re: round-{round_num}",
                content=f"beta replies {round_num}",
                loop_guard=LoopGuard(
                    prior_exchange_count=round_num * 2 + 1, exchange_cap=8
                ),
            )
            deposit_message(msg_b, self.tmpdir)

        alpha_mail = read_mailbox("alpha", self.tmpdir)
        beta_mail = read_mailbox("beta", self.tmpdir)
        self.assertEqual(alpha_mail["count"], 3)
        self.assertEqual(beta_mail["count"], 3)

        # Round 4 should be blocked by loop guard (count=6, cap=4)
        msg_blocked = A2AMessage(
            from_seat="alpha",
            to_seat="beta",
            subject="round-3",
            content="alpha says 3",
            loop_guard=LoopGuard(prior_exchange_count=6, exchange_cap=4),
        )
        with self.assertRaises(ValueError):
            deposit_message(msg_blocked, self.tmpdir)


if __name__ == "__main__":
    unittest.main()
