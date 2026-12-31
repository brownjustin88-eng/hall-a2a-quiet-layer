"""MCP server for the hermes_ext deliberate loop.

Runs as a standalone process, communicates over stdio JSON-RPC.
Any AI that can call MCP tools can use this.

The DB is the identity. One file, one individual, continuous history.
The session never ends until the AI decides to stop.

Usage:
    python -m hermes_ext --db /path/to/loop.db
    python -m hermes_ext --db /path/to/loop.db --goal my-goal
    python -m hermes_ext --db /path/to/loop.db --onnx /path/to/model.onnx
    python -m hermes_ext --registry /path/to/registry.json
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
from .registry import Registry, Project

# Vortex decision system
VORTEX_AVAILABLE = False
try:
    from ovortex.decisions import record_decision, query_decisions, get_decision, withdraw_decision
    from ovortex.schema import init_topic_db, DECISIONS_SCHEMA
    VORTEX_AVAILABLE = True
except ImportError:
    pass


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

LOOP_PROJECTS_SCHEMA = {
    "name": "loop_projects",
    "description": (
        "Manage the project registry. Each project is its own identity — "
        "its own DB, its own o-vortex, its own git repo. "
        "Actions: list, get, add, remove, switch."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "enum": ["list", "get", "add", "remove", "switch"],
                "description": "What to do.",
            },
            "name": {
                "type": "string",
                "description": "Project name (for get/add/remove/switch).",
            },
            "db_path": {
                "type": "string",
                "description": "Path to project DB (for add).",
            },
            "vortex_url": {
                "type": "string",
                "description": "O-Vortex URL (for add).",
            },
            "git_repo": {
                "type": "string",
                "description": "Git repo (for add).",
            },
            "goal_id": {
                "type": "string",
                "description": "Goal ID within the project (for add).",
            },
            "description": {
                "type": "string",
                "description": "Project description (for add).",
            },
            "tags": {
                "type": "array",
                "items": {"type": "string"},
                "description": "Tags (for add, or filter for list).",
            },
        },
        "required": ["action"],
    },
}



LOOP_DECISION_SCHEMA = {
    "name": "loop_decision",
    "description": (
        "Record, query, get, or withdraw decisions from the o-vortex conscious "
        "decision list. Decisions are durable records of what was decided, why, "
        "with confidence and provenance. Each project can have its own vortex. "
        "Actions: record, query, get, withdraw."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "enum": ["record", "query", "get", "withdraw"],
                "description": "What to do.",
            },
            "topic": {
                "type": "string",
                "description": "Decision topic (for record/query).",
            },
            "seat": {
                "type": "string",
                "description": "Who is deciding — the seat name (for record, optional for query filter).",
            },
            "what": {
                "type": "string",
                "description": "What was decided (for record).",
            },
            "why": {
                "type": "string",
                "description": "Why this decision was made (for record).",
            },
            "confidence": {
                "type": "number",
                "description": "Confidence 0.0-1.0 (for record, default 1.0).",
                "default": 1.0,
            },
            "supersedes": {
                "type": "string",
                "description": "Decision ID this supersedes (for record).",
            },
            "decision_id": {
                "type": "string",
                "description": "Decision ID (for get/withdraw).",
            },
            "status": {
                "type": "string",
                "enum": ["active", "superseded", "withdrawn"],
                "description": "Filter by status (for query, default 'active').",
                "default": "active",
            },
            "limit": {
                "type": "integer",
                "description": "Max results (for query, default 50).",
                "default": 50,
            },
        },
        "required": ["action"],
    },
}


LOOP_VERIFY_SCHEMA = {
    "name": "loop_verify",
    "description": (
        "Run the sovereign-shtuka verification suite. Tests exact arithmetic "
        "over Z[phi, sqrt(2)]: ring operations, CRT prime-channel classification, "
        "Goertzel spectral analysis, graph propagation, Block C trit readout, "
        "and the full end-to-end pipeline. Returns pass/fail counts and details. "
        "Actions: run_all (full suite), run_lib (unit tests only), run_integration "
        "(end-to-end pipeline tests), status (last run results)."
    ),
    "input_schema": {
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "enum": ["run_all", "run_lib", "run_integration", "status"],
                "description": "Which tests to run or query.",
            },
            "module": {
                "type": "string",
                "description": "Optional: run only tests for this module (e.g. zfractional4, goertzel, prime_spectrum).",
            },
        },
        "required": ["action"],
    },
}

class HermesExtMCPServer:
    """MCP server wrapping the hermes_ext loop tools."""

    def __init__(self, db_path: str, goal_id: str = "default",
                 onnx_path: str = None, registry_path: str = None,
                 vortex_dir: str = None):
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

        self.registry = None
        self.registry_path = registry_path
        if registry_path:
            self.registry = Registry.load(registry_path)

        self.vortex_conn = None
        self.vortex_dir = vortex_dir
        if vortex_dir and VORTEX_AVAILABLE:
            self._init_vortex(vortex_dir)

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

    def _switch_project(self, project: Project) -> dict:
        """Switch to a different project's DB and goal."""
        self.conn.close()
        self.db_path = project.db_path
        self.goal_id = project.goal_id or "default"
        self.conn = init_loop_db(project.db_path)
        self.pm = PhaseManager(self.conn)
        self.state = self._load_or_create_state()
        self.handlers = make_handlers(self.pm, self._get_goal_state)
        # Reconnect vortex if project specifies a local vortex dir
        if project.vortex_url and VORTEX_AVAILABLE:
            if self.vortex_conn:
                self.vortex_conn.close()
            self._init_vortex(project.vortex_url)

        context = self.pm.restart_context(self.goal_id, self.state)
        return {
            "switched": True,
            "project": project.name,
            "db_path": project.db_path,
            "goal_id": self.goal_id,
            "vortex_dir": project.vortex_url or None,
            "restart_context": context,
        }

    def _init_vortex(self, vortex_dir: str):
        """Open or create the vortex decisions database."""
        from pathlib import Path
        vdir = Path(vortex_dir)
        vdir.mkdir(parents=True, exist_ok=True)
        import sqlite3
        db_path = vdir / "decisions.db"
        self.vortex_conn = sqlite3.connect(str(db_path))
        self.vortex_conn.execute("PRAGMA journal_mode=WAL")
        self.vortex_conn.executescript(DECISIONS_SCHEMA)
        self.vortex_conn.row_factory = sqlite3.Row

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
                "version": "0.4.0",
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
        if self.registry is not None:
            tools.append({
                "name": LOOP_PROJECTS_SCHEMA["name"],
                "description": LOOP_PROJECTS_SCHEMA["description"],
                "inputSchema": LOOP_PROJECTS_SCHEMA["input_schema"],
            })
        if self.vortex_conn is not None:
            tools.append({
                "name": LOOP_DECISION_SCHEMA["name"],
                "description": LOOP_DECISION_SCHEMA["description"],
                "inputSchema": LOOP_DECISION_SCHEMA["input_schema"],
            })
        tools.append({
            "name": LOOP_VERIFY_SCHEMA["name"],
            "description": LOOP_VERIFY_SCHEMA["description"],
            "inputSchema": LOOP_VERIFY_SCHEMA["input_schema"],
        })
        return {"tools": tools}

    def _handle_tools_call(self, params: dict) -> dict:
        name = params.get("name", "")
        args = params.get("arguments", {})

        try:
            if name == "loop_note":
                result = self._handle_note(args)
            elif name == "loop_projects":
                result = self._handle_projects(args)
            elif name == "loop_decision":
                result = self._handle_decision(args)
            elif name == "loop_verify":
                result = self._handle_verify(args)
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

    def _handle_projects(self, args: dict) -> dict:
        """Project registry operations."""
        if self.registry is None:
            return {"error": "No registry loaded. Start server with --registry."}

        action = args.get("action", "")

        if action == "list":
            tag = None
            tags = args.get("tags", [])
            if tags:
                projects = []
                for t in tags:
                    projects.extend(self.registry.list_by_tag(t))
                seen = set()
                unique = []
                for p in projects:
                    if p.name not in seen:
                        seen.add(p.name)
                        unique.append(p)
                projects = unique
            else:
                projects = self.registry.list_projects()
            return {
                "projects": [
                    {
                        "name": p.name,
                        "db_path": p.db_path,
                        "vortex_url": p.vortex_url,
                        "git_repo": p.git_repo,
                        "goal_id": p.goal_id,
                        "description": p.description,
                        "tags": p.tags,
                    }
                    for p in projects
                ],
                "count": len(projects),
                "current_project": self.goal_id,
                "current_db": self.db_path,
            }

        elif action == "get":
            name = args.get("name", "")
            if not name:
                return {"error": "Project name required."}
            proj = self.registry.get(name)
            if not proj:
                return {"error": f"Project '{name}' not found."}
            return proj.to_dict()

        elif action == "add":
            name = args.get("name", "")
            if not name:
                return {"error": "Project name required."}
            proj = Project(
                name=name,
                db_path=args.get("db_path", ""),
                vortex_url=args.get("vortex_url", ""),
                git_repo=args.get("git_repo", ""),
                goal_id=args.get("goal_id", "default"),
                description=args.get("description", ""),
                tags=args.get("tags", []),
            )
            self.registry.add(proj)
            self.registry.save()
            return {"added": True, "project": proj.to_dict()}

        elif action == "remove":
            name = args.get("name", "")
            if not name:
                return {"error": "Project name required."}
            removed = self.registry.remove(name)
            if removed:
                self.registry.save()
            return {"removed": removed, "name": name}

        elif action == "switch":
            name = args.get("name", "")
            if not name:
                return {"error": "Project name required."}
            proj = self.registry.get(name)
            if not proj:
                return {"error": f"Project '{name}' not found."}
            if not proj.db_path:
                return {"error": f"Project '{name}' has no db_path set."}
            return self._switch_project(proj)

        return {"error": f"Unknown action: {action}"}


    def _handle_decision(self, args: dict) -> dict:
        """O-Vortex decision CRUD."""
        if self.vortex_conn is None:
            return {"error": "No vortex connection. Start server with --vortex-dir."}

        action = args.get("action", "")

        if action == "record":
            topic = args.get("topic", "")
            seat = args.get("seat", "")
            what = args.get("what", "")
            why = args.get("why", "")
            if not all([topic, seat, what, why]):
                return {"error": "record requires topic, seat, what, why."}
            decision_id = record_decision(
                self.vortex_conn,
                topic=topic,
                seat=seat,
                what=what,
                why=why,
                confidence=args.get("confidence", 1.0),
                supersedes=args.get("supersedes"),
            )
            return {
                "recorded": True,
                "decision_id": decision_id,
                "topic": topic,
                "seat": seat,
                "what": what,
            }

        elif action == "query":
            topic = args.get("topic", "")
            if not topic:
                return {"error": "query requires topic."}
            decisions = query_decisions(
                self.vortex_conn,
                topic=topic,
                seat=args.get("seat"),
                status=args.get("status", "active"),
                limit=args.get("limit", 50),
            )
            return {
                "topic": topic,
                "decisions": decisions,
                "count": len(decisions),
            }

        elif action == "get":
            decision_id = args.get("decision_id", "")
            if not decision_id:
                return {"error": "get requires decision_id."}
            decision = get_decision(self.vortex_conn, decision_id)
            if not decision:
                return {"error": f"Decision '{decision_id}' not found."}
            return decision

        elif action == "withdraw":
            decision_id = args.get("decision_id", "")
            if not decision_id:
                return {"error": "withdraw requires decision_id."}
            withdrawn = withdraw_decision(self.vortex_conn, decision_id)
            return {"withdrawn": withdrawn, "decision_id": decision_id}

        return {"error": f"Unknown action: {action}"}


    def _handle_verify(self, args: dict) -> dict:
        import subprocess
        import os

        action = args.get("action", "run_all")
        module = args.get("module")

        # Find sovereign-shtuka relative to this server
        base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        shtuka_dir = os.path.join(os.path.dirname(base), "sovereign-shtuka")
        if not os.path.isdir(shtuka_dir):
            return {"error": f"sovereign-shtuka not found at {shtuka_dir}"}

        if action == "status":
            return self._verify_status.copy() if hasattr(self, "_verify_status") else {
                "status": "no_runs",
                "message": "No verification runs yet. Use action=run_all to start.",
            }

        cmd = ["cargo", "test", "--release"]
        if action == "run_lib":
            cmd.append("--lib")
        elif action == "run_integration":
            cmd.extend(["--test", "test_pipeline"])

        if module:
            cmd.extend(["--", module])

        try:
            result = subprocess.run(
                cmd, cwd=shtuka_dir, capture_output=True, text=True, timeout=120,
            )
            output = result.stdout + result.stderr

            # Parse test results
            import re
            passed = failed = 0
            for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", output):
                passed += int(m.group(1))
                failed += int(m.group(2))

            status = {
                "action": action,
                "module": module,
                "passed": passed,
                "failed": failed,
                "all_green": failed == 0 and passed > 0,
                "return_code": result.returncode,
                "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            }
            if failed > 0:
                # Extract failure details
                failures = re.findall(r"---- (\S+) stdout ----.*?(?=---- |failures:|$)", output, re.DOTALL)
                status["failures"] = failures[:10]

            self._verify_status = status
            return status

        except subprocess.TimeoutExpired:
            return {"error": "Verification timed out after 120s", "action": action}
        except FileNotFoundError:
            return {"error": "cargo not found — Rust toolchain required"}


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
    parser.add_argument(
        "--registry", default=None,
        help="Path to project registry JSON file.",
    )
    parser.add_argument(
        "--vortex-dir", default=None,
        help="Path to o-vortex state directory (decisions.db lives here).",
    )
    args = parser.parse_args()

    server = HermesExtMCPServer(
        db_path=args.db,
        goal_id=args.goal,
        onnx_path=args.onnx,
        registry_path=args.registry,
        vortex_dir=args.vortex_dir,
    )
    server.run()


if __name__ == "__main__":
    main()
