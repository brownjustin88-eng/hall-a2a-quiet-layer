"""A2A mailbox: deposit and reader for the quiet layer."""
from .deposit import deposit_message
from .reader import read_mailbox
from .message import A2AMessage, Pacing, LoopGuard

__all__ = ["deposit_message", "read_mailbox", "A2AMessage", "Pacing", "LoopGuard"]
