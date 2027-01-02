#!/usr/bin/env bash
set -euo pipefail
# Reproducible Netcup Formal Rust-SMT (Verus) + Rust-to-Lean (cargo-hax) Verification Script (Phase 4, v0.7.0)

echo "=== [FORMAL 1/2] Verus SMT Proofs over Rust Datapath ==="
RUSTUP_HOME=/mnt/rescue/shared_toolchains/rustup \
  /mnt/rescue/shared_toolchains/verus/verus-x86-linux/verus \
  /mnt/rescue/meridian_shtuka/biquad-hax-verified/verus/biquad_verus_proofs.rs

echo "=== [FORMAL 2/2] cargo-hax -> Lean 4 Extraction & lake build ==="
cd /mnt/rescue/meridian_shtuka/biquad-hax-verified
export PATH="/mnt/rescue/shared_toolchains/hax:/root/.cargo/bin:$PATH"
export HAX_HOME="/mnt/rescue/shared_toolchains/hax_cache"
export ELAN_HOME="/mnt/rescue/shared_toolchains/elan"
CARGO_TARGET_DIR=/mnt/rescue/meridian_shtuka/hax_target cargo-hax into lean
cd proofs/lean
/usr/local/bin/lake build
if grep -rnE '\bsorry\b' BiquadHaxVerified/Extraction/Funs.lean BiquadHaxVerified/Extraction/Types.lean; then
  echo "FAIL: sorry found in Hax-extracted Lean files!"
  exit 1
fi
echo "FORMAL_NETCUP_VERIFY_PASS"
