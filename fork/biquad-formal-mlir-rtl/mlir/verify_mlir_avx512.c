#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

// MLIR bare-pointer LLVM C ABI declarations (lowered with --convert-func-to-llvm=use-bare-ptr-memref-call-conv)
extern void biquad_mul_64(
    int64_t xa, int64_t xb, int64_t xc, int64_t xd,
    int64_t ya, int64_t yb, int64_t yc, int64_t yd,
    int64_t *out);

extern void biquad_unary_suite_64(
    int64_t xa, int64_t xb, int64_t xc, int64_t xd,
    int64_t *out_rc, int64_t *out_inv, int64_t *out_gp, int64_t *out_gs);

extern void biquad_mul_batch_soa(
    const int64_t *xa, const int64_t *xb, const int64_t *xc, const int64_t *xd,
    const int64_t *ya, const int64_t *yb, const int64_t *yc, const int64_t *yd,
    int64_t *za, int64_t *zb, int64_t *zc, int64_t *zd,
    int64_t n);

static inline uint64_t splitmix64(uint64_t *s) {
  uint64_t z = (*s += 0x9e3779b97f4a7c15ULL);
  z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
  z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
  return z ^ (z >> 31);
}

static inline int64_t rand_lane(uint64_t *s) {
  // Bound within [-2^27, 2^27) so 9-mul Karatsuba & naive 16-mul have zero i64 overflow
  int64_t raw = (int64_t)(splitmix64(s) & 0x0FFFFFFFULL);
  return raw - (1LL << 27);
}

// Reference 16-multiplication exact Z[phi, sqrt(2)] definition (matches Rust ring::R::mul verbatim!)
static inline void ref_mul(
    int64_t xa, int64_t xb, int64_t xc, int64_t xd,
    int64_t ya, int64_t yb, int64_t yc, int64_t yd,
    int64_t out[4]) {
  out[0] = xa * ya + xb * yb + 2 * (xc * yc + xd * yd);
  out[1] = xa * yb + xb * ya + xb * yb + 2 * (xc * yd + xd * yc + xd * yd);
  out[2] = xa * yc + xc * ya + xb * yd + xd * yb;
  out[3] = xa * yd + xd * ya + xb * yc + xc * yb + xb * yd + xd * yb;
}

int main(void) {
  const int N = 100000;
  int64_t *xa = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *xb = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *xc = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *xd = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *ya = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *yb = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *yc = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *yd = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *za = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *zb = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *zc = aligned_alloc(64, N * sizeof(int64_t));
  int64_t *zd = aligned_alloc(64, N * sizeof(int64_t));

  uint64_t rng = 0x57A50C421711ULL;
  for (int i = 0; i < N; i++) {
    xa[i] = rand_lane(&rng); xb[i] = rand_lane(&rng);
    xc[i] = rand_lane(&rng); xd[i] = rand_lane(&rng);
    ya[i] = rand_lane(&rng); yb[i] = rand_lane(&rng);
    yc[i] = rand_lane(&rng); yd[i] = rand_lane(&rng);
  }

  // 1. Verify 100,000 single-element Karatsuba + R_core + R_core^-1 + Galois_phi + Galois_sqrt2 calls
  int64_t out[4], rc[4], ri[4], gp[4], gs[4], ref[4];
  for (int i = 0; i < N; i++) {
    biquad_mul_64(xa[i], xb[i], xc[i], xd[i], ya[i], yb[i], yc[i], yd[i], out);
    ref_mul(xa[i], xb[i], xc[i], xd[i], ya[i], yb[i], yc[i], yd[i], ref);
    for (int k = 0; k < 4; k++) {
      if (out[k] != ref[k]) {
        fprintf(stderr, "FAIL biquad_mul_64 at i=%d lane=%d: got=%lld ref=%lld\n",
                i, k, (long long)out[k], (long long)ref[k]);
        return 1;
      }
    }
    biquad_unary_suite_64(xa[i], xb[i], xc[i], xd[i], rc, ri, gp, gs);
    if (rc[0] != 13 * xa[i] + 21 * xb[i] || rc[1] != 21 * xa[i] + 34 * xb[i] ||
        rc[2] != 13 * xc[i] + 21 * xd[i] || rc[3] != 21 * xc[i] + 34 * xd[i]) {
      fprintf(stderr, "FAIL biquad_r_core_scale at i=%d\n", i);
      return 1;
    }
    if (ri[0] != xa[i] || ri[1] != xb[i] || ri[2] != xc[i] || ri[3] != xd[i]) {
      fprintf(stderr, "FAIL biquad_r_core_inv round-trip at i=%d\n", i);
      return 1;
    }
    if (gp[0] != xa[i] + xb[i] || gp[1] != -xb[i] || gp[2] != xc[i] + xd[i] || gp[3] != -xd[i]) {
      fprintf(stderr, "FAIL biquad_galois_phi at i=%d\n", i);
      return 1;
    }
    if (gs[0] != xa[i] || gs[1] != xb[i] || gs[2] != -xc[i] || gs[3] != -xd[i]) {
      fprintf(stderr, "FAIL biquad_galois_sqrt2 at i=%d\n", i);
      return 1;
    }
  }

  // 2. Verify batched AVX-512 SOA Karatsuba kernel across all 100,000 vectors & measure exact Zen 5 throughput
  biquad_mul_batch_soa(xa, xb, xc, xd, ya, yb, yc, yd, za, zb, zc, zd, N);
  for (int i = 0; i < N; i++) {
    ref_mul(xa[i], xb[i], xc[i], xd[i], ya[i], yb[i], yc[i], yd[i], ref);
    if (za[i] != ref[0] || zb[i] != ref[1] || zc[i] != ref[2] || zd[i] != ref[3]) {
      fprintf(stderr, "FAIL biquad_mul_batch_soa at i=%d\n", i);
      return 1;
    }
  }

  struct timespec t0, t1;
  const int REPS = 200; // 20,000,000 exact Z[phi,sqrt(2)] ring multiplications!
  clock_gettime(CLOCK_MONOTONIC, &t0);
  for (int r = 0; r < REPS; r++) {
    biquad_mul_batch_soa(xa, xb, xc, xd, ya, yb, yc, yd, za, zb, zc, zd, N);
  }
  clock_gettime(CLOCK_MONOTONIC, &t1);
  int64_t ns = (t1.tv_sec - t0.tv_sec) * 1000000000LL + (t1.tv_nsec - t0.tv_nsec);
  int64_t total_muls = (int64_t)N * (int64_t)REPS;
  // Pure integer M-ops/sec: (total_muls * 1000) / ns
  int64_t mops_s = (total_muls * 1000LL) / (ns > 0 ? ns : 1);
  printf("MLIR_AVX512_VERIFY_PASS: 100000/100000 scalar+unary + 100000/100000 batch SOA bit-exact (0 mismatches) | throughput=%lld M biquad-muls/sec (1 Zen 5 core, %lld ms for 20M muls, checksum=%lld)\n",
         (long long)mops_s, (long long)(ns / 1000000LL), (long long)(za[N - 1] ^ zd[0]));
  return 0;
}
