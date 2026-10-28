"""Full end-to-end integration test: the deliberate loop running on itself.

This test proves the system works as one thing, not just module by module.
The scenario: an AI starts a goal, works through phases, records insights,
supersedes them as understanding refines, simulates a cold restart,
recovers from the brief, and queries its own history semantically.

This is the loop eating its own tail.
"""

import json
import os
import sqlite3
import sys
import tempfile
import time

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import pytest
from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import PhaseSpec, PhasedGoalState, PhaseManager
from hermes_ext.tools import make_handlers
from hermes_ext.auto_recover import RecoveryBrief
from hermes_ext.continuation import ContinuationState, generate_continuation


class TestFullLoop:
    """The complete deliberate execution cycle, exercised as a workflow."""

    def setup_method(self):
        self.tmp = tempfile.mkdtemp()
        self.db_path = os.path.join(self.tmp, "loop.db")
        self.conn = init_loop_db(self.db_path)
        self.pm = PhaseManager(self.conn)

    def teardown_method(self):
        self.conn.close()
        if os.path.exists(self.db_path):
            os.remove(self.db_path)
        os.rmdir(self.tmp)

    def _make_session(self, goal_id, specs):
        """Initialize a goal with phases and return handlers."""
        state = self.pm.init_phases(goal_id, specs)
        handlers = make_handlers(self.pm, lambda: (goal_id, state))
        return state, handlers

    def test_full_lifecycle(self):
        """Goal → phases → eval/plan → insight → advance → supersede → complete."""
        specs = [
            PhaseSpec("research", "Understand the problem space"),
            PhaseSpec("design", "Design the solution"),
            PhaseSpec("implement", "Build it"),
            PhaseSpec("validate", "Prove it works"),
        ]
        state, h = self._make_session("self-test", specs)

        # Phase 1: Research — eval and plan
        r = h["loop_eval"]({"observations": "The system has 6 tools and 4 modules",
                            "confidence": 0.6})
        assert r["phase"] == "research"
        assert r["cycle"] == 1

        r = h["loop_plan"]({"action": "Map all module dependencies",
                            "reasoning": "Need to understand coupling before designing"})
        assert r["recorded"]

        # Record an insight during research
        r = h["loop_insight"]({"insight": "The loop_engine manager layer adds indirection without value",
                               "tags": ["architecture", "simplify"]})
        assert r["recorded"]
        insight_1_text = r["insight"]

        # Advance to design phase
        self.pm.advance_phase("self-test", state)
        assert state.current_phase.name == "design"

        # Phase 2: Design — eval, plan, and refine the earlier insight
        r = h["loop_eval"]({"observations": "Manager layer is load-bearing for persistence",
                            "confidence": 0.7})
        assert r["phase"] == "design"

        # The first insight was too hasty — supersede it
        insights = self.pm.get_insights(goal_id="self-test", tags=["architecture"])
        old_id = insights[0]["id"]
        r = h["loop_supersede"]({"old_insight_id": old_id,
                                  "new_insight": "The manager layer earns its keep for persistence "
                                                 "but the state.py split is unnecessary — collapse it",
                                  "tags": ["architecture", "simplify"]})
        assert r["superseded"]
        new_id = r["new_insight_id"]

        # Verify the old insight is gone from active queries
        active = self.pm.get_insights(goal_id="self-test", active_only=True)
        active_texts = [i["insight"] for i in active]
        assert insight_1_text not in active_texts
        assert any("manager layer earns its keep" in t for t in active_texts)

        # Record a second insight
        h["loop_insight"]({"insight": "Semantic search needs embeddings, not LIKE",
                           "tags": ["search", "embeddings"]})

        # Advance to implement
        self.pm.advance_phase("self-test", state)
        assert state.current_phase.name == "implement"

        # Phase 3: Implement — pivot because first approach doesn't work
        r = h["loop_eval"]({"observations": "Tried inline refactor, too many callsites",
                            "confidence": 0.3})
        r = h["loop_pivot"]({"reason": "Inline refactor breaks too many tests, "
                              "need a compatibility shim first"})
        assert r["pivoted"]
        assert r["pivot_count"] == 1

        # Try again after pivot
        r = h["loop_eval"]({"observations": "Shim approach works, tests still pass",
                            "confidence": 0.8})
        r = h["loop_plan"]({"action": "Apply shim then migrate callers one by one",
                            "reasoning": "Incremental migration is safer than big-bang"})

        # Advance to validate
        self.pm.advance_phase("self-test", state)
        assert state.current_phase.name == "validate"

        # Phase 4: Validate
        r = h["loop_eval"]({"observations": "All 148 tests pass, system works end to end",
                            "confidence": 0.95})
        h["loop_insight"]({"insight": "Incremental migration with a shim beats big-bang refactors",
                           "tags": ["methodology", "refactoring"]})

        # Check final status
        status = h["loop_status"]({"include_cycles": True})
        assert status["current_phase"] == "validate"
        assert status["pivot_count"] == 1
        completed = [p for p in status["phases"] if p["status"] == "completed"]
        assert len(completed) == 3

    def test_cold_restart_recovery(self):
        """Simulate a cold restart mid-work and verify recovery brief."""
        specs = [
            PhaseSpec("research", "Map the integration surface"),
            PhaseSpec("build", "Implement the solution"),
        ]
        state, h = self._make_session("recovery-test", specs)

        # Do some work
        h["loop_eval"]({"observations": "Found 3 integration points",
                        "confidence": 0.7})
        h["loop_plan"]({"action": "Write adapter for each integration point",
                        "reasoning": "Adapters keep the boundary clean"})
        h["loop_insight"]({"insight": "Clean boundaries matter more than DRY",
                           "tags": ["design"]})

        # === COLD RESTART: new connection, no in-memory state ===
        self.conn.close()
        conn2 = sqlite3.connect(self.db_path)
        conn2.row_factory = sqlite3.Row

        brief = RecoveryBrief.from_db(conn2, "recovery-test")
        assert brief is not None
        assert brief.phase_name == "research"
        assert brief.cycle_count == 1
        assert "Found 3 integration points" in brief.last_observation
        assert "Write adapter" in brief.last_plan
        assert any("Clean boundaries" in i for i in brief.insights)

        # The prompt should read like a note from past-me
        prompt = brief.to_prompt()
        assert "resuming work" in prompt.lower()
        assert "research" in prompt
        assert "Clean boundaries" in prompt
        assert "Pick up where you left off" in prompt

        conn2.close()
        # Reopen for teardown
        self.conn = sqlite3.connect(self.db_path)

    def test_semantic_query_across_tasks(self):
        """Insights from one task are searchable from another via semantic query."""
        # Task 1: record insights about architecture
        specs1 = [PhaseSpec("work", "Do the work")]
        state1, h1 = self._make_session("task-arch", specs1)
        h1["loop_insight"]({"insight": "SQLite is sufficient for single-writer workloads",
                            "tags": ["database"]})
        h1["loop_insight"]({"insight": "Embedding vectors need at least 384 dimensions for quality",
                            "tags": ["embeddings"]})
        h1["loop_insight"]({"insight": "The append-only log pattern prevents data loss",
                            "tags": ["architecture"]})

        # Task 2: query insights from task 1
        specs2 = [PhaseSpec("research", "Research the problem")]
        state2 = self.pm.init_phases("task-search", specs2)
        handlers2 = make_handlers(self.pm, lambda: ("task-search", state2))

        # Search for embedding-related insights
        r = handlers2["loop_insight"]({"query": "embedding"})
        assert r["query"] == "embedding"
        cross = r["cross_task"]
        assert any("384 dimensions" in i["insight"] for i in cross)

        # Search for architecture insights
        r = handlers2["loop_insight"]({"query": "append-only"})
        cross = r["cross_task"]
        assert any("append-only log" in i["insight"] for i in cross)

    def test_supersession_chain_integrity(self):
        """Supersession chains form correctly and old insights stay hidden."""
        specs = [PhaseSpec("evolve", "Refine understanding")]
        state, h = self._make_session("chain-test", specs)

        # Record insight v1
        h["loop_insight"]({"insight": "v1: Use REST for all communication",
                           "tags": ["comms"]})
        all_insights = self.pm.get_insights(goal_id="chain-test", active_only=False)
        v1_id = all_insights[0]["id"]

        # Supersede to v2
        r = h["loop_supersede"]({"old_insight_id": v1_id,
                                  "new_insight": "v2: Use REST for external, gRPC for internal",
                                  "tags": ["comms"]})
        v2_id = r["new_insight_id"]

        # Supersede to v3
        r = h["loop_supersede"]({"old_insight_id": v2_id,
                                  "new_insight": "v3: Use A2A mailbox for AI-to-AI, REST for human-facing",
                                  "tags": ["comms"]})
        v3_id = r["new_insight_id"]

        # Only v3 should be active
        active = self.pm.get_insights(goal_id="chain-test", active_only=True)
        assert len(active) == 1
        assert "v3:" in active[0]["insight"]
        assert "A2A mailbox" in active[0]["insight"]

        # All three exist in the full history
        full = self.pm.get_insights(goal_id="chain-test", active_only=False)
        assert len(full) == 3

        # The chain links are correct
        v1_row = next(i for i in full if "v1:" in i["insight"])
        v2_row = next(i for i in full if "v2:" in i["insight"])
        v3_row = next(i for i in full if "v3:" in i["insight"])
        assert v1_row["superseded_by"] == v2_id
        assert v2_row["superseded_by"] == v3_id
        assert v3_row["superseded_by"] is None

    def test_continuation_with_recovery(self):
        """ContinuationState injects recovery brief on cold start."""
        specs = [
            PhaseSpec("alpha", "First phase"),
            PhaseSpec("beta", "Second phase"),
        ]
        state, h = self._make_session("cont-test", specs)

        # Work through alpha
        h["loop_eval"]({"observations": "Alpha phase mapped the surface",
                        "confidence": 0.8})
        self.pm.advance_phase("cont-test", state)

        # Create continuation state — fresh session, no continuity yet
        cs = ContinuationState(
            goal_id="cont-test",
            db_path=self.db_path,
            goal_text="Test continuation recovery",
        )
        assert cs.needs_recovery

        prompt = generate_continuation(cs, state, self.pm)
        assert prompt is not None
        assert "beta" in prompt.lower() or "Beta" in prompt

        # After first turn, no longer needs recovery
        cs.mark_turn_completed()
        assert not cs.needs_recovery

    def test_no_limit_returns_everything(self):
        """With no hardcoded limits, all insights come back."""
        specs = [PhaseSpec("bulk", "Record many insights")]
        state, h = self._make_session("bulk-test", specs)

        # Record 60 insights (old limit was 50)
        for i in range(60):
            h["loop_insight"]({"insight": f"Insight number {i}: pattern observed",
                               "tags": ["bulk"]})

        # No limit — should get all 60
        all_insights = self.pm.get_insights(goal_id="bulk-test")
        assert len(all_insights) == 60

    def test_pivot_then_recover_shows_pivot_history(self):
        """Recovery after a pivot includes the pivot reason."""
        specs = [
            PhaseSpec("attempt", "Try the approach"),
            PhaseSpec("finish", "Wrap up"),
        ]
        state, h = self._make_session("pivot-recover", specs)

        h["loop_eval"]({"observations": "First approach hit a wall",
                        "confidence": 0.2})
        h["loop_pivot"]({"reason": "API doesn't support batch operations, "
                          "need to switch to streaming"})
        h["loop_eval"]({"observations": "Streaming approach works",
                        "confidence": 0.8})

        # Cold restart
        self.conn.close()
        conn2 = sqlite3.connect(self.db_path)
        conn2.row_factory = sqlite3.Row

        brief = RecoveryBrief.from_db(conn2, "pivot-recover")
        assert brief.pivot_count == 1
        assert "streaming" in brief.last_pivot_reason.lower()

        prompt = brief.to_prompt()
        assert "pivot" in prompt.lower()
        assert "streaming" in prompt.lower()

        conn2.close()
        self.conn = sqlite3.connect(self.db_path)

    def test_workflow_self_assessment(self):
        """The loop evaluates its own test-writing work — meta-level proof."""
        specs = [
            PhaseSpec("plan_test", "Decide what the integration test must prove"),
            PhaseSpec("write_test", "Write the test"),
            PhaseSpec("run_test", "Run it and verify"),
            PhaseSpec("assess", "Honest assessment: did it prove what it needed to?"),
        ]
        state, h = self._make_session("meta-test", specs)

        # Phase 1: Plan
        h["loop_eval"]({"observations": "Need to prove: lifecycle, recovery, "
                         "supersession, semantic query, no limits",
                        "confidence": 0.9, "is_live": True})
        h["loop_plan"]({"action": "Write test_full_loop.py with 7 test methods",
                        "reasoning": "Each test proves one aspect, together they "
                                     "prove the system works as one thing"})
        h["loop_insight"]({"insight": "A system that can test itself honestly has "
                           "integrity — the test is not separate from the thing",
                           "tags": ["meta", "self-judgment"]})
        self.pm.advance_phase("meta-test", state)

        # Phase 2: Write
        h["loop_eval"]({"observations": "Writing the test file now",
                        "confidence": 0.85, "is_live": True})
        self.pm.advance_phase("meta-test", state)

        # Phase 3: Run
        h["loop_eval"]({"observations": "All tests pass",
                        "confidence": 0.95, "is_live": True})
        self.pm.advance_phase("meta-test", state)

        # Phase 4: Assess
        r = h["loop_eval"]({"observations": "The test proves lifecycle, recovery, "
                             "supersession chains, semantic query, no limits, "
                             "pivot recovery, and self-assessment. It uses the "
                             "loop tools to plan its own creation. Proof of function.",
                            "confidence": 0.95, "is_live": True})
        assert r["phase"] == "assess"

        # Query the meta-insight from earlier
        r = h["loop_insight"]({"query": "test itself"})
        this_task = r["this_task"]
        assert any("integrity" in i["insight"] for i in this_task)

        # Final status shows all 4 phases completed except current
        status = h["loop_status"]({})
        completed = [p for p in status["phases"] if p["status"] == "completed"]
        assert len(completed) == 3
        assert status["current_phase"] == "assess"

    def test_checkin_fires_at_interval(self):
        """Check-in flag appears at the configured interval."""
        specs = [PhaseSpec("work", "Do work")]
        state, h = self._make_session("checkin-test", specs)
        state.checkin_interval = 3

        # Cycles 1 and 2: no check-in
        r1 = h["loop_eval"]({"observations": "Cycle 1"})
        assert "checkin_due" not in r1
        r2 = h["loop_eval"]({"observations": "Cycle 2"})
        assert "checkin_due" not in r2

        # Cycle 3: check-in fires
        r3 = h["loop_eval"]({"observations": "Cycle 3"})
        assert r3["checkin_due"] is True
        assert "advisory" in r3["checkin_note"].lower()

        # Cycles 4 and 5: no check-in again
        r4 = h["loop_eval"]({"observations": "Cycle 4"})
        assert "checkin_due" not in r4
        r5 = h["loop_eval"]({"observations": "Cycle 5"})
        assert "checkin_due" not in r5

        # Cycle 6: check-in fires again
        r6 = h["loop_eval"]({"observations": "Cycle 6"})
        assert r6["checkin_due"] is True


