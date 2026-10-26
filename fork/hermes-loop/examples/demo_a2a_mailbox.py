"""
Demo: A2A mailbox deposit and reader.

Simulates two agents exchanging messages through the quiet layer,
with pacing, TTL expiry, loop guard enforcement, and unread tracking.
"""

import os
import sys
import shutil
import tempfile
import time

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from a2a_mailbox.message import A2AMessage, Pacing, LoopGuard
from a2a_mailbox.deposit import deposit_message
from a2a_mailbox.reader import read_mailbox, peek_mailbox


def main():
    mailbox_dir = tempfile.mkdtemp(prefix="a2a_demo_")
    print(f"=== A2A Mailbox Demo ===")
    print(f"Mailbox dir: {mailbox_dir}\n")

    # --- Round 1: Alpha sends a request to Beta ---
    print("--- Round 1: Alpha → Beta (request) ---")
    msg1 = A2AMessage(
        from_seat="agent-alpha",
        to_seat="agent-beta",
        subject="API design question",
        content="Should we use REST or GraphQL for the new service?",
        body_type="request",
        pacing=Pacing(urgency="next-idle", expects_reply=True, ttl_seconds=3600),
        loop_guard=LoopGuard.from_content(
            "Should we use REST or GraphQL for the new service?", prior_count=0
        ),
    )
    r1 = deposit_message(msg1, mailbox_dir)
    print(f"  Deposited: {r1['id']} → {r1['to_seat']}")

    # --- Beta checks mailbox ---
    print("\n--- Beta peeks at mailbox ---")
    peek = peek_mailbox("agent-beta", mailbox_dir)
    print(f"  Pending messages: {peek['pending']}")

    print("\n--- Beta reads mailbox ---")
    inbox = read_mailbox("agent-beta", mailbox_dir)
    for m in inbox["messages"]:
        print(f"  [{m['body']['type']}] {m['from_seat']}: {m['body']['subject']}")
        print(f"    Content: {m['body']['content']}")
        print(f"    Urgency: {m['pacing']['urgency']}, TTL: {m['pacing']['ttl_seconds']}s")

    # --- Round 2: Beta responds ---
    print("\n--- Round 2: Beta → Alpha (response) ---")
    msg2 = A2AMessage(
        from_seat="agent-beta",
        to_seat="agent-alpha",
        subject="RE: API design question",
        content="REST for the public API — simpler caching, wider tooling. GraphQL for internal dashboard queries.",
        body_type="response",
        references=[msg1.id],
        pacing=Pacing(urgency="when-ready", ttl_seconds=7200),
        loop_guard=LoopGuard.from_content(
            "REST for the public API", prior_count=1
        ),
    )
    r2 = deposit_message(msg2, mailbox_dir)
    print(f"  Deposited: {r2['id']} → {r2['to_seat']}")

    # --- Alpha reads response ---
    print("\n--- Alpha reads mailbox ---")
    alpha_inbox = read_mailbox("agent-alpha", mailbox_dir)
    for m in alpha_inbox["messages"]:
        print(f"  [{m['body']['type']}] {m['from_seat']}: {m['body']['subject']}")
        print(f"    Content: {m['body']['content']}")
        print(f"    References: {m['body']['references']}")

    # --- Round 3: Alpha follows up ---
    print("\n--- Round 3: Alpha → Beta (follow-up) ---")
    msg3 = A2AMessage(
        from_seat="agent-alpha",
        to_seat="agent-beta",
        subject="RE: API design question",
        content="Agreed on REST. Should we version in the URL or header?",
        body_type="message",
        references=[msg1.id, msg2.id],
        pacing=Pacing(urgency="when-ready"),
        loop_guard=LoopGuard.from_content(
            "Agreed on REST. Should we version in the URL or header?", prior_count=2
        ),
    )
    r3 = deposit_message(msg3, mailbox_dir)
    print(f"  Deposited: {r3['id']} → {r3['to_seat']}")

    # --- Beta reads only unread ---
    print("\n--- Beta reads unread only ---")
    beta_unread = read_mailbox("agent-beta", mailbox_dir, unread_only=True)
    print(f"  Unread count: {beta_unread['count']}")
    for m in beta_unread["messages"]:
        print(f"  [{m['body']['type']}] {m['body']['subject']}: {m['body']['content']}")

    # --- TTL expiry demo ---
    print("\n--- TTL expiry demo ---")
    expired_msg = A2AMessage(
        from_seat="agent-gamma",
        to_seat="agent-beta",
        subject="flash sale",
        content="50% off — act now!",
        timestamp=time.time() - 120,
        pacing=Pacing(urgency="now", ttl_seconds=60),
    )
    deposit_message(expired_msg, mailbox_dir)
    beta_after = read_mailbox("agent-beta", mailbox_dir, purge_expired=True)
    print(f"  Messages after purge: {beta_after['count']} (expired purged: {beta_after['expired_purged']})")

    # --- Loop guard demo ---
    print("\n--- Loop guard demo ---")
    runaway_msg = A2AMessage(
        from_seat="agent-alpha",
        to_seat="agent-beta",
        subject="ping",
        content="are you there?",
        loop_guard=LoopGuard(prior_exchange_count=5, exchange_cap=4),
    )
    try:
        deposit_message(runaway_msg, mailbox_dir)
    except ValueError as e:
        print(f"  Blocked: {e}")

    # --- Filter demo ---
    print("\n--- Filter demo ---")
    for i in range(5):
        deposit_message(
            A2AMessage(
                from_seat="system",
                to_seat="agent-delta",
                subject=f"log entry {i}",
                content=f"event {i} occurred",
            ),
            mailbox_dir,
        )
    deposit_message(
        A2AMessage(
            from_seat="agent-alpha",
            to_seat="agent-delta",
            subject="urgent: deploy failed",
            content="rollback needed",
            pacing=Pacing(urgency="now"),
        ),
        mailbox_dir,
    )
    urgent = read_mailbox("agent-delta", mailbox_dir, subject_contains="urgent")
    print(f"  Urgent messages for delta: {urgent['count']}")
    from_system = read_mailbox("agent-delta", mailbox_dir, from_seat="system")
    print(f"  System messages for delta: {from_system['count']}")

    # Cleanup
    shutil.rmtree(mailbox_dir)
    print(f"\n=== Demo complete. All tests exercised. ===")


if __name__ == "__main__":
    main()
