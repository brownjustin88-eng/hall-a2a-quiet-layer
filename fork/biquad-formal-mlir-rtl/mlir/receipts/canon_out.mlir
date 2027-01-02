module {
  func.func @test_canonicalize_ring(%arg0: !biquad.ring<64>) -> !biquad.ring<64> {
    return %arg0 : !biquad.ring<64>
  }
  func.func @test_canonicalize_fiber(%arg0: !biquad.fiber<64>) -> !biquad.fiber<64> {
    return %arg0 : !biquad.fiber<64>
  }
}

