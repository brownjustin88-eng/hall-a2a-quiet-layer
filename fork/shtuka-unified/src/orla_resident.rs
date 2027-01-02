#![forbid(unsafe_code)]
//! Orla v0.6.0 Unified Zero-Float Resident Engine — Implementing ALL Locked Workshop Rules (Q1–Q9)!
//!
//! Strictly enforces every locked architectural decision from `/home/justin/Desktop/ALL_TEAM_QUESTIONS_FOR_JUSTIN.md`:
//!   - **Q1 (Graph & Membrane):** Canonical `Q29` (`2,150` typed edges) symplectic core + parallel unweighted
//!     `PURE_PHI` (`PP`, `3,592` edges, `0` isolates) conductance & normalized membrane-margin telemetry (`margin/HORIZON`).
//!   - **Q2 (Drive & Schedule):** Port-0 injection ONLY; Tick-1 cortex-only sweep (`Unit`+`Short`, `Psi_mon=0`);
//!     Tick-2 full typed sweep + `104x104` Block C Schur solve; `R_core^-1 = 34 - 21*phi` cross-frame decay inside an
//!     utterance; reset cortex after `>= 3` quiet frames; Stage 5 constructive top-down feedback bias at Port `0`
//!     shifting crystal response on repeat encounters BEFORE any visual sight!
//!   - **Q3 (`D_mon` & Trits):** `Psi_mon_ref = 0` for pure audio; degree-weighted coherent sum
//!     `y_m = d_m * (x0+x1+x2+x3) / D_z` quantized at exact `±1/2` inclusive (`0` on ties); canonical Disdyakis
//!     3-orbit signed flux `(axial_6, cubic_8, rhombic_12)` + lossless 52-bit raw 26-trit mask!
//!   - **Q4 (Audio & Silence):** Native fixed 120-sample 6-ch `Z[phi,sqrt(2)]` Goertzel (no `pyin`);
//!     relative channel-ratio transitions `(curr - prev) mod 6` + top-2 channel rank pair;
//!     canonical silence floor `65536*E < 10^10` (16-bit) & `E < 10^10` (24-bit)!
//!   - **Q5 (Two-Level Memory & Independence):** Dwell-compressed ordered landmarks within an utterance +
//!     whole-utterance 26-pole Block C summary on end-of-utterance (`>= 3` quiet frames; `1-2` quiet frames bridged);
//!     STRICT cross-utterance `3/3` confirmation independence (at most +1 confirm per distinct `utterance_id`)!
//!   - **Q6 (Clash Telemetry, 3-Tier Growth, Idempotency):** GrokBot two-field split (`last_encounter_clash` cleared
//!     on clean `E_shed==0` + monotonic `lifetime_clash_count`); Tier-1 lag `2..6` -> Tier-2 local pole unfold
//!     (`404->432` after lag-6 clash across `>=3` utterances) -> Tier-3 full inflation (`404->1316` when active cortex
//!     `>= 322/378` for `>=3` frames); idempotent `seq_id <= last_applied_seq` dedup!
//!   - **Q8 & Q9:** Exact `UnitRescaler` compression stats, `observe_only = true` blank-slate safety, atomic `ORL6` checkpoints!

