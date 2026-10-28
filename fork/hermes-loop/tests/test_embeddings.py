"""Tests for the embeddings layer."""

import math
import os
import struct
import tempfile
import unittest

from hermes_ext.schema import init_loop_db
from hermes_ext.goal_phases import (
    PhaseSpec, PhasedGoalState, PhaseManager, InsightRecord,
)
from hermes_ext.embeddings import (
    FallbackProvider, EmbeddingProvider, cosine_similarity,
    embedding_to_blob, blob_to_embedding, get_provider,
)


class MockProvider(EmbeddingProvider):
    """Deterministic mock: hash-based vectors for testing."""

    def __init__(self, dim: int = 4):
        self.dim = dim

    def encode(self, text: str):
        h = hash(text)
        raw = [(h >> (i * 8) & 0xFF) / 255.0 for i in range(self.dim)]
        norm = math.sqrt(sum(x * x for x in raw)) or 1.0
        return [x / norm for x in raw]


class TestFallbackProvider(unittest.TestCase):

    def test_encode_returns_none(self):
        p = FallbackProvider()
        self.assertIsNone(p.encode("hello"))

    def test_encode_batch_returns_nones(self):
        p = FallbackProvider()
        result = p.encode_batch(["a", "b", "c"])
        self.assertEqual(result, [None, None, None])


class TestGetProvider(unittest.TestCase):

    def test_returns_fallback_when_no_model(self):
        p = get_provider("/nonexistent/model.onnx")
        self.assertIsInstance(p, FallbackProvider)

    def test_returns_fallback_default_path(self):
        p = get_provider()
        self.assertIsInstance(p, FallbackProvider)


class TestCosineSimilarity(unittest.TestCase):

    def test_identical_vectors(self):
        v = [1.0, 0.0, 0.0]
        self.assertAlmostEqual(cosine_similarity(v, v), 1.0)

    def test_orthogonal_vectors(self):
        a = [1.0, 0.0]
        b = [0.0, 1.0]
        self.assertAlmostEqual(cosine_similarity(a, b), 0.0)

    def test_opposite_vectors(self):
        a = [1.0, 0.0]
        b = [-1.0, 0.0]
        self.assertAlmostEqual(cosine_similarity(a, b), -1.0)

    def test_known_angle(self):
        a = [1.0, 1.0]
        b = [1.0, 0.0]
        expected = 1.0 / math.sqrt(2)
        self.assertAlmostEqual(cosine_similarity(a, b), expected, places=6)

    def test_empty_vectors(self):
        self.assertEqual(cosine_similarity([], []), 0.0)

    def test_mismatched_lengths(self):
        self.assertEqual(cosine_similarity([1.0], [1.0, 2.0]), 0.0)

    def test_zero_vector(self):
        self.assertEqual(cosine_similarity([0.0, 0.0], [1.0, 0.0]), 0.0)


class TestBlobRoundTrip(unittest.TestCase):

    def test_round_trip(self):
        original = [0.1, 0.2, 0.3, 0.4]
        blob = embedding_to_blob(original)
        recovered = blob_to_embedding(blob)
        for a, b in zip(original, recovered):
            self.assertAlmostEqual(a, b, places=6)

    def test_blob_size(self):
        vec = [1.0] * 384
        blob = embedding_to_blob(vec)
        self.assertEqual(len(blob), 384 * 4)

    def test_empty_vector(self):
        blob = embedding_to_blob([])
        self.assertEqual(blob, b"")
        self.assertEqual(blob_to_embedding(b""), [])


class TestSchemaEmbeddingColumn(unittest.TestCase):

    def test_embedding_column_exists(self):
        tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        try:
            conn = init_loop_db(tmp.name)
            info = conn.execute("PRAGMA table_info(loop_insights)").fetchall()
            col_names = [row["name"] for row in info]
            self.assertIn("embedding", col_names)
            conn.close()
        finally:
            os.unlink(tmp.name)


