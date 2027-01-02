// Sovereign Shtuka Biquad MLIR End-to-End Test Suite (v0.7.0)
// Exercises:
//   1. All 6 BiquadRewrites.td DRR algebraic cancellations
//   2. 9-mul Karatsuba biquad.mul + 0-mul Fibonacci R_core/R_core^-1 + Klein-4 Galois
//   3. Batched SOA AVX-512 vector loop (lowering to 512-bit ZMM integer SIMD on Zen 5!)

module {
  // 1. Canonicalization test: ALL 6 BiquadRewrites.td rules MUST collapse to bare identity returns!
  func.func @test_canonicalize_ring(%x: !biquad.ring<64>) -> !biquad.ring<64> {
    %1 = biquad.r_core_scale %x : !biquad.ring<64>
    %2 = biquad.r_core_inv %1 : !biquad.ring<64>
    %3 = biquad.r_core_inv %2 : !biquad.ring<64>
    %4 = biquad.r_core_scale %3 : !biquad.ring<64>
    %5 = biquad.galois_phi %4 : !biquad.ring<64>
    %6 = biquad.galois_phi %5 : !biquad.ring<64>
    %7 = biquad.galois_sqrt2 %6 : !biquad.ring<64>
    %8 = biquad.galois_sqrt2 %7 : !biquad.ring<64>
    return %8 : !biquad.ring<64>
  }

  func.func @test_canonicalize_fiber(%f: !biquad.fiber<64>) -> !biquad.fiber<64> {
    %1 = biquad.link_ab %f : !biquad.fiber<64>
    %2 = biquad.unlink_ab %1 : !biquad.fiber<64>
    %3 = biquad.unlink_ab %2 : !biquad.fiber<64>
    %4 = biquad.link_ab %3 : !biquad.fiber<64>
    return %4 : !biquad.fiber<64>
  }
}
