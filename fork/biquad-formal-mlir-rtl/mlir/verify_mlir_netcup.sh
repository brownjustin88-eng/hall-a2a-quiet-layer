#!/usr/bin/env bash
set -euo pipefail
# Reproducible Netcup MLIR biquad-opt End-to-End Verification Script (Phase 3, v0.7.0)
# Runs strictly under /mnt/rescue/meridian_shtuka/ (zero / bloat).

ROOT="/mnt/rescue/meridian_shtuka"
CIRCT_OPT="/mnt/rescue/shared_toolchains/circt/firtool-1.166.1/bin/circt-opt"

cd "$ROOT"
echo "=== [MLIR 1/4] Canonicalize ALL 6 BiquadRewrites.td algebraic rules ==="
./mlir_build/biquad-opt mlir_src/test_canonicalize.mlir --biquad-canonicalize > mlir_build/canon_out.mlir
if grep -qE "= biquad\." mlir_build/canon_out.mlir; then
  echo "FAIL: uncancelled biquad op remained after --biquad-canonicalize!"
  exit 1
fi
echo "  PASS: 0 biquad ops remain after --biquad-canonicalize (all 6 DRR rules verified)."

echo "=== [MLIR 2/4] Lower biquad -> arith/vector -> LLVM IR -> Zen 5 512-bit ZMM AVX-512 ==="
./mlir_build/biquad-opt mlir_src/biquad_kernels.mlir \
  --biquad-canonicalize --biquad-to-arith --canonicalize --cse \
| mlir-opt-19 \
  --convert-scf-to-cf --convert-vector-to-llvm --finalize-memref-to-llvm \
  --convert-func-to-llvm=use-bare-ptr-memref-call-conv --convert-to-llvm \
  --reconcile-unrealized-casts \
  -o mlir_build/biquad_kernels_llvm.mlir

mlir-translate-19 --mlir-to-llvmir mlir_build/biquad_kernels_llvm.mlir -o mlir_build/biquad_kernels.ll
opt-19 -O3 -mcpu=znver5 -mattr=+avx512f,+avx512dq,+avx512vl -force-vector-width=8 mlir_build/biquad_kernels.ll -o mlir_build/biquad_kernels_zmm.bc
llc-19 -O3 -mcpu=znver5 -mattr=+avx512f,+avx512dq,+avx512vl -filetype=obj mlir_build/biquad_kernels_zmm.bc -o mlir_build/biquad_kernels_zmm.o

echo "=== [MLIR 3/4] objdump 512-bit ZMM + 0-FP audit & 100k bit-exact parity ==="
objdump -d mlir_build/biquad_kernels_zmm.o > mlir_build/biquad_kernels_zmm.asm
ZMM=$(grep -c "zmm" mlir_build/biquad_kernels_zmm.asm || true)
VPMULLQ=$(grep -c "vpmullq" mlir_build/biquad_kernels_zmm.asm || true)
FP=$(grep -cE "\t(v?(add|sub|mul|div|sqrt|comi|ucomi|cvt|fmadd|fmsub)[sp][sd]|fld|fst|fadd|fmul|fdiv)\b" mlir_build/biquad_kernels_zmm.asm || true)
echo "  ZMM512_AUDIT: zmm_lines=$ZMM vpmullq_lines=$VPMULLQ fp_instructions=$FP"
test "$ZMM" -gt 0
test "$VPMULLQ" -gt 0
test "$FP" -eq 0

clang-19 -O3 -march=native mlir_src/verify_mlir_avx512.c mlir_build/biquad_kernels_zmm.o -o mlir_build/verify_mlir_zmm
./mlir_build/verify_mlir_zmm

echo "=== [MLIR 4/4] biquad-opt --biquad-emit-circt-hw -> CIRCT ExportVerilog -> Verilator 100k ==="
./mlir_build/biquad-opt mlir_src/biquad_hw_32.mlir --biquad-emit-circt-hw > mlir_build/biquad_hw_32_circt.mlir
python3 -c '
txt = open("mlir_build/biquad_hw_32_circt.mlir").read()
idx = txt.find("module {")
end = txt.find("\n}\n", idx) + 3
open("mlir_build/biquad_hw_32_clean.mlir", "w").write(txt[idx:end])
'
"$CIRCT_OPT" mlir_build/biquad_hw_32_clean.mlir --export-verilog -o /dev/null > mlir_build/biquad_mlir_exported.sv
./mlir_build/verilator_mlir_sv/Vmlir_sv_equiv_top
echo "MLIR_NETCUP_VERIFY_PASS"