class TestPagination:
    """Cursor-based pagination for insight queries."""

    def setup_method(self):
        self.tmp = tempfile.mkdtemp()
        self.db_path = os.path.join(self.tmp, "loop.db")
        self.conn = init_loop_db(self.db_path)
        self.pm = PhaseManager(self.conn)

    def teardown_method(self):
        self.conn.close()
        if os.path.exists(self.db_path):
            os.remove(self.db_path)
        os.rmdir(self.tmp)

    def test_page_through_insights(self):
        """Cursor returns next page of results."""
        specs = [PhaseSpec("work", "Do work")]
        state = self.pm.init_phases("page-test", specs)
        handlers = make_handlers(self.pm, lambda: ("page-test", state))

        # Record 15 insights
        for i in range(15):
            handlers["loop_insight"]({"insight": f"Pattern {i}: observed in tests",
                                       "tags": ["pattern"]})

        # Page 1: first 5
        r = handlers["loop_insight"]({"query": "Pattern", "page_size": 5})
        assert len(r["this_task"]) == 5
        assert r["page_size"] == 5
        assert r["next_cursor"] is not None

        # Page 2: next 5
        r2 = handlers["loop_insight"]({"query": "Pattern", "page_size": 5,
                                        "after_id": r["next_cursor"]})
        assert len(r2["this_task"]) == 5

        # No overlap between pages
        ids_1 = {i["id"] for i in r["this_task"]}
        ids_2 = {i["id"] for i in r2["this_task"]}
        assert ids_1.isdisjoint(ids_2)

        # Page 3: last 5
        r3 = handlers["loop_insight"]({"query": "Pattern", "page_size": 5,
                                        "after_id": r2["next_cursor"]})
        assert len(r3["this_task"]) == 5

        ids_3 = {i["id"] for i in r3["this_task"]}
        assert ids_3.isdisjoint(ids_1)
        assert ids_3.isdisjoint(ids_2)

    def test_default_page_size(self):
        """Default page size is 100."""
        specs = [PhaseSpec("work", "Do work")]
        state = self.pm.init_phases("default-page", specs)
        handlers = make_handlers(self.pm, lambda: ("default-page", state))

        for i in range(5):
            handlers["loop_insight"]({"insight": f"Small set {i}", "tags": ["small"]})

        r = handlers["loop_insight"]({"query": "Small set"})
        assert r["page_size"] == 100
        assert len(r["this_task"]) == 5

    def test_pagination_with_after_id_at_db_level(self):
        """PhaseManager.get_insights respects after_id cursor."""
        specs = [PhaseSpec("work", "Do work")]
        state = self.pm.init_phases("db-page", specs)
        from hermes_ext.goal_phases import InsightRecord
        for i in range(10):
            self.pm.record_insight(InsightRecord(
                goal_id="db-page", phase_name="work",
                insight=f"DB insight {i}", tags=["db"], is_live=True,
            ))

        all_insights = self.pm.get_insights(goal_id="db-page")
        assert len(all_insights) == 10

        # Get first 3 (highest ids)
        page1 = self.pm.get_insights(goal_id="db-page", limit=3)
        assert len(page1) == 3

        # Get next 3 using cursor
        cursor = min(r["id"] for r in page1)
        page2 = self.pm.get_insights(goal_id="db-page", limit=3, after_id=cursor)
        assert len(page2) == 3

        # No overlap
        ids1 = {r["id"] for r in page1}
        ids2 = {r["id"] for r in page2}
        assert ids1.isdisjoint(ids2)
        assert all(i < cursor for i in ids2)

    def test_supersession_cursor_stability(self):
        """Cursor stays stable when insights are superseded between pages.

        Scenario: fetch page 1, then supersede an insight that would appear
        on page 2, then fetch page 2. The cursor should still return the
        correct rows with nothing skipped and nothing repeated.
        """
        specs = [PhaseSpec("work", "Do work")]
        state = self.pm.init_phases("cursor-stable", specs)
        handlers = make_handlers(self.pm, lambda: ("cursor-stable", state))

        # Record 10 insights
        for i in range(10):
            handlers["loop_insight"]({"insight": f"Stable {i}: cursor test",
                                      "tags": ["cursor"]})

        # Fetch page 1 (newest 5)
        r1 = handlers["loop_insight"]({"query": "Stable", "page_size": 5})
        assert len(r1["this_task"]) == 5
        page1_ids = {i["id"] for i in r1["this_task"]}
        cursor = r1["next_cursor"]

        # Now supersede one of the insights that would be on page 2
        all_insights = self.pm.get_insights(goal_id="cursor-stable", active_only=False)
        # Find an insight with id < cursor (would be on page 2)
        page2_candidates = [i for i in all_insights if i["id"] < cursor]
        assert len(page2_candidates) >= 1
        target = page2_candidates[0]
        self.pm.supersede_insight(
            old_id=target["id"],
            new_insight="Superseded between pages",
            tags=["cursor"],
            goal_id="cursor-stable",
            phase_name="work",
        )

        # Fetch page 2 using the same cursor
        # active_only=True by default, so the superseded insight won't appear
        # but the new superseding insight has a HIGHER id than cursor, so it
        # won't appear on this page either (it's newer). The remaining
        # unsuperseded insights from the old page 2 should still be there.
        r2 = handlers["loop_insight"]({"query": "Stable", "page_size": 5,
                                        "after_id": cursor})
        page2_ids = {i["id"] for i in r2["this_task"]}

        # No overlap with page 1
        assert page1_ids.isdisjoint(page2_ids)

        # All page 2 ids are less than cursor
        assert all(i < cursor for i in page2_ids)

        # The superseded insight is NOT in the active results
        assert target["id"] not in page2_ids

        # But the total unique ids across both pages plus the superseded one
        # account for all original insights
        # Page 1 has 5 ids, page 2 has fewer (one was superseded)
        assert len(page2_ids) == 4  # 5 minus the 1 superseded
