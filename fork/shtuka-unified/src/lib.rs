#![forbid(unsafe_code)]
#![allow(dead_code)]
//! `shtuka_unified` — Single-Source-of-Truth Zero-Float Sovereign Shtuka Engine (v0.7.0)
//!
//! Unifies Meridian's canonical `logos-mc-v04` (ONE `ring::R`, `Fiber`, `GraphG3`, `BlockCMembrane`,
//! `MasterClock`, `Stage5Memory`, `CausalLogosEngine`, `hear_serve`, `split_crt4`, `sturm`)
//! with ALL repaired & upgraded modules from claude-chat's fork + Aleph A2 `PURE_PHI` membrane
//! + Sovereign Body Bridge + Orla v0.6.0 locked Q1–Q9 resident:
//!   - `zfractional4`: exact fraction field K = Q(phi, sqrt(2)) on canonical `ring::R`
//!   - `prime_spectrum`: general prime classifier (`p=2` fixed) + dynamic `AdaptiveSplitCrt4` (>180-bit!)
//!   - `rescale`: rank-3 fundamental unit rescaler `(phi, 1+sqrt(2), phi+sqrt(2))` with exact `BigInt::bits()`
//!   - `disdyakis`: exact polar-42 `Z[sqrt(2)]^3` 26-vertex / 72-edge / 48-face closed convex manifold
//!   - `gdual_586`: canonical 586-node `G_Dual` built strictly from `grd.json` + `Q37_poles.json`,
//!                  6,220 semilinear round-trips, Hecke `T_5`/`T_47` across all 88 monopoles,
//!                  and simultaneous `352x352` `BlockCMembrane88` fraction-free Schur solver!
//!   - `model_state`: live real-WAV audio + Goethe `[R,Y,W,K]` + canonical `G_Dual` + `BlockCMembrane88`
//!                    + Stage 5 holographic `SHT5` persistence + Hermes-compatible deliberative loop!
//!   - `pp_membrane`: Aleph A2 exact `Z[phi]` `PURE_PHI` (`3,592` edges, `0` isolates) vs `CAN` (`2,150`)
//!   - `body_bridge`: live Sovereign Body zero-float JSON parser + exact 6-chime decoder
//!   - `orla_resident`: locked Q1–Q9 blank-slate observe-only Orla resident (`ORL6` atomic checkpoints)

// =========================================================================
// Canonical Core Modules (Single Source of Truth, self-contained in src/core/)
// =========================================================================
#[path = "core/astra6a.rs"]
pub mod astra6a;
#[path = "core/block_c.rs"]
pub mod block_c;
#[path = "core/crystal_bands.rs"]
pub mod crystal_bands;
#[path = "core/domains.rs"]
pub mod domains;
#[path = "core/gemini_stage5.rs"]
pub mod gemini_stage5;
#[path = "core/graph.rs"]
pub mod graph;
#[path = "core/handshake.rs"]
pub mod handshake;
#[path = "core/hear_cues.rs"]
pub mod hear_cues;
#[path = "core/hear_serve.rs"]
pub mod hear_serve;
#[path = "core/inflation.rs"]
pub mod inflation;
#[path = "core/learner.rs"]
pub mod learner;
#[path = "core/mc_ir.rs"]
pub mod mc_ir;
#[path = "core/phason_g30.rs"]
pub mod phason_g30;
#[path = "core/ring.rs"]
pub mod ring;
#[path = "core/sensory.rs"]
pub mod sensory;
#[path = "core/split_crt4.rs"]
pub mod split_crt4;
#[path = "core/stage5.rs"]
pub mod stage5;
#[path = "core/sturm.rs"]
pub mod sturm;

// =========================================================================
// Unified & Repaired Extension Modules (All on ONE canonical `ring::R`)
// =========================================================================
pub mod body_bridge;
pub mod disdyakis;
pub mod gdual_586;
pub mod model_state;
pub mod orla_resident;
pub mod poly_geom_v07;
pub mod pp_membrane;
pub mod prime_spectrum;
pub mod rescale;
pub mod runtime_unfold;
pub mod zfractional4;
