#include "Vmlir_sv_equiv_top.h"
#include "verilated.h"
#include <cstdint>
#include <cstdio>

static inline uint64_t splitmix64(uint64_t &s) {
  uint64_t z = (s += 0x9e3779b97f4a7c15ULL);
  z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
  z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
  return z ^ (z >> 31);
}

static inline bool wide69_eq(const VlWide<3> &a, const VlWide<3> &b) {
  return a[0] == b[0] && a[1] == b[1] && ((a[2] & 0x1F) == (b[2] & 0x1F));
}

int main(int argc, char **argv) {
  Verilated::commandArgs(argc, argv);
  Vmlir_sv_equiv_top dut;
  dut.clk = 0; dut.rst = 1; dut.valid_in = 0;
  dut.eval();
  dut.clk = 1; dut.eval();
  dut.clk = 0; dut.rst = 0; dut.eval();

  uint64_t rng = 0xC1BC7B10AD1711ULL;
  const int N = 100000;
  for (int i = 0; i < N; i++) {
    dut.valid_in = 1;
    dut.xa = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.xb = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.xc = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.xd = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.ya = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.yb = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.yc = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.yd = (int32_t)(splitmix64(rng) & 0xFFFFFFFFULL);
    dut.clk = 1; dut.eval();
    dut.clk = 0; dut.eval();

    if (!wide69_eq(dut.ref_ma, dut.mlir_ma) || !wide69_eq(dut.ref_mb, dut.mlir_mb) ||
        !wide69_eq(dut.ref_mc, dut.mlir_mc) || !wide69_eq(dut.ref_md, dut.mlir_md)) {
      std::fprintf(stderr, "FAIL MLIR-CIRCT SV mul mismatch at i=%d\n", i);
      return 1;
    }
    if (dut.ref_ua != dut.mlir_ua || dut.ref_ub != dut.mlir_ub ||
        dut.ref_uc != dut.mlir_uc || dut.ref_ud != dut.mlir_ud) {
      std::fprintf(stderr, "FAIL MLIR-CIRCT SV r_core mismatch at i=%d\n", i);
      return 1;
    }
  }
  std::printf("CIRCT_MLIR_SV_VERILATOR_PASS: %d/%d bit-exact 69-bit Karatsuba + 39-bit R_core equivalence (0 mismatches!)\n", N, N);
  return 0;
}