class TestInsightWithEmbedding(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.mock = MockProvider(dim=4)
        self.pm = PhaseManager(self.conn, embedding_provider=self.mock)
        self.specs = [PhaseSpec("work")]
        self.pm.init_phases("g1", self.specs)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_record_stores_embedding(self):
        rec = InsightRecord(goal_id="g1", phase_name="work",
                            insight="sqlite is fast", is_live=True)
        rid = self.pm.record_insight(rec)
        row = self.conn.execute(
            "SELECT embedding FROM loop_insights WHERE id = ?", (rid,)
        ).fetchone()
        self.assertIsNotNone(row["embedding"])
        vec = blob_to_embedding(row["embedding"])
        self.assertEqual(len(vec), 4)

    def test_record_without_provider_stores_null(self):
        pm_no_emb = PhaseManager(self.conn)
        rec = InsightRecord(goal_id="g1", phase_name="work",
                            insight="no embedding here")
        rid = pm_no_emb.record_insight(rec)
        row = self.conn.execute(
            "SELECT embedding FROM loop_insights WHERE id = ?", (rid,)
        ).fetchone()
        self.assertIsNone(row["embedding"])

    def test_fallback_provider_stores_null(self):
        pm_fb = PhaseManager(self.conn, embedding_provider=FallbackProvider())
        rec = InsightRecord(goal_id="g1", phase_name="work",
                            insight="fallback")
        rid = pm_fb.record_insight(rec)
        row = self.conn.execute(
            "SELECT embedding FROM loop_insights WHERE id = ?", (rid,)
        ).fetchone()
        self.assertIsNone(row["embedding"])


class TestVectorSearch(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.NamedTemporaryFile(suffix=".db", delete=False)
        self.conn = init_loop_db(self.tmp.name)
        self.mock = MockProvider(dim=4)
        self.pm = PhaseManager(self.conn, embedding_provider=self.mock)
        self.specs = [PhaseSpec("work")]
        self.pm.init_phases("g1", self.specs)

        texts = [
            "sqlite performance tuning",
            "python async patterns",
            "sqlite indexing strategies",
            "javascript web frameworks",
        ]
        for t in texts:
            rec = InsightRecord(goal_id="g1", phase_name="work",
                                insight=t, is_live=True)
            self.pm.record_insight(rec)

    def tearDown(self):
        self.conn.close()
        os.unlink(self.tmp.name)

    def test_vector_search_returns_similarity(self):
        results = self.pm.get_insights(
            goal_id="g1", query="sqlite optimization",
            embedding_provider=self.mock,
        )
        self.assertTrue(len(results) > 0)
        for r in results:
            self.assertIn("similarity", r)

    def test_vector_search_sorted_by_similarity(self):
        results = self.pm.get_insights(
            goal_id="g1", query="sqlite optimization",
            embedding_provider=self.mock,
        )
        sims = [r["similarity"] for r in results]
        self.assertEqual(sims, sorted(sims, reverse=True))

    def test_vector_search_respects_limit(self):
        results = self.pm.get_insights(
            goal_id="g1", query="sqlite",
            embedding_provider=self.mock, limit=2,
        )
        self.assertEqual(len(results), 2)

    def test_like_fallback_when_no_provider(self):
        pm_no_emb = PhaseManager(self.conn)
        results = pm_no_emb.get_insights(
            goal_id="g1", query="sqlite",
        )
        for r in results:
            self.assertIn("sqlite", r["insight"].lower())
            self.assertNotIn("similarity", r)

    def test_cross_task_vector_search(self):
        rec = InsightRecord(goal_id="g2", phase_name="other",
                            insight="sqlite rocks", is_live=True)
        self.pm.record_insight(rec)
        results = self.pm.get_cross_task_insights(
            exclude_goal_id="g1", query="sqlite",
            embedding_provider=self.mock,
        )
        self.assertTrue(len(results) > 0)
        for r in results:
            self.assertIn("similarity", r)
            self.assertNotEqual(r["goal_id"], "g1")


if __name__ == "__main__":
    unittest.main()
