# `shtuka-unified` v0.7.0 — Zero-Float Sovereign Shtuka & Orla Resident Engine

100% zero-float (`0` `f32`/`f64` in source, `0` scalar-FP instructions in compiled `objdump`), `#![forbid(unsafe_code)]`, `-C overflow-checks=yes` Rust engine unifying:

1. **Single Canonical Ring (`src/core/ring.rs`)** over $R = \mathbb{Z}[\phi, \sqrt{2}]$ + exact fraction field `ZFractional4` ($K = \mathbb{Q}(\phi, \sqrt{2})$) + exact BigInt Sturm critical-interval lock.
2. **Prime Spectrum & Dynamic `AdaptiveSplitCrt4` (`src/prime_spectrum.rs`)** — `p = 2` safe, $R/47R \cong \mathbb{F}_{47}^2 \times \mathbb{F}_{47}^2$, dynamically selects enough split primes to avoid overflow past 350+ bits (verified on $T_{47}^{100}$).
3. **OSCAR-Verified Rank-3 Fundamental Unit Rescaler (`src/rescale.rs`)** — $(\phi, 1+\sqrt{2}, \phi+\sqrt{2})$ with 26-neighbor steepest descent on strictly convex `trace_form_q()` and exact `BigInt::bits()` (no `i64` truncation).
4. **Exact Polar-42 Disdyakis Dodecahedron (`src/disdyakis.rs`)** — 26 vertices, 72 edges, 48 enumerated triangular faces ($\chi = 2$, 2 faces/edge, 144/144 polar-42 dot products, 26/26 Q37 bijection).
5. **Canonical 586-Node `G_Dual` + Hecke `T_5`/`T_47` (88/88) + Simultaneous `352×352` Block C (`src/gdual_586.rs`)** — loaded strictly from `../sovereign-shtuka/data/{g3_control_2150.json,Q37_poles.json,grd.json}` with 6,220/6,220 semilinear round-trips and 88/88 exact zero-residual Schur solves.
6. **Aleph A2 Exact `Z[phi]` `PURE_PHI` Membrane (`src/pp_membrane.rs`)** — exact inequality $49 d^2 \le 672 - 304\phi$ reproducing `3,592` PP vs `2,150` CAN edges (`+1,442 = 1274 + 96 + 24 + 48`), `0` vs `26` isolates, `8.10×` thinner relative squared membrane, and lower Brandes bottleneck (`3.139× -> 3.099×`).
7. **Orla v0.7.0 Locked Q1–Q9 Blank-Slate Resident + Live Multi-Scale Mesh Unfolding (`src/orla_resident.rs`, `src/runtime_unfold.rs`)**:
   - Live runtime scale transitions `404 -> 432` (canonical bridge-11 pole `402` unfold, 32 exact Block C solves) `-> 1,316` (full `9,182`-edge `G(4)`, Tick-1 cortex-only `0/182` active poles, `182/182` exact `728×728` Block C zero-residual) `-> 404` deflate with exact zero-division $\pi_* \circ \pi^* = \mathrm{id}$ (`404/404`).
   - Atomic SHA-256 `ORL7` checkpoints (backward-compatible with `ORL6`, cold-reload parity at live 1,316 scale).
8. **Verified Pure-$\mathbb{Z}[\phi]$ Geometric & Segregated $\mathbb{Z}[\tau]$ Coprocessor Upgrades (`src/poly_geom_v07.rs`)**:
   - Verified `2R_1..2R_4` order-5 cyclic rotations + `J_48 = I_6 ⊗ J_8` (`48/48`).
   - Exact `lcm=66` 62-vertex Polar-Dual Disdyakis Triacontahedron matching canonical `grd.json` (`62/62` faces, `360` exact $C=330+330\phi$ hits, `7,080` strict inequalities).
   - Optional 12-vertex Great Icosahedron 30-chord express bypass on `G_Dual` compressing diameter `15 -> 4` and exact avg path `900/119 -> 368/119` (canonical `G_Dual` untouched).
   - Exact `26×26` $L_{\mathrm{mono}}$ / golden shunting $P_{\mathrm{mono}} = I - (34-21\phi)L_{\mathrm{mono}}$ mass-conserving contraction.
   - Compile-time segregated `ztau_coprocessor` (`ZTau`, zero conversions into `ring::R`, `1,331/1,331` exact).
9. **Lean 4.37.1 Proofs (`lean/UnifiedShtukaVerified.lean`)** — 17 kernel-verified theorems (including `dt62_polar_duality_exact`, `ztau_snub_circumradius_exact`, universal `ztau_torsion_kernel_universal`), 0 warnings, 0 `sorryAx`.

See also sibling packages on this branch:
- `../cavity-emulator-zf/`: Tier-1 zero-float Part 8A coupled-cavity & pneumatic ternary physics emulator (`Gate U18`, `5.33e-8` drift vs isolated `f64` oracle).
- `../biquad-formal-mlir-rtl/`: standalone `biquad-opt` MLIR compiler (`646–863 M` ring-muls/sec Zen 5 512-bit ZMM AVX-512, `0` FP, CIRCT ExportVerilog `100k/100k`), Verus SMT (`22/22`), `cargo-hax` Lean `4.36.0` extraction (`3,697` jobs, `0` sorry), and OpenROAD `26Q4` post-route Sky130HD + ASAP7 GDSII signoff receipts (`4/4` runs, `0` DRC).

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
