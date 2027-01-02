// 32-bit Hardware Tile Input for biquad-opt --biquad-emit-circt-hw -> circt-opt --export-verilog
module {
  func.func @biquad_hw_tile(%x: !biquad.ring<32>, %y: !biquad.ring<32>)
      -> (!biquad.ring<32>, !biquad.ring<32>) {
    %m = biquad.mul %x, %y : (!biquad.ring<32>, !biquad.ring<32>) -> !biquad.ring<32>
    %u = biquad.r_core_scale %x : !biquad.ring<32>
    return %m, %u : !biquad.ring<32>, !biquad.ring<32>
  }
}
