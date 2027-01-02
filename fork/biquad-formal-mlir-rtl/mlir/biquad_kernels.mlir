// Sovereign Shtuka Biquad MLIR Compute Kernels -> Native Zen 5 AVX-512 (Zero Floats!)
module {
  // Single-element C-ABI kernel writing 4 output i64 lanes into out[0..4]
  func.func @biquad_mul_64(
      %xa: i64, %xb: i64, %xc: i64, %xd: i64,
      %ya: i64, %yb: i64, %yc: i64, %yd: i64,
      %out: memref<4xi64>) {
    %x = biquad.make %xa, %xb, %xc, %xd : (i64, i64, i64, i64) -> !biquad.ring<64>
    %y = biquad.make %ya, %yb, %yc, %yd : (i64, i64, i64, i64) -> !biquad.ring<64>
    %z = biquad.mul %x, %y : (!biquad.ring<64>, !biquad.ring<64>) -> !biquad.ring<64>
    %za, %zb, %zc, %zd = biquad.extract %z : (!biquad.ring<64>) -> (i64, i64, i64, i64)
    %c0 = arith.constant 0 : index
    %c1 = arith.constant 1 : index
    %c2 = arith.constant 2 : index
    %c3 = arith.constant 3 : index
    memref.store %za, %out[%c0] : memref<4xi64>
    memref.store %zb, %out[%c1] : memref<4xi64>
    memref.store %zc, %out[%c2] : memref<4xi64>
    memref.store %zd, %out[%c3] : memref<4xi64>
    return
  }

  // Exact 0-mul Fibonacci R_core = 13 + 21*phi + R_core^-1 = 34 - 21*phi + Galois involutions
  func.func @biquad_unary_suite_64(
      %xa: i64, %xb: i64, %xc: i64, %xd: i64,
      %out_rc: memref<4xi64>,
      %out_inv: memref<4xi64>,
      %out_gp: memref<4xi64>,
      %out_gs: memref<4xi64>) {
    %x = biquad.make %xa, %xb, %xc, %xd : (i64, i64, i64, i64) -> !biquad.ring<64>
    %rc = biquad.r_core_scale %x : !biquad.ring<64>
    %ri = biquad.r_core_inv %rc : !biquad.ring<64>
    %gp = biquad.galois_phi %x : !biquad.ring<64>
    %gs = biquad.galois_sqrt2 %x : !biquad.ring<64>
    %c0 = arith.constant 0 : index
    %c1 = arith.constant 1 : index
    %c2 = arith.constant 2 : index
    %c3 = arith.constant 3 : index

    %rca, %rcb, %rcc, %rcd = biquad.extract %rc : (!biquad.ring<64>) -> (i64, i64, i64, i64)
    memref.store %rca, %out_rc[%c0] : memref<4xi64>
    memref.store %rcb, %out_rc[%c1] : memref<4xi64>
    memref.store %rcc, %out_rc[%c2] : memref<4xi64>
    memref.store %rcd, %out_rc[%c3] : memref<4xi64>

    %ria, %rib, %ric, %rid = biquad.extract %ri : (!biquad.ring<64>) -> (i64, i64, i64, i64)
    memref.store %ria, %out_inv[%c0] : memref<4xi64>
    memref.store %rib, %out_inv[%c1] : memref<4xi64>
    memref.store %ric, %out_inv[%c2] : memref<4xi64>
    memref.store %rid, %out_inv[%c3] : memref<4xi64>

    %gpa, %gpb, %gpc, %gpd = biquad.extract %gp : (!biquad.ring<64>) -> (i64, i64, i64, i64)
    memref.store %gpa, %out_gp[%c0] : memref<4xi64>
    memref.store %gpb, %out_gp[%c1] : memref<4xi64>
    memref.store %gpc, %out_gp[%c2] : memref<4xi64>
    memref.store %gpd, %out_gp[%c3] : memref<4xi64>

    %gsa, %gsb, %gsc, %gsd = biquad.extract %gs : (!biquad.ring<64>) -> (i64, i64, i64, i64)
    memref.store %gsa, %out_gs[%c0] : memref<4xi64>
    memref.store %gsb, %out_gs[%c1] : memref<4xi64>
    memref.store %gsc, %out_gs[%c2] : memref<4xi64>
    memref.store %gsd, %out_gs[%c3] : memref<4xi64>
    return
  }

  // Batched SOA Karatsuba kernel (static memref<100000xi64> -> clean bare-ptr C ABI + noalias 512-bit ZMM AVX-512!)
  func.func @biquad_mul_batch_soa(
      %xa: memref<100000xi64> {llvm.noalias}, %xb: memref<100000xi64> {llvm.noalias},
      %xc: memref<100000xi64> {llvm.noalias}, %xd: memref<100000xi64> {llvm.noalias},
      %ya: memref<100000xi64> {llvm.noalias}, %yb: memref<100000xi64> {llvm.noalias},
      %yc: memref<100000xi64> {llvm.noalias}, %yd: memref<100000xi64> {llvm.noalias},
      %za: memref<100000xi64> {llvm.noalias}, %zb: memref<100000xi64> {llvm.noalias},
      %zc: memref<100000xi64> {llvm.noalias}, %zd: memref<100000xi64> {llvm.noalias},
      %n: index) {
    %c0 = arith.constant 0 : index
    %c1 = arith.constant 1 : index
    scf.for %i = %c0 to %n step %c1 {
      %lxa = memref.load %xa[%i] : memref<100000xi64>
      %lxb = memref.load %xb[%i] : memref<100000xi64>
      %lxc = memref.load %xc[%i] : memref<100000xi64>
      %lxd = memref.load %xd[%i] : memref<100000xi64>
      %lya = memref.load %ya[%i] : memref<100000xi64>
      %lyb = memref.load %yb[%i] : memref<100000xi64>
      %lyc = memref.load %yc[%i] : memref<100000xi64>
      %lyd = memref.load %yd[%i] : memref<100000xi64>
      %x = biquad.make %lxa, %lxb, %lxc, %lxd : (i64, i64, i64, i64) -> !biquad.ring<64>
      %y = biquad.make %lya, %lyb, %lyc, %lyd : (i64, i64, i64, i64) -> !biquad.ring<64>
      %z = biquad.mul %x, %y : (!biquad.ring<64>, !biquad.ring<64>) -> !biquad.ring<64>
      %oza, %ozb, %ozc, %ozd = biquad.extract %z : (!biquad.ring<64>) -> (i64, i64, i64, i64)
      memref.store %oza, %za[%i] : memref<100000xi64>
      memref.store %ozb, %zb[%i] : memref<100000xi64>
      memref.store %ozc, %zc[%i] : memref<100000xi64>
      memref.store %ozd, %zd[%i] : memref<100000xi64>
    }
    return
  }
}