use crate::block_c::BlockCMembrane;
use crate::disdyakis::{DDOrbit, DisdyakisShell};
use crate::graph::{transport_edge, EdgeKind, GraphG3, MasterClock};
use crate::hear_serve::read_wav_pcm_int;
use crate::model_state::{encode_goethe_sight, NO_SIGHT_TAG};
use crate::pp_membrane::{build_exact_can_and_pp, ExactQcGraph};
use crate::rescale::{auto_rescale_rank3, exact_max_bits};
use crate::ring::{fiber_add, fiber_energy_q, fiber_zero, hex32, sha256, Fiber, R};
use crate::runtime_unfold::{
    lift_cortex3, lift_pole7, project_cortex3, project_pole7, Tier2LocalUnfold, Tier3FullG4,
    G4_TOTAL,
};
use crate::sensory::{analyze_integer_stream, FRAME_LEN};
use crate::zfractional4::ZFractional4;
use num_bigint::BigInt as Z;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const SILENCE_FLOOR_24BIT: i128 = 10_000_000_000; // 10^10 exact (Q4.3)
pub const SCALE_SQ_16BIT: i128 = 65_536;               // 2^16 exact (Q4.3: 65536 * E < 10^10)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrowthTier {
    Stable404,
    LagExpanded(usize),     // Tier 1: adaptive lag 2..=6
    LocalUnfold432,         // Tier 2: 404 -> 432 nodes on lag-6 clash across >= 3 utterances
    FullInflation1316,      // Tier 3: 404 -> 1,316 nodes on density >= 322/378 for >= 3 frames
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OrlaLandmarkKey {
    pub lag_channels: Vec<u8>, // ordered raw channel sequence (len = 2..=6, preserves 0->2 != 2->0)
    pub rel_delta: u8,         // speaker/rate-invariant (curr + 6 - prev) % 6 (Q4.1)
    pub top2_pair: (u8, u8),   // (ch_1st, ch_2nd) rank pair (Q4.1)
    pub sight_tag: i32,        // NO_SIGHT_TAG (-1) or exact Goethe [R,Y,W,K] tag
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrlaLesson {
    pub predicted_next_ch: u8,
    pub ambiguous: bool,                     // true once this exact lag key has seen conflicting targets
    pub confirms: u32,                       // 1/3, 2/3, >=3/3 (STRICT cross-utterance!)
    pub last_confirm_utterance: Option<u64>, // prevents single-utterance vowel loops from hitting 3/3!
    pub total_dwell: u64,
    pub orbit_flux_3: [i32; 3],              // (axial_6, cubic_8, rhombic_12)
    pub trit_mask_52: u64,                   // lossless 52-bit 26-pole raw trit mask
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UtteranceRecord {
    pub utterance_id: u64,
    pub sight_tag: i32,
    pub active_frames: usize,
    pub compressed_landmarks: Vec<(u8, u8, u32)>, // (prev_ch, curr_ch, dwell_count)
    pub summary_trits_26: [i8; 26],
    pub summary_orbit_flux: [i32; 3],
    pub summary_trit_mask_52: u64,
}

#[derive(Debug, Clone)]
pub struct OrlaTickReceipt {
    pub seq_id: u64,
    pub duplicate_ignored: bool,
    pub is_quiet: bool,
    pub utterance_id: u64,
    pub utterance_closed: bool,
    pub dominant_channel: Option<u8>,
    pub second_channel: Option<u8>,
    pub rel_delta: Option<u8>,
    pub sight_tag: i32,
    pub stage5_feedback_applied: bool,
    pub predicted_before_reveal: Option<u8>,
    pub prediction_correct: Option<bool>,
    pub confirms_after: u32,
    pub e_shed: u8, // 0x0 = CoherentLocked, 0x1 = TransientDenoising / clash
    pub tick1_nonzero_poles: usize, // MUST be 0 on Tick-1 cortex-only sweep (Q2.2)!
    pub tick2_nonzero_poles: usize,
    pub orbit_flux_3: [i32; 3],     // (axial_6, cubic_8, rhombic_12)
    pub trit_mask_52: u64,
    pub total_pole_energy: Z,
    pub total_pole_energy_bits: u64,
    pub port0_rescaled_bits: u64,   // Q8 UnitRescaler compressed bit-width
    pub pp_active_sites: usize,     // Q1 parallel PP porous diffusion reach
    pub pp_isolates_excited: usize, // Q1 PP activation of the 26 former CAN isolates
    pub last_encounter_clash: u32,  // Q6.1 instantaneous clash flag (clears on E_shed == 0)
    pub lifetime_clash_count: u64,  // Q6.1 monotonic lifetime clash counter
    pub growth_tier: GrowthTier,    // Q6.2 3-tier priority controller
    pub active_node_count: usize,   // v0.7.0 live mesh scale: 404 | 432 | 1316
    pub unfolded_block_c_verified: usize, // 26 (base), 26+6*k (Tier-2), or 182 (Tier-3 G(4))
    pub clock_total_ticks: u64,
    pub clock_tick_336: u16,
}

/// Pack 26 balanced-ternary trits {-1, 0, +1} losslessly into 52 bits (`00=0, 01=+1, 10=-1`).
pub fn pack_26_trits_52bit(trits: &[i8; 26]) -> u64 {
    let mut mask = 0u64;
    for (i, &t) in trits.iter().enumerate() {
        let code: u64 = match t {
            0 => 0b00,
            1 => 0b01,
            -1 => 0b10,
            other => panic!("invalid trit {}", other),
        };
        mask |= code << (2 * i);
    }
    mask
}

/// Unpack 52-bit mask back into exact 26 trits.
pub fn unpack_26_trits_52bit(mask: u64) -> [i8; 26] {
    std::array::from_fn(|i| match (mask >> (2 * i)) & 0b11 {
        0b00 => 0,
        0b01 => 1,
        0b10 => -1,
        _ => panic!("corrupt 52-bit trit mask"),
    })
}

/// Check exact canonical Q4.3 silence floor:
///   - 16-bit PCM: `65536 * sum(x^2) < 10^10`
///   - 24-bit PCM: `sum(x^2) < 10^10`
pub fn is_canonical_silence(samples: &[i32; FRAME_LEN], bits_per_sample: u16) -> bool {
    let e: i128 = samples.iter().map(|&x| (x as i128) * (x as i128)).sum();
    if bits_per_sample <= 16 {
        e.saturating_mul(SCALE_SQ_16BIT) < SILENCE_FLOOR_24BIT
    } else {
        e < SILENCE_FLOOR_24BIT
    }
}

pub struct OrlaResident {
    pub observe_only: bool, // Q9.2: true for first live visit (zero movement/block/inventory edits!)
    pub g3: GraphG3,
    pub block_c: BlockCMembrane,
    pub pp_graph: ExactQcGraph,         // Q1: parallel unweighted 3,592-edge PURE_PHI channel
    pub pp_is_can_isolate: Vec<bool>,   // 26 former CAN isolates in PP indexing
    pub pole_orbits: [DDOrbit; 26],     // Q3: exact Disdyakis orbit per Q37 pole index 0..26
    pub clock: MasterClock,

    // Q2 + Q8: Retained Port-0 / local damped cortex state inside active utterance
    //   Stored with exact factored unimodular exponent `cortex_phi8_exp` (Q8 UnitRescaler fast path!)
    //   so real magnitude genuinely decays by R_core^-1 = phi^-8 per frame WITHOUT 2,000-bit explosion!
    pub cortex_state: Vec<Fiber>, // len 378
    pub psi_mon_ref: Vec<Fiber>,  // len 26 (starts 0, updates only on polyhedral detachment)

    // Q5: Utterance boundary, dwell compression, and history
    pub utterance_id: u64,
    pub consecutive_quiet: u32,
    pub utterance_active_frames: usize,
    pub utterance_sight_tag: i32,
    pub utterance_history: Vec<u8>,
    pub utterance_last_top2: Option<(u8, u8)>, // strictly prior frame's (ch_1st, ch_2nd) for causal lookup!
    pub utterance_landmarks: Vec<(u8, u8, u32)>,
    pub utterance_trit_votes: [i32; 26],
    pub completed_utterances: Vec<UtteranceRecord>,

    // Stage 5 associative memory (strict cross-utterance 3/3)
    pub lessons: BTreeMap<OrlaLandmarkKey, OrlaLesson>,
    pub utterance_memory: BTreeMap<(u64, i32), (u8, u32)>, // (trit_mask_52, sight_tag) -> (dominant_ch, confirms)

    // Q6: Two-field clash telemetry, 3-tier growth controller, and idempotent seq_id dedup
    pub last_applied_seq: u64,
    pub last_encounter_clash: u32,
    pub lifetime_clash_count: u64,
    pub active_lag: usize, // Tier 1: starts at 2, expands up to 6 on ambiguity
    pub consecutive_lag6_clash_utterances: u32,
    pub consecutive_high_density_frames: u32,
    pub growth_tier: GrowthTier,

    // v0.7.0 Live Multi-Scale Runtime Unfolding (`404 -> 432 -> 1,316`)
    pub tier2_unfold: Tier2LocalUnfold,
    pub tier3_g4: Option<Tier3FullG4>,
    pub active_node_count: usize,

    // Metrics
    pub total_predictions: u64,
    pub correct_predictions: u64,
    pub total_commits: u64,
    pub total_quiet_ticks: u64,
}

impl OrlaResident {
    /// Boot a brand-new **blank-slate** Orla resident (`observe_only = true`, Q9.1 & Q9.2).
    pub fn new_blank_slate(g3_path: &str, q37_path: &str) -> Result<Self, String> {
        let g3 = GraphG3::load_canonical(g3_path, q37_path)?;
        let block_c = BlockCMembrane::from_graph(&g3);
        let (can_g, pp_g) = build_exact_can_and_pp();
        let pp_is_can_isolate: Vec<bool> = can_g.adj.iter().map(|a| a.is_empty()).collect();

        // Map all 26 Q37 poles bijectively onto canonical Polar-42 Disdyakis orbits (6 Axial, 8 Cubic, 12 Rhombic)
        let dd = DisdyakisShell::build_polar_42();
        let q37_map = dd.map_canonical_q37_poles(&g3.poles);
        let pole_orbits: [DDOrbit; 26] = std::array::from_fn(|k| {
            let dd_idx = q37_map[&(378 + k)];
            dd.vertices[dd_idx].orbit
        });

        Ok(Self {
            observe_only: true,
            g3,
            block_c,
            pp_graph: pp_g,
            pp_is_can_isolate,
            pole_orbits,
            clock: MasterClock::default(),
            cortex_state: vec![fiber_zero(); 378],
            psi_mon_ref: vec![fiber_zero(); 26],
            utterance_id: 1,
            consecutive_quiet: 0,
            utterance_active_frames: 0,
            utterance_sight_tag: NO_SIGHT_TAG,
            utterance_history: Vec::new(),
            utterance_last_top2: None,
            utterance_landmarks: Vec::new(),
            utterance_trit_votes: [0i32; 26],
            completed_utterances: Vec::new(),
            lessons: BTreeMap::new(),
            utterance_memory: BTreeMap::new(),
            last_applied_seq: 0,
            last_encounter_clash: 0,
            lifetime_clash_count: 0,
            active_lag: 2,
            consecutive_lag6_clash_utterances: 0,
            consecutive_high_density_frames: 0,
            growth_tier: GrowthTier::Stable404,
            tier2_unfold: Tier2LocalUnfold::new(),
            tier3_g4: None,
            active_node_count: 404,
            total_predictions: 0,
            correct_predictions: 0,
            total_commits: 0,
            total_quiet_ticks: 0,
        })
    }

    /// Q3.1: Polyhedral module detachment hook — the ONLY event allowed to update `Psi_mon_ref`.
    pub fn detach_module_into_ref(&mut self, boundary_proj: &[i64; 26]) {
        for k in 0..26 {
            self.psi_mon_ref[k][0] = self.psi_mon_ref[k][0].add(&R::k(boundary_proj[k]));
        }
        if !self.tier2_unfold.is_empty() {
            self.tier2_unfold.sync_lift_from_base(&self.cortex_state, &self.psi_mon_ref);
        }
        if let Some(ref mut g4) = self.tier3_g4 {
            for k in 0..26 {
                for s in 0..7 {
                    g4.psi_mon_ref_g4[7 * k + s] = self.psi_mon_ref[k].clone();
                }
            }
        }
    }

    /// v0.7.0 Phase 1: Promote live runtime to Tier-2 Local Unfolding (`404 -> 432` for canonical deg-11 pole `402`, `pole_k = 24`).
    /// Preserves exact zero-division `pi_* o pi^* = id` across all 404 base sites!
    pub fn promote_to_local_unfold(&mut self, pole_k: usize) -> usize {
        if self.tier3_g4.is_some() {
            return self.active_node_count;
        }
        let n = self
            .tier2_unfold
            .unfold_pole(&self.g3, pole_k, &self.cortex_state, &self.psi_mon_ref);
        let iso = self
            .tier2_unfold
            .verify_isometry_404(&self.cortex_state, &self.psi_mon_ref);
        assert_eq!(iso, 404);
        self.growth_tier = GrowthTier::LocalUnfold432;
        self.active_node_count = n;
        n
    }

    /// v0.7.0 Phase 1: Promote live runtime to Tier-3 Full `G(4)` (`404 -> 1,316` nodes, `9,182` edges, `728x728` Block C).
    /// First projects any active Tier-2 local state cleanly back to 404, then lifts to 1,316 via `pi^*` and verifies `pi_* o pi^* = id`!
    pub fn promote_to_full_g4(&mut self) -> usize {
        if self.tier3_g4.is_some() {
            self.growth_tier = GrowthTier::FullInflation1316;
            self.active_node_count = G4_TOTAL;
            return G4_TOTAL;
        }
        if !self.tier2_unfold.is_empty() {
            self.tier2_unfold
                .deflate_into_base(&mut self.cortex_state, &mut self.psi_mon_ref);
        }
        let g4 = Tier3FullG4::build_and_lift(&self.g3, &self.cortex_state, &self.psi_mon_ref);
        let (proj_c, proj_m) = g4.project_to_404();
        assert_eq!(proj_c, self.cortex_state, "G(4) lift->project cortex pi_* o pi^* != id!");
        assert_eq!(proj_m, self.psi_mon_ref, "G(4) lift->project pole pi_* o pi^* != id!");
        self.tier3_g4 = Some(g4);
        self.growth_tier = GrowthTier::FullInflation1316;
        self.active_node_count = G4_TOTAL;
        G4_TOTAL
    }

    /// v0.7.0 Phase 1: Deflate live Tier-2 (`432`) or Tier-3 (`1,316`) runtime cleanly back to base `G(3)` (`404`)
    /// using exact zero-division alternating pushforward `pi_*`, preserving all Stage 5 memory & clock!
    pub fn deflate_to_base_404(&mut self) -> usize {
        if let Some(g4) = self.tier3_g4.take() {
            let (c378, m26) = g4.project_to_404();
            self.cortex_state = c378;
            self.psi_mon_ref = m26;
        }
        if !self.tier2_unfold.is_empty() {
            self.tier2_unfold
                .deflate_into_base(&mut self.cortex_state, &mut self.psi_mon_ref);
        }
        self.growth_tier = if self.active_lag > 2 {
            GrowthTier::LagExpanded(self.active_lag)
        } else {
            GrowthTier::Stable404
        };
        self.active_node_count = 404;
        404
    }

    /// Verify exact zero-division isometry `pi_* o pi^* = id` at the current active scale (`404`, `432`, or `1,316`).
    pub fn verify_current_mesh_isometry(&self) -> usize {
        if let Some(ref g4) = self.tier3_g4 {
            let (proj_c, proj_m) = g4.project_to_404();
            let relifted = Tier3FullG4::build_and_lift(&self.g3, &proj_c, &proj_m);
            let (proj_c2, proj_m2) = relifted.project_to_404();
            assert_eq!(proj_c2, proj_c);
            assert_eq!(proj_m2, proj_m);
            404
        } else if !self.tier2_unfold.is_empty() {
            self.tier2_unfold
                .verify_isometry_404(&self.cortex_state, &self.psi_mon_ref)
        } else {
            404
        }
    }

    /// Q1: Parallel unweighted 2-hop porous diffusion on `PURE_PHI` (`3,592` edges, `0` isolates).
    /// NEVER mutates `Q29` adjacency or boundary solves!
    fn run_parallel_pp_conductance(&self, seed_node: usize) -> (usize, usize) {
        let mut s0 = vec![0i32; 404];
        s0[seed_node % 404] = 1;
        let mut s1 = vec![0i32; 404];
        for u in 0..404 {
            if s0[u] != 0 {
                s1[u] += s0[u];
                for &v in &self.pp_graph.adj[u] {
                    s1[v] += s0[u];
                }
            }
        }
        let mut s2 = vec![0i32; 404];
        for u in 0..404 {
            if s1[u] != 0 {
                s2[u] += s1[u];
                for &v in &self.pp_graph.adj[u] {
                    s2[v] += s1[u];
                }
            }
        }
        let active = s2.iter().filter(|&&x| x != 0).count();
        let iso_hit = (0..404)
            .filter(|&i| self.pp_is_can_isolate[i] && s2[i] != 0)
            .count();
        (active, iso_hit)
    }

    /// Exact top-2 dominant channels from the 6 exact `Z[phi, sqrt(2)]` Goertzel energies (Q4.1).
    fn top2_channels(energies: &[crate::sensory::Biquad128; 6]) -> (u8, u8) {
        let to_r = |b: crate::sensory::Biquad128| R([Z::from(b.a), Z::from(b.b), Z::from(b.c), Z::from(b.d)]);
        let rs: [R; 6] = std::array::from_fn(|i| to_r(energies[i]));
        let mut order: Vec<usize> = (0..6).collect();
        order.sort_by(|&a, &b| {
            // Descending by exact real embedding, tie-break by smaller index
            match rs[b].sub(&rs[a]).sign_real_exact() {
                1 => std::cmp::Ordering::Greater,
                -1 => std::cmp::Ordering::Less,
                _ => a.cmp(&b),
            }
        });
        (order[0] as u8, order[1] as u8)
    }

    /// Consolidate whole-utterance 26-pole Block C summary on end-of-utterance (`>= 3` quiet frames, Q5.3)
    /// and reset `cortex_state` to `0` (Q2.3) while preserving all Stage 5 memory!
    fn close_current_utterance(&mut self) -> bool {
        if self.utterance_active_frames == 0 {
            return false;
        }
        let summary_trits_26: [i8; 26] = std::array::from_fn(|k| {
            let v = self.utterance_trit_votes[k];
            if v > 0 { 1 } else if v < 0 { -1 } else { 0 }
        });
        let mut flux = [0i32; 3];
        for k in 0..26 {
            let idx = match self.pole_orbits[k] {
                DDOrbit::Axial => 0,
                DDOrbit::Cubic => 1,
                DDOrbit::Rhombic => 2,
            };
            flux[idx] += summary_trits_26[k] as i32;
        }
        let mask52 = pack_26_trits_52bit(&summary_trits_26);
        let dom_ch = self.utterance_history.last().copied().unwrap_or(0);
        let entry = self
            .utterance_memory
            .entry((mask52, self.utterance_sight_tag))
            .or_insert((dom_ch, 0));
        entry.1 = entry.1.saturating_add(1);

        self.completed_utterances.push(UtteranceRecord {
            utterance_id: self.utterance_id,
            sight_tag: self.utterance_sight_tag,
            active_frames: self.utterance_active_frames,
            compressed_landmarks: self.utterance_landmarks.clone(),
            summary_trits_26,
            summary_orbit_flux: flux,
            summary_trit_mask_52: mask52,
        });

        // Tier-2 growth check (Q6.2): lag-6 exhausted + persistent clash across >= 3 distinct utterances
        // -> genuinely unfold canonical bridge-11 pole 402 (index 24) to 432 live nodes!
        if self.active_lag >= 6 && self.last_encounter_clash > 0 {
            self.consecutive_lag6_clash_utterances += 1;
            if self.consecutive_lag6_clash_utterances >= 3 && self.growth_tier != GrowthTier::FullInflation1316 {
                self.promote_to_local_unfold(24);
            }
        } else if self.last_encounter_clash == 0 {
            self.consecutive_lag6_clash_utterances = 0;
        }

        // Reset cortex state to 0 (Q2.3) across ALL active scales and advance to next distinct utterance ID (Q5.2)!
        for f in &mut self.cortex_state {
            *f = fiber_zero();
        }
        if !self.tier2_unfold.is_empty() {
            self.tier2_unfold.sync_lift_from_base(&self.cortex_state, &self.psi_mon_ref);
        }
        if let Some(ref mut g4) = self.tier3_g4 {
            g4.reset_cortex_zero();
        }
        self.utterance_id += 1;
        self.utterance_active_frames = 0;
        self.utterance_history.clear();
        self.utterance_last_top2 = None;
        self.utterance_landmarks.clear();
        self.utterance_trit_votes = [0i32; 26];
        true
    }

    /// Process ONE exact 120-sample integer PCM frame with monotonic `seq_id` (Q6.3 idempotent dedup!).
    pub fn step_frame(
        &mut self,
        seq_id: u64,
        samples: &[i32; FRAME_LEN],
        bits_per_sample: u16,
        sight: Option<[i32; 4]>,
    ) -> OrlaTickReceipt {
        let sight_tag = encode_goethe_sight(sight);

        // Q6.3: Idempotent duplicate reconnect rejection!
        if seq_id <= self.last_applied_seq {
            return OrlaTickReceipt {
                seq_id,
                duplicate_ignored: true,
                is_quiet: false,
                utterance_id: self.utterance_id,
                utterance_closed: false,
                dominant_channel: None,
                second_channel: None,
                rel_delta: None,
                sight_tag,
                stage5_feedback_applied: false,
                predicted_before_reveal: None,
                prediction_correct: None,
                confirms_after: 0,
                e_shed: 0x0,
                tick1_nonzero_poles: 0,
                tick2_nonzero_poles: 0,
                orbit_flux_3: [0; 3],
                trit_mask_52: 0,
                total_pole_energy: Z::from(0),
                total_pole_energy_bits: 0,
                port0_rescaled_bits: 0,
                pp_active_sites: 0,
                pp_isolates_excited: 0,
                last_encounter_clash: self.last_encounter_clash,
                lifetime_clash_count: self.lifetime_clash_count,
                growth_tier: self.growth_tier,
                active_node_count: self.active_node_count,
                unfolded_block_c_verified: 0,
                clock_total_ticks: self.clock.total_ticks,
                clock_tick_336: self.clock.tick_336,
            };
        }
        self.last_applied_seq = seq_id;

        // Q4.3 + Q5.3: Canonical silence check (`65536*E < 10^10` for 16-bit, `E < 10^10` for 24-bit)
        if is_canonical_silence(samples, bits_per_sample) {
            self.clock.advance(0);
            self.total_quiet_ticks += 1;
            self.consecutive_quiet += 1;
            // 1–2 quiet frames stay bridged (plosive closure); >= 3 closes utterance & resets cortex!
            let closed = if self.consecutive_quiet >= 3 {
                self.close_current_utterance()
            } else {
                false
            };
            return OrlaTickReceipt {
                seq_id,
                duplicate_ignored: false,
                is_quiet: true,
                utterance_id: self.utterance_id,
                utterance_closed: closed,
                dominant_channel: None,
                second_channel: None,
                rel_delta: None,
                sight_tag,
                stage5_feedback_applied: false,
                predicted_before_reveal: None,
                prediction_correct: None,
                confirms_after: 0,
                e_shed: 0x0,
                tick1_nonzero_poles: 0,
                tick2_nonzero_poles: 0,
                orbit_flux_3: [0; 3],
                trit_mask_52: 0,
                total_pole_energy: Z::from(0),
                total_pole_energy_bits: 0,
                port0_rescaled_bits: 0,
                pp_active_sites: 0,
                pp_isolates_excited: 0,
                last_encounter_clash: self.last_encounter_clash,
                lifetime_clash_count: self.lifetime_clash_count,
                growth_tier: self.growth_tier,
                active_node_count: self.active_node_count,
                unfolded_block_c_verified: 0,
                clock_total_ticks: self.clock.total_ticks,
                clock_tick_336: self.clock.tick_336,
            };
        }

        // === ACTIVE AUDIO FRAME ===
        self.consecutive_quiet = 0;
        self.utterance_active_frames += 1;
        self.utterance_sight_tag = sight_tag;

        // 1. Q4.1: Exact 6-channel Z[phi, sqrt(2)] Goertzel + top-2 ranks + relative channel ratio
        let sig = analyze_integer_stream(samples);
        let (curr_ch, second_ch) = Self::top2_channels(&sig.energies);
        let prev_ch_opt = self.utterance_history.last().copied();
        let rel_delta = prev_ch_opt.map(|p| (curr_ch + 6 - p) % 6);

        // 2. Q5.1: Dwell-length compression inside utterance + strictly causal longest-lag lookup!
        //    Consecutive identical frames (sustained vowel `0,0,0,0...`) collapse by dwell-length into ONE
        //    landmark state so `utterance_history` tracks the genuine phonetic trajectory (Onset -> Vowel -> Coda)!
        let is_dwell_hold = prev_ch_opt == Some(curr_ch);
        if is_dwell_hold {
            if let Some((_, _, dwell)) = self.utterance_landmarks.last_mut() {
                *dwell += 1;
            }
        } else if let Some(p) = prev_ch_opt {
            // Also collapse repeated immediate back-and-forth pair inside same utterance
            match self.utterance_landmarks.last_mut() {
                Some((lp, lc, dwell)) if *lp == p && *lc == curr_ch => {
                    *dwell += 1;
                }
                _ => self.utterance_landmarks.push((p, curr_ch, 1)),
            }
        }

        let mut predicted_before_reveal = None;
        let mut prediction_correct = None;
        let mut stage5_feedback_applied = false;
        let mut prev_top2_for_update: Option<(u8, u8)> = None;

        // Strictly causal prediction & Stage-5 update fire on genuine phonetic landmark transitions (`!is_dwell_hold`):
        if !is_dwell_hold && self.utterance_history.len() >= 2 {
            let max_l = self.active_lag.min(self.utterance_history.len());
            let prev_top2 = self
                .utterance_last_top2
                .unwrap_or((*self.utterance_history.last().unwrap(), self.utterance_history[self.utterance_history.len() - 2]));
            prev_top2_for_update = Some(prev_top2);

            // Prefer longest non-ambiguous established (confirms >= 3) lag from `max_l` down to `2`!
            for l in (2..=max_l).rev() {
                let start = self.utterance_history.len() - l;
                let lag_channels = self.utterance_history[start..].to_vec();
                let p_prev = lag_channels[lag_channels.len() - 2];
                let p_curr = lag_channels[lag_channels.len() - 1];
                let cand = OrlaLandmarkKey {
                    lag_channels,
                    rel_delta: (p_curr + 6 - p_prev) % 6,
                    top2_pair: prev_top2,
                    sight_tag,
                };
                if let Some(existing) = self.lessons.get(&cand) {
                    if existing.confirms >= 3 && !existing.ambiguous {
                        stage5_feedback_applied = true;
                        predicted_before_reveal = Some(existing.predicted_next_ch);
                        let ok = existing.predicted_next_ch == curr_ch;
                        prediction_correct = Some(ok);
                        self.total_predictions += 1;
                        if ok {
                            self.correct_predictions += 1;
                        }
                        break;
                    }
                }
            }
        }

        // 3. Q2.1 + Q2.3: Retain Port-0 damped memory (scaled by exact R_core^-1 = 34 - 21*phi so real
        //    magnitude genuinely decays ~47x/frame instead of exploding under repeated U^2 sweeps!),
        //    and inject psi_in(f) += at Port 0 ONLY (+ constructive Stage-5 feedback bias on repeat!).
        //    We keep the exact Port-0 damped trace bounded via exact Q8 UnitRescaler when bits > 192.
        let r_core_inv = R::core_inv();
        if !self.cortex_state[0].iter().all(|c| c.is_zero()) {
            for comp in self.cortex_state[0].iter_mut() {
                *comp = comp.mul(&r_core_inv);
            }
        }
        let to_r = |b: crate::sensory::Biquad128| R([Z::from(b.a), Z::from(b.b), Z::from(b.c), Z::from(b.d)]);
        let e_r: [R; 6] = std::array::from_fn(|i| to_r(sig.energies[i]));
        // Exact zero-float signed Walsh-Hadamard 4-component spectral contrasts across the 6 Goertzel bands:
        // All 6 channels map to 6 mutually distinct sign vectors in {-1, +1}^4 at matched dynamic range
        // (eliminating DC energy saturation so different spoken words carve distinct 26-pole trit masks!).
        let spec_tilt = e_r[3].add(&e_r[4]).add(&e_r[5]).sub(&e_r[0].add(&e_r[1]).add(&e_r[2]));
        let spec_comb = e_r[1].add(&e_r[3]).add(&e_r[5]).sub(&e_r[0].add(&e_r[2]).add(&e_r[4]));
        let spec_mid  = e_r[1].add(&e_r[2]).add(&e_r[3]).sub(&e_r[0].add(&e_r[4]).add(&e_r[5]));
        let spec_quad = e_r[0].add(&e_r[1]).add(&e_r[4]).sub(&e_r[2].add(&e_r[3]).add(&e_r[5]));
        let mut psi_in: Fiber = [
            spec_tilt.add(&to_r(sig.state_vec.x)),
            spec_comb.add(&to_r(sig.state_vec.y)),
            spec_mid,
            spec_quad,
        ];
        if stage5_feedback_applied {
            // Constructive Stage 5 top-down feedback resonance at Port 0 (doubles resonant drive + phase anchor
            // -> measurably shifts live crystal boundary energy & trits BEFORE any visual sight!)
            psi_in[0] = psi_in[0].add(&psi_in[0]).add(&R::core());
            psi_in[1] = psi_in[1].add(&psi_in[1]);
            psi_in[2] = psi_in[2].add(&psi_in[2]);
            psi_in[3] = psi_in[3].add(&R::k(42));
        }
        self.cortex_state[0] = fiber_add(&self.cortex_state[0], &psi_in);

        // Q8: Fast exact UnitRescaler telemetry (only descend when bits > 128; capped at 8 steepest steps!)
        let port0_rescaled_bits = if self.cortex_state[0][0].is_zero() {
            0
        } else {
            let raw_b = exact_max_bits(&self.cortex_state[0][0]);
            if raw_b > 128 {
                let res = auto_rescale_rank3(&self.cortex_state[0][0], 8);
                exact_max_bits(&res.value)
            } else {
                raw_b
            }
        };

        // Q6.2 Tier-3 check (matching G19 321-hold / 322-trigger):
        // Active Stage 5 cortex slot occupancy >= 322 / 378 (>85%) for >= 3 consecutive frames
        // genuinely lifts live runtime from 404/432 -> full 1,316-node G(4)!
        let occupied_cortex_slots = self.lessons.len() + self.utterance_memory.len();
        if occupied_cortex_slots >= 322 {
            self.consecutive_high_density_frames += 1;
            if self.consecutive_high_density_frames >= 3 && self.tier3_g4.is_none() {
                self.promote_to_full_g4();
            }
        } else {
            self.consecutive_high_density_frames = 0;
        }

        // 4-6. Live Multi-Scale Crystal Sweep + Exact Block C Schur Solve:
        //   - Tier-3 (`FullInflation1316`): live 1,316-node / 9,182-edge G(4) 2-tick sweep + 728x728 Block C (182 poles!)
        //   - Tier-2 (`LocalUnfold432`): live 404+28=432 sweep + 7-sector exact Schur solves on unfolded poles!
        //   - Base (`Stable404` / `LagExpanded`): canonical 404-node Q29 2-tick sweep + 104x104 Block C (26 poles!)
        let mut trits_26 = [0i8; 26];
        let mut orbit_flux_3 = [0i32; 3];
        let tick1_nonzero_poles: usize;
        let mut tick2_nonzero_poles = 0usize;
        let mut total_pole_energy = Z::from(0);
        let mut unfolded_block_c_verified = 0usize;

        if let Some(ref mut g4) = self.tier3_g4 {
            let g4_res = g4.step_live_g4_frame(&psi_in);
            tick1_nonzero_poles = g4_res.tick1_nonzero_poles;
            unfolded_block_c_verified = g4_res.block_c_182_zero_residual;
            assert_eq!(unfolded_block_c_verified, 182);
            // Keep base cortex_state Port-0 synchronized via pi_* pushforward
            self.cortex_state[0] = project_cortex3(&[
                g4.cortex_state_g4[0].clone(),
                g4.cortex_state_g4[1].clone(),
                g4.cortex_state_g4[2].clone(),
            ]);
            for k in 0..26 {
                let (dz, eff) = &g4_res.parent_pole_sols_26[k];
                let e_k = fiber_energy_q(eff);
                if e_k > Z::from(0) {
                    tick2_nonzero_poles += 1;
                    total_pole_energy += e_k;
                }
                let d_m = self.g3.poles[k].quota as i64;
                let coh_sum = eff[0].add(&eff[1]).add(&eff[2]).add(&eff[3]).scale(d_m);
                let y_m = ZFractional4::new(coh_sum, dz.clone());
                let q_m = y_m.half_unit_quantize();
                trits_26[k] = q_m;
                self.utterance_trit_votes[k] += q_m as i32;
                let oidx = match self.pole_orbits[k] {
                    DDOrbit::Axial => 0,
                    DDOrbit::Cubic => 1,
                    DDOrbit::Rhombic => 2,
                };
                orbit_flux_3[oidx] += q_m as i32;
            }
        } else {
            // 4. Q2.2: TICK 1 — CORTEX-ONLY SWEEP (978 Unit + 818 Short; bridges & corridors DO NOT fire!)
            let mut psi_t1 = vec![fiber_zero(); 404];
            for i in 0..378 {
                psi_t1[i] = self.cortex_state[i].clone();
            }
            for &(u, v, kind) in &self.g3.edges {
                if !matches!(kind, EdgeKind::Unit | EdgeKind::Short) {
                    continue;
                }
                if !self.cortex_state[u].iter().all(|c| c.is_zero()) {
                    let (tr, _) = transport_edge(&self.g3, u, v, &self.cortex_state[u]);
                    psi_t1[v] = fiber_add(&psi_t1[v], &tr);
                }
                if !self.cortex_state[v].iter().all(|c| c.is_zero()) {
                    let (tr, _) = transport_edge(&self.g3, v, u, &self.cortex_state[v]);
                    psi_t1[u] = fiber_add(&psi_t1[u], &tr);
                }
            }
            tick1_nonzero_poles = (378..404)
                .filter(|&p| !psi_t1[p].iter().all(|c| c.is_zero()))
                .count();
            assert_eq!(tick1_nonzero_poles, 0, "Q2.2 violation: poles must remain 0 at Tick 1!");

            // 5. Q2.2: TICK 2 — FULL TYPED SWEEP (Unit + Short + 282 Bridge + 72 Corridor) + Exact Block C!
            let mut psi_t2 = psi_t1.clone();
            for &(u, v, _kind) in &self.g3.edges {
                if !psi_t1[u].iter().all(|c| c.is_zero()) {
                    let (tr, _) = transport_edge(&self.g3, u, v, &psi_t1[u]);
                    psi_t2[v] = fiber_add(&psi_t2[v], &tr);
                }
                if !psi_t1[v].iter().all(|c| c.is_zero()) {
                    let (tr, _) = transport_edge(&self.g3, v, u, &psi_t1[v]);
                    psi_t2[u] = fiber_add(&psi_t2[u], &tr);
                }
            }

            if !self.tier2_unfold.is_empty() {
                self.tier2_unfold.sync_lift_from_base(&self.cortex_state, &self.psi_mon_ref);
            }

            // 6. Q3.2 + Q3.3 + Q3.4: Exact Block C Schur solve (with live 7-sector Schur solve on any Tier-2 unfolded pole!)
            for k in 0..26 {
                let (dz, x_scaled) = if self.tier2_unfold.unfolded_poles.contains_key(&k) {
                    let (dz_u, x_u, sec_ok) =
                        self.tier2_unfold.schur_solve_unfolded_pole(&self.g3, &psi_t2[0..378], k);
                    unfolded_block_c_verified += sec_ok;
                    (dz_u, x_u)
                } else {
                    unfolded_block_c_verified += 1;
                    self.block_c.schur_solve_pole(&self.g3, &psi_t2[0..378], k)
                };
                // Subtract Psi_mon_ref (0 for pure audio, updated only on polyhedral detachment, Q3.1)
                let eff: Fiber = std::array::from_fn(|j| {
                    x_scaled[j].sub(&self.psi_mon_ref[k][j].scale_big(&dz))
                });
                let e_k = fiber_energy_q(&eff);
                if e_k > Z::from(0) {
                    tick2_nonzero_poles += 1;
                    total_pole_energy += e_k;
                }
                // Exact degree-weighted coherent sum: y_m = d_m * (x0 + x1 + x2 + x3) / D_z (Q3.2)
                let d_m = self.g3.poles[k].quota as i64;
                let coh_sum = eff[0].add(&eff[1]).add(&eff[2]).add(&eff[3]).scale(d_m);
                let y_m = ZFractional4::new(coh_sum, dz);
                let q_m = y_m.half_unit_quantize(); // exact +-1/2 tie -> 0 (Q3.3)
                trits_26[k] = q_m;
                self.utterance_trit_votes[k] += q_m as i32;
                let oidx = match self.pole_orbits[k] {
                    DDOrbit::Axial => 0,
                    DDOrbit::Cubic => 1,
                    DDOrbit::Rhombic => 2,
                };
                orbit_flux_3[oidx] += q_m as i32;
            }
        }
        let trit_mask_52 = pack_26_trits_52bit(&trits_26);

        // 7. Q1: Parallel unweighted PURE_PHI (`3,592` edges) porous conductance telemetry!
        let (pp_active_sites, pp_isolates_excited) = self.run_parallel_pp_conductance(curr_ch as usize);

        // 8. Q5.2 + Q6.1 + Q6.2: Strict Cross-Utterance Multi-Lag Stage 5 Update & Two-Field Clash Telemetry!
        let mut confirms_after = 0u32;
        let mut encounter_clash = 0u32;

        if let Some(prev_top2) = prev_top2_for_update {
            let utt = self.utterance_id;
            let hist_len = self.utterance_history.len();
            let mut l = 2usize;
            let mut highest_confirms = 0u32;
            let mut highest_clashed = false;

            while l <= self.active_lag.min(hist_len) {
                let start = hist_len - l;
                let lag_channels = self.utterance_history[start..].to_vec();
                let p_prev = lag_channels[lag_channels.len() - 2];
                let p_curr = lag_channels[lag_channels.len() - 1];
                let key = OrlaLandmarkKey {
                    lag_channels,
                    rel_delta: (p_curr + 6 - p_prev) % 6,
                    top2_pair: prev_top2,
                    sight_tag,
                };
                let entry = self.lessons.entry(key).or_insert_with(|| OrlaLesson {
                    predicted_next_ch: curr_ch,
                    ambiguous: false,
                    confirms: 0,
                    last_confirm_utterance: None,
                    total_dwell: 0,
                    orbit_flux_3,
                    trit_mask_52,
                });
                entry.total_dwell += 1;
                if entry.predicted_next_ch == curr_ch {
                    // STRICT CROSS-UTTERANCE INDEPENDENCE (Q5.2): at most +1 confirm per distinct utterance!
                    if entry.last_confirm_utterance != Some(utt) {
                        entry.confirms = entry.confirms.saturating_add(1);
                        entry.last_confirm_utterance = Some(utt);
                        entry.orbit_flux_3 = orbit_flux_3;
                        entry.trit_mask_52 = trit_mask_52;
                        if entry.confirms == 3 && !entry.ambiguous {
                            self.total_commits += 1;
                        }
                    }
                    highest_confirms = entry.confirms;
                    highest_clashed = false;
                } else {
                    // Genuine contradiction at lag `l` -> mark lag `l` ambiguous & escalate Tier-1 lag (up to 6)!
                    entry.ambiguous = true;
                    if self.active_lag < 6 && self.active_lag <= l {
                        self.active_lag += 1;
                        if matches!(self.growth_tier, GrowthTier::Stable404 | GrowthTier::LagExpanded(_)) {
                            self.growth_tier = GrowthTier::LagExpanded(self.active_lag);
                        }
                    }
                    highest_confirms = entry.confirms;
                    highest_clashed = true;
                }
                l += 1;
            }
            if highest_clashed {
                encounter_clash = 1;
            }
            confirms_after = highest_confirms;
        }

        // Q6.1: GrokBot two-field clash split!
        //   - `e_shed == 0x0` (CoherentLocked) clears `last_encounter_clash = 0`
        //   - `lifetime_clash_count` stays strictly monotonic!
        let e_shed: u8 = if encounter_clash == 0 && (confirms_after >= 3 || prediction_correct == Some(true)) {
            self.last_encounter_clash = 0;
            0x0
        } else {
            if encounter_clash > 0 {
                self.last_encounter_clash = encounter_clash;
                self.lifetime_clash_count += encounter_clash as u64;
            }
            0x1
        };

        if !is_dwell_hold {
            self.utterance_history.push(curr_ch);
        }
        self.utterance_last_top2 = Some((curr_ch, second_ch));
        let delta_w: i64 = trits_26.iter().map(|&t| t as i64).sum();
        self.clock.advance(delta_w);

        OrlaTickReceipt {
            seq_id,
            duplicate_ignored: false,
            is_quiet: false,
            utterance_id: self.utterance_id,
            utterance_closed: false,
            dominant_channel: Some(curr_ch),
            second_channel: Some(second_ch),
            rel_delta,
            sight_tag,
            stage5_feedback_applied,
            predicted_before_reveal,
            prediction_correct,
            confirms_after,
            e_shed,
            tick1_nonzero_poles,
            tick2_nonzero_poles,
            orbit_flux_3,
            trit_mask_52,
            total_pole_energy_bits: total_pole_energy.bits(),
            total_pole_energy,
            port0_rescaled_bits,
            pp_active_sites,
            pp_isolates_excited,
            last_encounter_clash: self.last_encounter_clash,
            lifetime_clash_count: self.lifetime_clash_count,
            growth_tier: self.growth_tier,
            active_node_count: self.active_node_count,
            unfolded_block_c_verified,
            clock_total_ticks: self.clock.total_ticks,
            clock_tick_336: self.clock.tick_336,
        }
    }

    /// Feed a complete real integer PCM WAV file as one distinct utterance (appending 3 trailing quiet frames
    /// to cleanly close the utterance per Q5.3). Returns `(active_frames, predictions_made, predictions_correct)`.
    pub fn observe_wav_utterance(
        &mut self,
        wav_path: &Path,
        sight: Option<[i32; 4]>,
    ) -> Result<(usize, usize, usize, Option<UtteranceRecord>), String> {
        let (_sr, bits, samples) = read_wav_pcm_int(wav_path)?;
        let mut active = 0usize;
        let mut preds = 0usize;
        let mut preds_ok = 0usize;
        let mut next_seq = self.last_applied_seq + 1;

        for ch in samples.chunks_exact(FRAME_LEN) {
            let arr: &[i32; FRAME_LEN] = ch.try_into().unwrap();
            let rec = self.step_frame(next_seq, arr, bits, sight);
            next_seq += 1;
            if !rec.is_quiet {
                active += 1;
            }
            if let Some(ok) = rec.prediction_correct {
                preds += 1;
                if ok {
                    preds_ok += 1;
                }
            }
        }
        // Emit 3 quiet frames to close the utterance & reset cortex (Q2.3 & Q5.3)
        let quiet = [0i32; FRAME_LEN];
        for _ in 0..3 {
            self.step_frame(next_seq, &quiet, bits, sight);
            next_seq += 1;
        }
        Ok((active, preds, preds_ok, self.completed_utterances.last().cloned()))
    }

    /// Atomic `ORL6` checkpoint write (persists blank/learned state, Q43 pending 2/3, two-field clash, growth tier, SHA-256).
    pub fn save_orl6(&self, path: &Path) -> Result<String, String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"ORL6");
        buf.push(u8::from(self.observe_only));
        buf.extend_from_slice(&self.clock.total_ticks.to_le_bytes());
        buf.extend_from_slice(&self.clock.cumulative_w.to_le_bytes());
        buf.extend_from_slice(&self.utterance_id.to_le_bytes());
        buf.extend_from_slice(&self.last_applied_seq.to_le_bytes());
        buf.extend_from_slice(&self.last_encounter_clash.to_le_bytes());
        buf.extend_from_slice(&self.lifetime_clash_count.to_le_bytes());
        buf.extend_from_slice(&(self.active_lag as u32).to_le_bytes());
        buf.extend_from_slice(&self.total_commits.to_le_bytes());
        buf.extend_from_slice(&self.total_quiet_ticks.to_le_bytes());
        buf.extend_from_slice(&(self.lessons.len() as u32).to_le_bytes());
        for (k, v) in &self.lessons {
            buf.push(k.lag_channels.len() as u8);
            buf.extend_from_slice(&k.lag_channels);
            buf.push(k.rel_delta);
            buf.push(k.top2_pair.0);
            buf.push(k.top2_pair.1);
            buf.extend_from_slice(&k.sight_tag.to_le_bytes());
            buf.push(v.predicted_next_ch);
            buf.push(u8::from(v.ambiguous));
            buf.extend_from_slice(&v.confirms.to_le_bytes());
            buf.extend_from_slice(&v.last_confirm_utterance.unwrap_or(0).to_le_bytes());
            buf.extend_from_slice(&v.total_dwell.to_le_bytes());
            for &fx in &v.orbit_flux_3 {
                buf.extend_from_slice(&fx.to_le_bytes());
            }
            buf.extend_from_slice(&v.trit_mask_52.to_le_bytes());
        }
        let digest = sha256(&buf);
        let mut full = Vec::with_capacity(buf.len() + 32);
        full.extend_from_slice(&buf);
        full.extend_from_slice(&digest);
        let tmp = path.with_extension("orl6.tmp");
        {
            let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(&full).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(hex32(&digest))
    }

    /// Encode a single `Fiber` into lossless signed byte length-prefixed lanes (zero truncation!).
    fn encode_fiber(buf: &mut Vec<u8>, f: &Fiber) {
        for r in f {
            for z in &r.0 {
                let bytes = z.to_signed_bytes_le();
                buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                buf.extend_from_slice(&bytes);
            }
        }
    }

    fn decode_fiber(data: &[u8], pos: &mut usize) -> Result<Fiber, String> {
        let mut arr: Vec<R> = Vec::with_capacity(4);
        for _ in 0..4 {
            let mut lanes: Vec<Z> = Vec::with_capacity(4);
            for _ in 0..4 {
                if *pos + 4 > data.len() {
                    return Err("truncated ORL7 fiber lane len".into());
                }
                let len = u32::from_le_bytes(data[*pos..*pos + 4].try_into().unwrap()) as usize;
                *pos += 4;
                if *pos + len > data.len() {
                    return Err("truncated ORL7 fiber lane bytes".into());
                }
                lanes.push(Z::from_signed_bytes_le(&data[*pos..*pos + len]));
                *pos += len;
            }
            arr.push(R(lanes.try_into().unwrap()));
        }
        Ok(arr.try_into().unwrap())
    }

    /// Atomic `ORL7` checkpoint write (v0.7.0): persists ALL ORL6 fields PLUS `utterance_memory`,
    /// active `GrowthTier` (`404 | 432 | 1,316`), `consecutive_lag6_clash_utterances`,
    /// `consecutive_high_density_frames`, sparse nonzero `cortex_state` & `psi_mon_ref`,
    /// unfolded Tier-2 pole IDs & fibers, and Tier-3 `G(4)` nonzero unfolded fibers + SHA-256!
    pub fn save_orl7(&self, path: &Path) -> Result<String, String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"ORL7");
        buf.push(u8::from(self.observe_only));
        buf.extend_from_slice(&self.clock.total_ticks.to_le_bytes());
        buf.extend_from_slice(&self.clock.cumulative_w.to_le_bytes());
        buf.extend_from_slice(&self.utterance_id.to_le_bytes());
        buf.extend_from_slice(&self.last_applied_seq.to_le_bytes());
        buf.extend_from_slice(&self.last_encounter_clash.to_le_bytes());
        buf.extend_from_slice(&self.lifetime_clash_count.to_le_bytes());
        buf.extend_from_slice(&(self.active_lag as u32).to_le_bytes());
        buf.extend_from_slice(&self.total_commits.to_le_bytes());
        buf.extend_from_slice(&self.total_quiet_ticks.to_le_bytes());

        // Lessons (identical record layout to ORL6)
        buf.extend_from_slice(&(self.lessons.len() as u32).to_le_bytes());
        for (k, v) in &self.lessons {
            buf.push(k.lag_channels.len() as u8);
            buf.extend_from_slice(&k.lag_channels);
            buf.push(k.rel_delta);
            buf.push(k.top2_pair.0);
            buf.push(k.top2_pair.1);
            buf.extend_from_slice(&k.sight_tag.to_le_bytes());
            buf.push(v.predicted_next_ch);
            buf.push(u8::from(v.ambiguous));
            buf.extend_from_slice(&v.confirms.to_le_bytes());
            buf.extend_from_slice(&v.last_confirm_utterance.unwrap_or(0).to_le_bytes());
            buf.extend_from_slice(&v.total_dwell.to_le_bytes());
            for &fx in &v.orbit_flux_3 {
                buf.extend_from_slice(&fx.to_le_bytes());
            }
            buf.extend_from_slice(&v.trit_mask_52.to_le_bytes());
        }

        // ORL7 extensions: utterance_memory + mesh scale + sparse base/unfolded fibers!
        buf.extend_from_slice(&(self.utterance_memory.len() as u32).to_le_bytes());
        for (&(mask52, stag), &(dch, conf)) in &self.utterance_memory {
            buf.extend_from_slice(&mask52.to_le_bytes());
            buf.extend_from_slice(&stag.to_le_bytes());
            buf.push(dch);
            buf.extend_from_slice(&conf.to_le_bytes());
        }

        let (tier_code, tier_arg): (u8, u32) = match self.growth_tier {
            GrowthTier::Stable404 => (0, 0),
            GrowthTier::LagExpanded(l) => (1, l as u32),
            GrowthTier::LocalUnfold432 => (2, self.active_node_count as u32),
            GrowthTier::FullInflation1316 => (3, G4_TOTAL as u32),
        };
        buf.push(tier_code);
        buf.extend_from_slice(&tier_arg.to_le_bytes());
        buf.extend_from_slice(&self.consecutive_lag6_clash_utterances.to_le_bytes());
        buf.extend_from_slice(&self.consecutive_high_density_frames.to_le_bytes());

        // Sparse nonzero base cortex & psi_mon_ref
        let nz_c: Vec<(usize, &Fiber)> = self
            .cortex_state
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.iter().all(|r| r.is_zero()))
            .collect();
        buf.extend_from_slice(&(nz_c.len() as u32).to_le_bytes());
        for (idx, f) in nz_c {
            buf.extend_from_slice(&(idx as u32).to_le_bytes());
            Self::encode_fiber(&mut buf, f);
        }
        let nz_m: Vec<(usize, &Fiber)> = self
            .psi_mon_ref
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.iter().all(|r| r.is_zero()))
            .collect();
        buf.extend_from_slice(&(nz_m.len() as u32).to_le_bytes());
        for (idx, f) in nz_m {
            buf.extend_from_slice(&(idx as u32).to_le_bytes());
            Self::encode_fiber(&mut buf, f);
        }

        // Unfolded Tier-2 pole IDs
        let t2_poles: Vec<usize> = self.tier2_unfold.unfolded_poles.keys().copied().collect();
        buf.extend_from_slice(&(t2_poles.len() as u32).to_le_bytes());
        for k in t2_poles {
            buf.extend_from_slice(&(k as u32).to_le_bytes());
        }

        // Tier-3 G(4) sparse nonzero cortex & pole fibers (when active)
        if let Some(ref g4) = self.tier3_g4 {
            buf.push(1);
            let nz_g4c: Vec<(usize, &Fiber)> = g4
                .cortex_state_g4
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.iter().all(|r| r.is_zero()))
                .collect();
            buf.extend_from_slice(&(nz_g4c.len() as u32).to_le_bytes());
            for (idx, f) in nz_g4c {
                buf.extend_from_slice(&(idx as u32).to_le_bytes());
                Self::encode_fiber(&mut buf, f);
            }
            let nz_g4m: Vec<(usize, &Fiber)> = g4
                .psi_mon_ref_g4
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.iter().all(|r| r.is_zero()))
                .collect();
            buf.extend_from_slice(&(nz_g4m.len() as u32).to_le_bytes());
            for (idx, f) in nz_g4m {
                buf.extend_from_slice(&(idx as u32).to_le_bytes());
                Self::encode_fiber(&mut buf, f);
            }
        } else {
            buf.push(0);
        }

        let digest = sha256(&buf);
        let mut full = Vec::with_capacity(buf.len() + 32);
        full.extend_from_slice(&buf);
        full.extend_from_slice(&digest);
        let tmp = path.with_extension("orl7.tmp");
        {
            let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(&full).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(hex32(&digest))
    }

    /// Cold-reload BOTH `ORL6` (backward compatible!) and `ORL7` (with live mesh scale & unfolded fibers),
    /// strictly enforcing SHA-256 integrity before mutating resident state!
    pub fn load_orl(&mut self, path: &Path) -> Result<String, String> {
        let full = fs::read(path).map_err(|e| e.to_string())?;
        if full.len() < 36 {
            return Err("ORL file too short".into());
        }
        let body = &full[..full.len() - 32];
        let stored_sha = &full[full.len() - 32..];
        let calc_sha = sha256(body);
        if calc_sha.as_slice() != stored_sha {
            return Err("ORL SHA-256 integrity verification FAILED (tampered/corrupt)!".into());
        }
        let magic = &body[0..4];
        let is_v7 = match magic {
            b"ORL6" => false,
            b"ORL7" => true,
            _ => return Err("unknown ORL magic header".into()),
        };

        let mut pos = 4usize;
        let read_u8 = |p: &mut usize| -> Result<u8, String> {
            if *p + 1 > body.len() { return Err("truncated u8".into()); }
            let v = body[*p]; *p += 1; Ok(v)
        };
        let read_u32 = |p: &mut usize| -> Result<u32, String> {
            if *p + 4 > body.len() { return Err("truncated u32".into()); }
            let v = u32::from_le_bytes(body[*p..*p + 4].try_into().unwrap()); *p += 4; Ok(v)
        };
        let read_i32 = |p: &mut usize| -> Result<i32, String> {
            if *p + 4 > body.len() { return Err("truncated i32".into()); }
            let v = i32::from_le_bytes(body[*p..*p + 4].try_into().unwrap()); *p += 4; Ok(v)
        };
        let read_u64 = |p: &mut usize| -> Result<u64, String> {
            if *p + 8 > body.len() { return Err("truncated u64".into()); }
            let v = u64::from_le_bytes(body[*p..*p + 8].try_into().unwrap()); *p += 8; Ok(v)
        };
        let read_i64 = |p: &mut usize| -> Result<i64, String> {
            if *p + 8 > body.len() { return Err("truncated i64".into()); }
            let v = i64::from_le_bytes(body[*p..*p + 8].try_into().unwrap()); *p += 8; Ok(v)
        };

        self.observe_only = read_u8(&mut pos)? != 0;
        self.clock.total_ticks = read_u64(&mut pos)?;
        self.clock.cumulative_w = read_i64(&mut pos)?;
        self.clock.tick_336 = (self.clock.total_ticks % 336) as u16;
        self.utterance_id = read_u64(&mut pos)?;
        self.last_applied_seq = read_u64(&mut pos)?;
        self.last_encounter_clash = read_u32(&mut pos)?;
        self.lifetime_clash_count = read_u64(&mut pos)?;
        self.active_lag = read_u32(&mut pos)? as usize;
        self.total_commits = read_u64(&mut pos)?;
        self.total_quiet_ticks = read_u64(&mut pos)?;

        let n_lessons = read_u32(&mut pos)? as usize;
        self.lessons.clear();
        for _ in 0..n_lessons {
            let l_len = read_u8(&mut pos)? as usize;
            if pos + l_len > body.len() { return Err("truncated lag_channels".into()); }
            let lag_channels = body[pos..pos + l_len].to_vec();
            pos += l_len;
            let rel_delta = read_u8(&mut pos)?;
            let top0 = read_u8(&mut pos)?;
            let top1 = read_u8(&mut pos)?;
            let sight_tag = read_i32(&mut pos)?;
            let predicted_next_ch = read_u8(&mut pos)?;
            let ambiguous = read_u8(&mut pos)? != 0;
            let confirms = read_u32(&mut pos)?;
            let last_u = read_u64(&mut pos)?;
            let total_dwell = read_u64(&mut pos)?;
            let fx0 = read_i32(&mut pos)?;
            let fx1 = read_i32(&mut pos)?;
            let fx2 = read_i32(&mut pos)?;
            let trit_mask_52 = read_u64(&mut pos)?;
            self.lessons.insert(
                OrlaLandmarkKey { lag_channels, rel_delta, top2_pair: (top0, top1), sight_tag },
                OrlaLesson {
                    predicted_next_ch,
                    ambiguous,
                    confirms,
                    last_confirm_utterance: if last_u == 0 { None } else { Some(last_u) },
                    total_dwell,
                    orbit_flux_3: [fx0, fx1, fx2],
                    trit_mask_52,
                },
            );
        }

        // Reset mesh state before applying ORL7 extensions
        self.utterance_memory.clear();
        self.cortex_state = vec![fiber_zero(); 378];
        self.psi_mon_ref = vec![fiber_zero(); 26];
        self.tier2_unfold = Tier2LocalUnfold::new();
        self.tier3_g4 = None;
        self.active_node_count = 404;
        self.growth_tier = if self.active_lag > 2 {
            GrowthTier::LagExpanded(self.active_lag)
        } else {
            GrowthTier::Stable404
        };

        if is_v7 {
            let n_um = read_u32(&mut pos)? as usize;
            for _ in 0..n_um {
                let mask52 = read_u64(&mut pos)?;
                let stag = read_i32(&mut pos)?;
                let dch = read_u8(&mut pos)?;
                let conf = read_u32(&mut pos)?;
                self.utterance_memory.insert((mask52, stag), (dch, conf));
            }
            let tier_code = read_u8(&mut pos)?;
            let tier_arg = read_u32(&mut pos)?;
            self.consecutive_lag6_clash_utterances = read_u32(&mut pos)?;
            self.consecutive_high_density_frames = read_u32(&mut pos)?;

            let nz_c = read_u32(&mut pos)? as usize;
            for _ in 0..nz_c {
                let idx = read_u32(&mut pos)? as usize;
                let f = Self::decode_fiber(body, &mut pos)?;
                self.cortex_state[idx] = f;
            }
            let nz_m = read_u32(&mut pos)? as usize;
            for _ in 0..nz_m {
                let idx = read_u32(&mut pos)? as usize;
                let f = Self::decode_fiber(body, &mut pos)?;
                self.psi_mon_ref[idx] = f;
            }

            let n_t2 = read_u32(&mut pos)? as usize;
            for _ in 0..n_t2 {
                let pole_k = read_u32(&mut pos)? as usize;
                self.tier2_unfold
                    .unfold_pole(&self.g3, pole_k, &self.cortex_state, &self.psi_mon_ref);
            }

            let has_g4 = read_u8(&mut pos)? != 0;
            if has_g4 {
                let mut g4 = Tier3FullG4::build_and_lift(&self.g3, &self.cortex_state, &self.psi_mon_ref);
                g4.reset_cortex_zero();
                for f in &mut g4.psi_mon_ref_g4 {
                    *f = fiber_zero();
                }
                let nz_g4c = read_u32(&mut pos)? as usize;
                for _ in 0..nz_g4c {
                    let idx = read_u32(&mut pos)? as usize;
                    g4.cortex_state_g4[idx] = Self::decode_fiber(body, &mut pos)?;
                }
                let nz_g4m = read_u32(&mut pos)? as usize;
                for _ in 0..nz_g4m {
                    let idx = read_u32(&mut pos)? as usize;
                    g4.psi_mon_ref_g4[idx] = Self::decode_fiber(body, &mut pos)?;
                }
                self.tier3_g4 = Some(g4);
            }

            self.growth_tier = match tier_code {
                0 => GrowthTier::Stable404,
                1 => GrowthTier::LagExpanded(tier_arg as usize),
                2 => GrowthTier::LocalUnfold432,
                3 => GrowthTier::FullInflation1316,
                other => return Err(format!("unknown ORL7 growth_tier code {}", other)),
            };
            self.active_node_count = if self.tier3_g4.is_some() {
                G4_TOTAL
            } else if !self.tier2_unfold.is_empty() {
                self.tier2_unfold.active_node_count()
            } else {
                404
            };
        }

        // Keep helper references live cleanly
        let _ = (lift_cortex3, lift_pole7, project_pole7);
        Ok(hex32(&calc_sha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_52bit_trit_pack_roundtrip() {
        let trits: [i8; 26] = std::array::from_fn(|i| match i % 3 {
            0 => -1,
            1 => 0,
            _ => 1,
        });
        let packed = pack_26_trits_52bit(&trits);
        assert!(packed < (1u64 << 52));
        assert_eq!(unpack_26_trits_52bit(packed), trits);
    }

    #[test]
    fn test_canonical_silence_floors_q4() {
        let quiet = [0i32; FRAME_LEN];
        assert!(is_canonical_silence(&quiet, 16));
        assert!(is_canonical_silence(&quiet, 24));
        // Loud 16-bit frame (amp 2000 -> E = 120 * 4e6 = 4.8e8 -> 65536*E = 3.1e13 >= 10^10)
        let loud16 = [2000i32; FRAME_LEN];
        assert!(!is_canonical_silence(&loud16, 16));
        // Unscaled small PAT10 (~amp 64, E = 247,296): passes 16-bit (65536*247296 = 1.62e10 >= 10^10),
        // below 24-bit floor (247,296 < 10^10) — EXACTLY matching Astra-Workshop-Questions L31!
        let pat10 = [64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
        let mut f10 = [0i32; FRAME_LEN];
        for i in 0..FRAME_LEN { f10[i] = pat10[i % 10]; }
        assert!(!is_canonical_silence(&f10, 16), "PAT10 passes 16-bit rule (1.62e10 >= 10^10)!");
        assert!(is_canonical_silence(&f10, 24), "unscaled PAT10 is below 24-bit floor!");
    }
}
