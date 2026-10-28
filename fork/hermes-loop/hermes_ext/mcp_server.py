"""MCP server for the hermes_ext deliberate loop.

Runs as a standalone process, communicates over stdio JSON-RPC.
Any AI that can call MCP tools can use this.

The DB is the identity. One file, one individual, continuous history.
The session never ends until the AI decides to stop.

Usage:
    python -m hermes_ext --db /path/to/loop.db
    python -m hermes_ext --db /path/to/loop.db --goal my-goal
    python -m hermes_ext --db /path/to/loop.db --onnx /path/to/model.onnx
"""

from __future__ import annotations
import json
import sys
import argparse
import time
from pathlib import Path

from .schema import init_loop_db
from .goal_phases import PhaseManager, PhasedGoalState, PhaseSpec
from .tools import make_handlers, ALL_SCHEMAS


LOOP_NOTE_SCHEMA = {
    "name": "loop_note",
    "description": (
        "Write a free-form note to yourself. Not an insight, not an eval — "
        "just something you want to remember. Notes persist in the insight "
        "table tagged 'note' and surface in recovery briefs. Use this for "
        "context you don't want to lose: decisions, observations, reminders, "
        "anything worth keeping across restarts."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "text": {
                "type": "string",
                "description": "What you want to remember.",
            },
            "tags": {
                "type": "array",
                "items": {"type": "string"},
                "description": "Additional tags beyond 'note'.",
                "default": [],
            },
        },
        "required": ["text"],
    },
}


class HermesExtMCPServer:
    """MCP server wrapping the hermes_ext loop tools."""

    def __init__(self, db_path: str, goal_id: str = "default",
                 onnx_path: str = None):
        self.db_path = db_path
        self.goal_id = goal_id
        self.conn = init_loop_db(db_path)

        embedding_provider = None
        if onnx_path and Path(onnx_path).exists():
            try:
                from .embeddings import get_provider
                embedding_provider = get_provider(onnx_path)
            except Exception:
                pass

        self.pm = PhaseManager(self.conn, embedding_provider=embedding_provider)
        self.state = self._load_or_create_state()
        self.handlers = make_handlers(self.pm, self._get_goal_state)

        self._rpc_handlers = {
            "initialize": self._handle_initialize,
            "initialized": self._handle_initialized,
            "tools/list": self._handle_tools_list,
            "tools/call": self._handle_tools_call,
        }

    def _get_goal_state(self):
        return (self.goal_id, self.state)

    def _load_or_create_state(self) -> PhasedGoalState:
        """Load state from DB or create a fresh one."""
        phases = self.pm.get_phases(self.goal_id)
        if phases:
            specs = [PhaseSpec(name=p.name, criteria=p.criteria, gates=p.gates)
                     for p in phases]
            active_idx = 0
            for p in phases:
                if p.status == "active":
                    active_idx = p.phase_index
                    break
            cycles = self.pm.get_cycles(self.goal_id, limit=1)
            cycle_count = cycles[0]["cycle_num"] if cycles else 0
            pivot_cycles = self.conn.execute(
                "SELECT COUNT(*) FROM loop_cycles WHERE goal_id = ? AND step = 'pivot'",
                (self.goal_id,),
            ).fetchone()[0]
            last_activity = 0.0
            if cycles:
                last_activity = cycles[0].get("timestamp", 0.0)
            return PhasedGoalState(
                phases=specs,
                current_phase_index=active_idx,
                cycle_count=cycle_count,
                pivot_count=pivot_cycles,
                last_activity_time=last_activity,
            )
        return PhasedGoalState()

    def run(self):
        """Read JSON-RPC from stdin, write responses to stdout."""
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

        if method in self._rpc_handlers:
            result = self._rpc_handlers[method](params)
            if msg_id is not None:
                return {"jsonrpc": "2.0", "id": msg_id, "result": result}
            return None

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
                "version": "0.2.0",
            },
            "capabilities": {
                "tools": {"listChanged": False},
            },
        }

    def _handle_initialized(self, params: dict) -> None:
        return None

    def _handle_tools_list(self, params: dict) -> dict:
        tools = []
        for schema in ALL_SCHEMAS:
            tools.append({
                "name": schema["name"],
                "description": schema["description"],
                "inputSchema": schema["input_schema"],
            })
        tools.append({
            "name": LOOP_NOTE_SCHEMA["name"],
            "description": LOOP_NOTE_SCHEMA["description"],
            "inputSchema": LOOP_NOTE_SCHEMA["input_schema"],
        })
        return {"tools": tools}

    def _handle_tools_call(self, params: dict) -> dict:
        name = params.get("name", "")
        args = params.get("arguments", {})

        try:
            if name == "loop_note":
                result = self._handle_note(args)
            elif name in self.handlers:
                result = self.handlers[name](args)
            else:
                result = {"error": f"Unknown tool: {name}"}
            return {
                "content": [{"type": "text", "text": json.dumps(result, indent=2)}],
            }
        except Exception as e:
            return {
                "content": [{"type": "text", "text": json.dumps({"error": str(e)})}],
                "isError": True,
            }

    def _handle_note(self, args: dict) -> dict:
        """Free-form notes mode."""
        from .goal_phases import InsightRecord
        text = args.get("text", "")
        if not text:
            return {"error": "Note text is required."}
        tags = list(set(["note"] + args.get("tags", [])))
        phase_name = self.state.current_phase.name if self.state.current_phase else ""
        record = InsightRecord(
            goal_id=self.goal_id,
            phase_name=phase_name,
            insight=text,
            tags=tags,
            is_live=True,
        )
        self.pm.record_insight(record)
        return {
            "noted": True,
            "text": text,
            "tags": tags,
            "phase": phase_name,
        }


def main():
    parser = argparse.ArgumentParser(
        description="Hermes Loop Engine MCP Server (hermes_ext)",
    )
    parser.add_argument(
        "--db", default="loop.db",
        help="Path to SQLite database. This is the identity — one file, one individual.",
    )
    parser.add_argument(
        "--goal", default="default",
        help="Goal ID to operate on. Defaults to 'default'.",
    )
    parser.add_argument(
        "--onnx", default=None,
        help="Path to ONNX model file for embedding-powered insight search.",
    )
    args = parser.parse_args()

    server = HermesExtMCPServer(
        db_path=args.db,
        goal_id=args.goal,
        onnx_path=args.onnx,
    )
    server.run()


if __name__ == "__main__":
    main()
