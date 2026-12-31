# Hermes source excerpts

Selected source files from NousResearch/hermes-agent (shallow clone, public).
These are the files cited in the research passes. The full repo is not included
to keep the clone small.

Included:
- agent/subagent_lifecycle.py — subagent lifecycle API, daemon thread executor
- agent/managed_worker.py — worker process entry point, control pipe, framed events
- tools/daemon_pool.py — DaemonThreadPoolExecutor (non-blocking exit)
- tools/async_delegation.py — async delegation registry, sqlite ledger, recovery
- tools/async_delegation_worker.py — worker-side ledger binding
- gateway/session_managed_worker.py — worker spawn (subprocess.Popen)
- gateway/session_ancillary.py — /stop endpoint, background delegation interruption
