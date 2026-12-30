"""
MCP server for the deliberate loop engine.

Runs as a standalone process, communicates over stdio JSON-RPC.
Any AI that can call MCP tools can use this.

Usage:
    python -m loop_engine.mcp_server --db /path/to/loop.db
"""

from __future__ import annotations
import json
import sys
import argparse
from dataclasses import asdict
from pathlib import Path
from .manager import LoopManager
from .tools import TOOL_SCHEMAS


class MCPServer:
    """Minimal MCP server over stdio."""

    def __init__(self, db_path: str):
        self.mgr = LoopManager(db_path)
        self._handlers = {
            "initialize": self._handle_initialize,
            "tools/list": self._handle_tools_list,
            "tools/call": self._handle_tools_call,
        }

    def run(self):
        """Read JSON-RPC messages from stdin, write responses to stdout."""
        for line in sys.stdin:
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
                response = self._dispatch(msg)
                if response is not None:
                    sys.stdout.write(json.dumps(response) + "\n")
                    sys.stdout.flush()
            except Exception as e:
                error_resp = {
                    "jsonrpc": "2.0",
                    "id": msg.get("id") if isinstance(msg, dict) else None,
                    "error": {"code": -32603, "message": str(e)},
                }
                sys.stdout.write(json.dumps(error_resp) + "\n")
                sys.stdout.flush()

    def _dispatch(self, msg: dict) -> dict | None:
        method = msg.get("method", "")
        msg_id = msg.get("id")
        params = msg.get("params", {})

        if method in self._handlers:
            result = self._handlers[method](params)
            if msg_id is not None:
                return {"jsonrpc": "2.0", "id": msg_id, "result": result}
            return None

        # Notifications we don't handle
        if msg_id is not None:
            return {
                "jsonrpc": "2.0", "id": msg_id,
                "error": {"code": -32601, "message": f"Unknown method: {method}"},
            }
        return None

    def _handle_initialize(self, params: dict) -> dict:
        return {
            "protocolVersion": "2024-11-05",
            "serverInfo": {
                "name": "hermes-loop",
                "version": "0.1.0",
            },
            "capabilities": {
                "tools": {"listChanged": False},
            },
        }

    def _handle_tools_list(self, params: dict) -> dict:
        tools = []
        for name, schema in TOOL_SCHEMAS.items():
            tools.append({
                "name": schema["name"],
                "description": schema["description"],
                "inputSchema": schema["parameters"],
            })
        # Extra tools exposed via MCP
        tools.extend([
            {
                "name": "loop_create_plan",
                "description": (
                    "Create a new master plan with ordered phases. "
                    "Define your phases upfront — they chain automatically on pass."
                ),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "goal": {"type": "string", "description": "The overall goal."},
                        "phases": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "name": {"type": "string"},
                                    "goal": {"type": "string"},
                                    "pass_criteria": {
                                        "type": "array",
                                        "items": {"type": "string"},
                                    },
                                    "gates": {
                                        "type": "array",
                                        "items": {"type": "string"},
                                    },
                                },
                                "required": ["name", "goal", "pass_criteria"],
                            },
                        },
                    },
                    "required": ["goal", "phases"],
                },
            },
            {
                "name": "loop_record_verdict",
                "description": (
                    "Record a verdict on the current phase. The AI judges its own work. "
                    "Verdicts: advance (criteria met, move to next phase), "
                    "continue (not done, keep iterating), pivot (change approach), "
                    "blocked (can't proceed)."
                ),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "plan_id": {"type": "string"},
                        "verdict": {
                            "type": "string",
                            "enum": ["advance", "continue", "pivot", "blocked"],
                        },
                        "reasoning": {"type": "string", "description": "Why this verdict."},
                        "ai_agrees": {"type": "boolean"},
                        "ai_disagreement": {"type": "string"},
                    },
                    "required": ["plan_id", "verdict", "reasoning"],
                },
            },
            {
                "name": "loop_history",
                "description": "View cycle history for a plan or phase.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "plan_id": {"type": "string"},
                        "phase_id": {"type": "string"},
                        "limit": {"type": "integer", "default": 20},
                    },
                    "required": ["plan_id"],
                },
            },
            {
                "name": "loop_restart_context",
                "description": (
                    "Get full restart recovery context for a plan. "
                    "Call this after a restart to see where you left off."
                ),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "plan_id": {"type": "string"},
                    },
                    "required": ["plan_id"],
                },
            },
            {
                "name": "loop_run_gates",
                "description": "Run deterministic gates for the current phase.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "plan_id": {"type": "string"},
                    },
                    "required": ["plan_id"],
                },
            },
        ])
        return {"tools": tools}

    def _handle_tools_call(self, params: dict) -> dict:
        name = params.get("name", "")
        args = params.get("arguments", {})

        try:
            result = self._call_tool(name, args)
            return {
                "content": [{"type": "text", "text": json.dumps(result, indent=2)}],
            }
        except Exception as e:
            return {
                "content": [{"type": "text", "text": json.dumps({"error": str(e)})}],
                "isError": True,
            }

    def _call_tool(self, name: str, args: dict) -> dict:
        if name == "loop_eval":
            return self.mgr.eval(
                args["plan_id"], args["observations"],
                args.get("blockers"), args.get("confidence"),
            )
        elif name == "loop_plan":
            return self.mgr.plan(
                args["plan_id"], args["action"], args["reasoning"],
                args.get("success_criterion"),
            )
        elif name == "loop_status":
            return self.mgr.status(args.get("plan_id"))
        elif name == "loop_pivot":
            return self.mgr.pivot(
                args["plan_id"], args["reason"], args.get("new_approach"),
            )
        elif name == "loop_create_plan":
            return asdict(self.mgr.create_plan(args["goal"], args["phases"]))
        elif name == "loop_record_verdict":
            return self.mgr.record_verdict(
                args["plan_id"], args["verdict"], args["reasoning"],
                ai_agrees=args.get("ai_agrees"),
                ai_disagreement=args.get("ai_disagreement"),
            )
        elif name == "loop_history":
            return {"history": self.mgr.history(
                args["plan_id"], args.get("phase_id"), args.get("limit", 20),
            )}
        elif name == "loop_restart_context":
            return {"context": self.mgr.restart_context(args["plan_id"])}
        elif name == "loop_run_gates":
            return self.mgr.run_gates(args["plan_id"])
        else:
            return {"error": f"unknown tool: {name}"}


def main():
    parser = argparse.ArgumentParser(description="Hermes Loop Engine MCP Server")
    parser.add_argument("--db", default="loop_state.db", help="Path to sqlite database")
    args = parser.parse_args()

    server = MCPServer(args.db)
    server.run()


if __name__ == "__main__":
    main()
