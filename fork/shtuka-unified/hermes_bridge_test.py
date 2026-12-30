#!/usr/bin/env python3
"""
Standalone End-to-End Deliberative Integration Test:
Exercises `fork/hermes-loop/loop_engine` (`MCPServer` including fixed `loop_create_plan` JSON-RPC!)
driving compiled zero-float `fork/shtuka-unified` (`serve-stdio`) over real 24-bit WAV audio +
canonical 586-node G_Dual + simultaneous 352x352 Block C + atomic SHT5 checkpoint persistence!
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
HERMES_ROOT = HERE.parent / "hermes-loop"
SHTUKA_BIN = HERE / "target" / "release" / "shtuka_unified"
WAV_CLIP = HERE / "data" / "wav" / "f2_moon.wav"

sys.path.insert(0, str(HERMES_ROOT))
from loop_engine.mcp_server import MCPServer  # type: ignore


def main() -> None:
    assert SHTUKA_BIN.exists(), f"missing binary (build with `cargo build --release`): {SHTUKA_BIN}"
    assert WAV_CLIP.exists(), f"missing wav: {WAV_CLIP}"

    with tempfile.TemporaryDirectory() as td:
        db_path = os.path.join(td, "hermes_shtuka.db")
        ckpt_path = os.path.join(td, "model.sht5")

        # 1. Boot Hermes MCPServer (in-process JSON-RPC dispatch)
        srv = MCPServer(db_path)
        init_resp = srv._dispatch({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
        assert init_resp["result"]["serverInfo"]["name"] == "hermes-loop"

        # 2. Call `loop_create_plan` directly over MCP JSON-RPC (verifying `dataclasses.asdict` fix!)
        phases_spec = [
            {
                "name": "ingest_and_verify",
                "goal": "Ingest real WAV + 0->2->4 sequence through zero-float G_Dual & 352x352 Block C",
                "pass_criteria": [
                    "88/88 zero-residual Block C solves on every active frame",
                    "4th-cycle predict-before-reveal == ch 4",
                ],
                "gates": [],
            },
            {
                "name": "persist_and_confirm",
                "goal": "Commit atomic SHT5 checkpoint and verify SHA-256 digest",
                "pass_criteria": ["SHT5 checkpoint written and digest returned"],
                "gates": [],
            },
        ]
        create_resp = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "loop_create_plan",
                "arguments": {
                    "goal": "Exercise shtuka_unified G_Dual + 352x352 Block C + real WAV + SHT5 persistence",
                    "phases": phases_spec,
                },
            },
        })
        assert not create_resp["result"].get("isError"), create_resp
        plan_data = json.loads(create_resp["result"]["content"][0]["text"])
        plan_id = plan_data.get("id") or plan_data.get("plan_id")
        assert plan_id and len(plan_data.get("phases", [])) == 2, plan_data

        # 2b. Log Hermes propose/plan step via MCP JSON-RPC before execution
        prop_resp = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": {
                "name": "loop_plan",
                "arguments": {
                    "plan_id": plan_id,
                    "action": "Run shtuka_unified serve-stdio on f2_moon.wav + 4x(0->2->4)",
                    "reasoning": "Verify zero-float G_Dual + 352x352 Block C + strict predict-before-reveal",
                    "success_criterion": "88/88 zero-residual Block C solves and pred==4 on cycle 4",
                },
            },
        })
        assert "error" not in json.loads(prop_resp["result"]["content"][0]["text"]), prop_resp

        # 3. Boot compiled zero-float `shtuka_unified serve-stdio`
        proc = subprocess.Popen(
            [str(SHTUKA_BIN), "serve-stdio"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )

        def send(cmd: str) -> dict:
            assert proc.stdin and proc.stdout
            proc.stdin.write(cmd + "\n")
            proc.stdin.flush()
            return json.loads(proc.stdout.readline().strip())

        wav_out = send(f"WAV {WAV_CLIP}")
        assert wav_out["ok"] and wav_out["verdict"] == "advance", wav_out
        assert wav_out["block_c_88_solves"] == wav_out["active_frames"] and wav_out["active_frames"] > 10

        last_rec = None
        for _ in range(4):
            for pat in ("0", "2", "4"):
                last_rec = send(f"PAT {pat} 100,50,10,0")
                assert last_rec["ok"] and last_rec["block_c_zero_res"] == 88, last_rec
        assert last_rec["pred"] == 4 and last_rec["pred_ok"] is True and last_rec["verdict"] == "advance", last_rec

        # 4. Log Hermes eval + record Phase 1 verdict ("advance")
        eval_resp = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 25,
            "method": "tools/call",
            "params": {
                "name": "loop_eval",
                "arguments": {
                    "plan_id": plan_id,
                    "observations": f"WAV={wav_out['active_frames']} active frames (88/88 Block C); cycle-4 pred={last_rec['pred']} ok={last_rec['pred_ok']}",
                    "confidence": 1.0,
                },
            },
        })
        assert "error" not in json.loads(eval_resp["result"]["content"][0]["text"])

        v1 = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "loop_record_verdict",
                "arguments": {
                    "plan_id": plan_id,
                    "verdict": "advance",
                    "reasoning": f"Real WAV ({wav_out['active_frames']} active frames, 88/88 Block C) + 4th-cycle predict-before-reveal ch=4 passed",
                    "ai_agrees": True,
                },
            },
        })
        assert "error" not in json.loads(v1["result"]["content"][0]["text"]), v1

        # 5. Phase 2: Commit atomic SHT5 checkpoint + verify STATUS + record final verdict
        save_out = send(f"SAVE {ckpt_path}")
        assert save_out["ok"] and len(save_out["sha256"]) == 64, save_out
        st_out = send("STATUS")
        assert st_out["ok"] and st_out["state_sha256"] == save_out["sha256"], st_out
        assert send("QUIT")["ok"]
        proc.wait(timeout=5)
        assert proc.returncode == 0

        v2 = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "loop_record_verdict",
                "arguments": {
                    "plan_id": plan_id,
                    "verdict": "advance",
                    "reasoning": f"Atomic SHT5 saved & verified sha256={save_out['sha256'][:16]}..",
                    "ai_agrees": True,
                },
            },
        })
        assert "error" not in json.loads(v2["result"]["content"][0]["text"]), v2

        rc = srv._dispatch({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {"name": "loop_restart_context", "arguments": {"plan_id": plan_id}},
        })
        rc_data = json.loads(rc["result"]["content"][0]["text"])
        assert isinstance(rc_data.get("context"), str) and len(rc_data["context"]) > 20, rc_data

        print(
            f"[PASS] HERMES-LOOP (loop_create_plan JSON-RPC fixed!) <-> SHTUKA_UNIFIED v0.6.0 E2E: "
            f"plan={plan_id} | WAV={wav_out['active_frames']} active frames (88/88 Block C) | "
            f"predict-before-reveal=4 (exact) | SHT5 sha256={save_out['sha256'][:16]}.. | 2/2 phases advanced!"
        )


if __name__ == "__main__":
    main()
