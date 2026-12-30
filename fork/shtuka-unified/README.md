# `shtuka-unified` v0.6.0 — Zero-Float Sovereign Shtuka & Orla Resident Engine

100% zero-float (`0` `f32`/`f64` in source, `0` scalar-FP instructions in compiled `objdump`), `#![forbid(unsafe_code)]`, `-C overflow-checks=yes` Rust engine unifying:

1. **Single Canonical Ring (`src/core/ring.rs`)** over $R = \mathbb{Z}[\phi, \sqrt{2}]$ + exact fraction field `ZFractional4` ($K = \mathbb{Q}(\phi, \sqrt{2})$) + exact BigInt Sturm critical-interval lock.
2. **Prime Spectrum & Dynamic `AdaptiveSplitCrt4` (`src/prime_spectrum.rs`)** — `p = 2` safe, $R/47R \cong \mathbb{F}_{47}^2 \times \mathbb{F}_{47}^2$, dynamically selects enough split primes to avoid overflow past 350+ bits (verified on $T_{47}^{100}$).
3. **OSCAR-Verified Rank-3 Fundamental Unit Rescaler (`src/rescale.rs`)** — $(\phi, 1+\sqrt{2}, \phi+\sqrt{2})$ with 26-neighbor steepest descent on strictly convex `trace_form_q()` and exact `BigInt::bits()` (no `i64` truncation).
4. **Exact Polar-42 Disdyakis Dodecahedron (`src/disdyakis.rs`)** — 26 vertices, 72 edges, 48 enumerated triangular faces ($\chi = 2$, 2 faces/edge, 144/144 polar-42 dot products, 26/26 Q37 bijection).
5. **Canonical 586-Node `G_Dual` + Hecke `T_5`/`T_47` (88/88) + Simultaneous `352×352` Block C (`src/gdual_586.rs`)** — loaded strictly from `../sovereign-shtuka/data/{g3_control_2150.json,Q37_poles.json,grd.json}` with 6,220/6,220 semilinear round-trips and 88/88 exact zero-residual Schur solves.
6. **Aleph A2 Exact `Z[phi]` `PURE_PHI` Membrane (`src/pp_membrane.rs`)** — exact inequality $49 d^2 \le 672 - 304\phi$ reproducing `3,592` PP vs `2,150` CAN edges (`+1,442 = 1274 + 96 + 24 + 48`), `0` vs `26` isolates, `8.10×` thinner relative squared membrane, and lower Brandes bottleneck (`3.139× -> 3.099×`).
7. **Orla v0.6.0 Locked Q1–Q9 Blank-Slate Resident (`src/orla_resident.rs`)**:
   - Parallel `Q29` symplectic core + unweighted `PURE_PHI` conductance channel (`Q1`).
   - Port-0 injection, Tick-1 cortex-only sweep (`Psi_mon = 0`), Tick-2 full typed sweep + `104×104` Block C, `R_core^-1` cross-frame decay, reset on `>= 3` quiet frames, Stage-5 top-down constructive feedback before sight (`Q2`).
   - Signed Walsh-Hadamard 4-component spectral contrasts across 6 exact `Z[phi, sqrt(2)]` Goertzel channels + degree-weighted `D_mon` + Disdyakis 3-orbit flux `(axial_6, cubic_8, rhombic_12)` + lossless 52-bit 26-trit mask (`Q3`–`Q4`).
   - Dwell-compressed ordered landmarks + whole-utterance 26-pole summaries + strict cross-utterance `3/3` confirmation independence + cross-modal swapped-position control (`Q5`).
   - Two-field clash telemetry (`last_encounter_clash` + monotonic `lifetime_clash_count`), 3-tier growth controller (`lag 2..6` -> `432` local unfold -> `1,316` full inflation), idempotent `seq_id` dedup, and atomic SHA-256 `ORL6` checkpoints (`Q6`–`Q9`).
8. **Lean 4.37.1 Proofs (`lean/UnifiedShtukaVerified.lean`)** — 14 kernel-verified theorems (including `aleph_pp_horizon_exact`), 0 warnings, 0 `sorryAx`.

## Quick Verification

```bash
cd fork/shtuka-unified
RUSTFLAGS="-C overflow-checks=yes" cargo test --release
RUSTFLAGS="-C overflow-checks=yes" cargo run --release
python3 hermes_bridge_test.py
```

### Blank-Slate Observe-Only Run (`Q9.2`)

```bash
./target/release/shtuka_unified orla-observe-blank \
  data/wav/f2_moon.wav data/wav/f2_cat.wav \
  data/wav/f2_moon.wav data/wav/f2_cat.wav \
  data/wav/f2_moon.wav data/wav/f2_cat.wav \
  data/wav/f2_moon.wav data/wav/f2_cat.wav \
  --ckpt /tmp/orla_blank.orl6
```
