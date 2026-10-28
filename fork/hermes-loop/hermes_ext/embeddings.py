"""Optional embedding provider for vector similarity search on insights.

Designed for MiniLM (all-MiniLM-L6-v2) via ONNX Runtime, CPU only.
Falls back gracefully when dependencies aren't installed — the rest
of hermes_ext works with LIKE queries as before.

Usage:
    provider = get_provider("models/all-MiniLM-L6-v2.onnx")
    vec = provider.encode("some text")
    if vec is None:  # fallback provider
        # use LIKE instead
"""

from __future__ import annotations
import math
import struct
from abc import ABC, abstractmethod
from typing import Optional


class EmbeddingProvider(ABC):
    """Protocol for text embedding providers."""

    @abstractmethod
    def encode(self, text: str) -> Optional[list[float]]:
        """Encode text to a vector. Returns None if provider can't encode."""
        ...

    def encode_batch(self, texts: list[str]) -> list[Optional[list[float]]]:
        """Encode multiple texts. Default: serial calls to encode()."""
        return [self.encode(t) for t in texts]


class FallbackProvider(EmbeddingProvider):
    """Returns None for all encode calls — signals 'use LIKE instead'."""

    def encode(self, text: str) -> Optional[list[float]]:
        return None

    def encode_batch(self, texts: list[str]) -> list[Optional[list[float]]]:
        return [None] * len(texts)


class OnnxMiniLMProvider(EmbeddingProvider):
    """MiniLM embeddings via ONNX Runtime, CPU only.

    Requires: onnxruntime, numpy.
    Optional: tokenizers (for proper WordPiece tokenization).
    """

    def __init__(self, model_path: str, max_length: int = 256):
        import onnxruntime as ort
        import numpy as np
        self._np = np
        self._max_length = max_length

        opts = ort.SessionOptions()
        opts.inter_op_num_threads = 1
        opts.intra_op_num_threads = 2
        self._session = ort.InferenceSession(
            model_path, sess_options=opts,
            providers=["CPUExecutionProvider"],
        )

        self._tokenizer = None
        try:
            from tokenizers import Tokenizer
            import os
            tokenizer_path = model_path.replace(".onnx", "-tokenizer.json")
            if os.path.exists(tokenizer_path):
                self._tokenizer = Tokenizer.from_file(tokenizer_path)
                self._tokenizer.enable_truncation(max_length=max_length)
                self._tokenizer.enable_padding(length=max_length)
        except ImportError:
            pass

    def _simple_tokenize(self, text: str) -> dict:
        """Whitespace tokenizer fallback when tokenizers library unavailable."""
        np = self._np
        tokens = text.lower().split()[:self._max_length - 2]
        # [CLS]=101, [SEP]=102, [PAD]=0 — standard BERT vocab IDs
        input_ids = [101] + [hash(t) % 30000 + 1000 for t in tokens] + [102]
        attention_mask = [1] * len(input_ids)
        while len(input_ids) < self._max_length:
            input_ids.append(0)
            attention_mask.append(0)
        token_type_ids = [0] * self._max_length
        return {
            "input_ids": np.array([input_ids], dtype=np.int64),
            "attention_mask": np.array([attention_mask], dtype=np.int64),
            "token_type_ids": np.array([token_type_ids], dtype=np.int64),
        }

    def _tokenize(self, text: str) -> dict:
        np = self._np
        if self._tokenizer is not None:
            enc = self._tokenizer.encode(text)
            return {
                "input_ids": np.array([enc.ids], dtype=np.int64),
                "attention_mask": np.array([enc.attention_mask], dtype=np.int64),
                "token_type_ids": np.array([enc.type_ids], dtype=np.int64),
            }
        return self._simple_tokenize(text)

    def _mean_pool(self, token_embeddings, attention_mask):
        np = self._np
        mask_expanded = np.expand_dims(attention_mask, axis=-1)
        summed = np.sum(token_embeddings * mask_expanded, axis=1)
        counts = np.clip(np.sum(mask_expanded, axis=1), a_min=1e-9, a_max=None)
        pooled = summed / counts
        norm = np.linalg.norm(pooled, axis=1, keepdims=True)
        norm = np.clip(norm, a_min=1e-9, a_max=None)
        return (pooled / norm)[0].tolist()

    def encode(self, text: str) -> Optional[list[float]]:
        inputs = self._tokenize(text)
        outputs = self._session.run(None, inputs)
        return self._mean_pool(outputs[0], inputs["attention_mask"])

    def encode_batch(self, texts: list[str]) -> list[Optional[list[float]]]:
        return [self.encode(t) for t in texts]


def get_provider(model_path: str = None) -> EmbeddingProvider:
    """Factory: try ONNX provider, fall back gracefully."""
    if model_path is None:
        model_path = "models/all-MiniLM-L6-v2.onnx"
    try:
        import os
        if not os.path.exists(model_path):
            return FallbackProvider()
        return OnnxMiniLMProvider(model_path)
    except ImportError:
        return FallbackProvider()
    except Exception:
        return FallbackProvider()


def cosine_similarity(a: list[float], b: list[float]) -> float:
    """Compute cosine similarity between two vectors."""
    if len(a) != len(b) or len(a) == 0:
        return 0.0
    dot = sum(x * y for x, y in zip(a, b))
    norm_a = math.sqrt(sum(x * x for x in a))
    norm_b = math.sqrt(sum(x * x for x in b))
    if norm_a < 1e-9 or norm_b < 1e-9:
        return 0.0
    return dot / (norm_a * norm_b)


def embedding_to_blob(vec: list[float]) -> bytes:
    """Pack a float vector into a BLOB for sqlite storage."""
    return struct.pack(f"{len(vec)}f", *vec)


def blob_to_embedding(blob: bytes) -> list[float]:
    """Unpack a BLOB back into a float vector."""
    count = len(blob) // 4
    return list(struct.unpack(f"{count}f", blob))
