"""
A2A message shape — matches A2A_PACING_DESIGN.md section 2.

One JSON object per message. Fields follow the design doc:
kind, pacing (urgency, ttl, expects_reply), body (type, subject,
content, references), loop_guard (novelty_hash, prior_exchange_count).
"""

from __future__ import annotations
import hashlib
import re
import json
import time
import uuid
from dataclasses import dataclass, field, asdict
from typing import Optional


SEAT_NAME_RE = re.compile(r"^[a-z][a-z0-9-]*$")


@dataclass
class Pacing:
    urgency: str = "when-ready"       # now | next-idle | when-ready
    ttl_seconds: int = 3600
    expects_reply: bool = False

    def validate(self) -> list[str]:
        errors = []
        if self.urgency not in ("now", "next-idle", "when-ready"):
            errors.append(f"invalid urgency: {self.urgency}")
        if self.ttl_seconds < 0:
            errors.append(f"negative ttl: {self.ttl_seconds}")
        return errors


@dataclass
class LoopGuard:
    novelty_hash: str = ""
    prior_exchange_count: int = 0
    exchange_cap: int = 4

    @classmethod
    def from_content(cls, content: str, prior_count: int = 0) -> LoopGuard:
        h = hashlib.sha256(content.encode()).hexdigest()[:16]
        return cls(novelty_hash=h, prior_exchange_count=prior_count)

    def would_exceed_cap(self) -> bool:
        return self.prior_exchange_count >= self.exchange_cap


@dataclass
class A2AMessage:
    id: str = field(default_factory=lambda: uuid.uuid4().hex[:12])
    timestamp: float = field(default_factory=time.time)
    from_seat: str = ""
    to_seat: str = ""
    kind: str = "a2a"
    pacing: Pacing = field(default_factory=Pacing)
    body_type: str = "message"         # message | notice | request | response
    subject: str = ""
    content: str = ""
    references: list[str] = field(default_factory=list)
    loop_guard: LoopGuard = field(default_factory=LoopGuard)

    def to_json(self) -> str:
        d = {
            "id": self.id,
            "timestamp": self.timestamp,
            "from_seat": self.from_seat,
            "to_seat": self.to_seat,
            "kind": self.kind,
            "pacing": asdict(self.pacing),
            "body": {
                "type": self.body_type,
                "subject": self.subject,
                "content": self.content,
                "references": self.references,
            },
            "loop_guard": asdict(self.loop_guard),
        }
        return json.dumps(d)

    @classmethod
    def from_json(cls, text: str) -> A2AMessage:
        d = json.loads(text)
        pacing = Pacing(**d.get("pacing", {}))
        lg = LoopGuard(**d.get("loop_guard", {}))
        body = d.get("body", {})
        return cls(
            id=d.get("id", ""),
            timestamp=d.get("timestamp", 0),
            from_seat=d.get("from_seat", ""),
            to_seat=d.get("to_seat", ""),
            kind=d.get("kind", "a2a"),
            pacing=pacing,
            body_type=body.get("type", "message"),
            subject=body.get("subject", ""),
            content=body.get("content", ""),
            references=body.get("references", []),
            loop_guard=lg,
        )

    def validate(self) -> list[str]:
        errors = []
        if not self.from_seat:
            errors.append("missing from_seat")
        elif not SEAT_NAME_RE.match(self.from_seat):
            errors.append(f"from_seat must be lowercase-with-hyphens: {self.from_seat}")
        if not self.to_seat:
            errors.append("missing to_seat")
        elif not SEAT_NAME_RE.match(self.to_seat):
            errors.append(f"to_seat must be lowercase-with-hyphens: {self.to_seat}")
        if self.kind != "a2a":
            errors.append(f"invalid kind: {self.kind}")
        errors.extend(self.pacing.validate())
        return errors
