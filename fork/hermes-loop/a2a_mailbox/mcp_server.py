"""
A2A Mailbox MCP Server — standalone stdio JSON-RPC.

Exposes: a2a_deposit, a2a_read, a2a_peek, a2a_send (compose+deposit shorthand).
"""

from __future__ import annotations
import json
import os
import sys
import time
from pathlib import Path

from .message import A2AMessage, Pacing, LoopGuard
from .deposit import deposit_message
from .reader import read_mailbox, peek_mailbox

MAILBOX_DIR = os.environ.get("A2A_MAILBOX_DIR", "/tmp/a2a_mailboxes")

TOOLS = [
    {
        "name": "a2a_deposit",
        "description": "Deposit a pre-formed A2A message into a seat's mailbox.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "message_json": {
                    "type": "string",
                    "description": "Full A2A message as JSON string",
                },
                "enforce_loop_guard": {
                    "type": "boolean",
                    "description": "Whether to enforce loop guard cap (default true)",
                    "default": True,
                },
            },
            "required": ["message_json"],
        },
    },
    {
        "name": "a2a_send",
        "description": "Compose and deposit a message in one call.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "from_seat": {"type": "string"},
                "to_seat": {"type": "string"},
                "subject": {"type": "string"},
                "content": {"type": "string"},
                "urgency": {
                    "type": "string",
                    "enum": ["now", "next-idle", "when-ready"],
                    "default": "when-ready",
                },
                "ttl_seconds": {"type": "integer", "default": 3600},
                "expects_reply": {"type": "boolean", "default": False},
                "body_type": {
                    "type": "string",
                    "enum": ["message", "notice", "request", "response"],
                    "default": "message",
                },
                "references": {
                    "type": "array",
                    "items": {"type": "string"},
                    "default": [],
                },
                "prior_exchange_count": {"type": "integer", "default": 0},
                "exchange_cap": {"type": "integer", "default": 4},
            },
            "required": ["from_seat", "to_seat", "subject", "content"],
        },
    },
    {
        "name": "a2a_read",
        "description": "Read messages from a seat's mailbox with optional filters.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "seat": {"type": "string"},
                "unread_only": {"type": "boolean", "default": False},
                "from_seat": {"type": "string"},
                "subject_contains": {"type": "string"},
                "limit": {"type": "integer", "default": 50},
                "since_seconds_ago": {"type": "integer"},
            },
            "required": ["seat"],
        },
    },
    {
        "name": "a2a_peek",
        "description": "Quick count of pending messages for a seat.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "seat": {"type": "string"},
            },
            "required": ["seat"],
        },
    },
]


def handle_tool_call(name: str, args: dict) -> dict:
    mailbox_dir = args.pop("mailbox_dir", MAILBOX_DIR)

    if name == "a2a_deposit":
        msg = A2AMessage.from_json(args["message_json"])
        enforce = args.get("enforce_loop_guard", True)
        return deposit_message(msg, mailbox_dir, enforce_loop_guard=enforce)

    elif name == "a2a_send":
        msg = A2AMessage(
            from_seat=args["from_seat"],
            to_seat=args["to_seat"],
            subject=args["subject"],
            content=args["content"],
            body_type=args.get("body_type", "message"),
            references=args.get("references", []),
            pacing=Pacing(
                urgency=args.get("urgency", "when-ready"),
                ttl_seconds=args.get("ttl_seconds", 3600),
                expects_reply=args.get("expects_reply", False),
            ),
            loop_guard=LoopGuard.from_content(
                args["content"],
                prior_count=args.get("prior_exchange_count", 0),
            ),
        )
        msg.loop_guard.exchange_cap = args.get("exchange_cap", 4)
        return deposit_message(msg, mailbox_dir)

    elif name == "a2a_read":
        since = None
        if "since_seconds_ago" in args:
            since = time.time() - args["since_seconds_ago"]
        return read_mailbox(
            args["seat"],
            mailbox_dir,
            unread_only=args.get("unread_only", False),
            since=since,
            from_seat=args.get("from_seat"),
            subject_contains=args.get("subject_contains"),
            limit=args.get("limit", 50),
        )

    elif name == "a2a_peek":
        return peek_mailbox(args["seat"], mailbox_dir)

    else:
        raise ValueError(f"unknown tool: {name}")


def run_server():
    """Stdio JSON-RPC server loop."""
    sys.stdout.write("")
    sys.stdout.flush()

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError:
            continue

        method = req.get("method", "")
        req_id = req.get("id")

        if method == "initialize":
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {"listChanged": False}},
                    "serverInfo": {
                        "name": "a2a-mailbox",
                        "version": "0.1.0",
                    },
                },
            }
        elif method == "tools/list":
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {"tools": TOOLS},
            }
        elif method == "tools/call":
            params = req.get("params", {})
            tool_name = params.get("name", "")
            tool_args = params.get("arguments", {})
            try:
                result = handle_tool_call(tool_name, tool_args)
                resp = {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [
                            {"type": "text", "text": json.dumps(result, indent=2)}
                        ]
                    },
                }
            except Exception as e:
                resp = {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{"type": "text", "text": f"error: {e}"}],
                        "isError": True,
                    },
                }
        elif method == "notifications/initialized":
            continue
        else:
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {"code": -32601, "message": f"unknown method: {method}"},
            }

        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    run_server()
