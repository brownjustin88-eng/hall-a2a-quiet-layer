#![forbid(unsafe_code)]
//! G36 & Live `listen` Three-Band 404-Node G(3) Crystal Response Observer (`crystal_bands.rs`)
//!
//! Directly realizes Justin's 2303 L463-466 + Spec(Z) 1440 L2099-2102 + Return-to-Logos L1903
//! and Astra's live observation request (5bb498a3ad8d39e11249):
//!   During unlabeled sound repeats (BEFORE any visual sight or label is ever shown!), inject
//!   exact causal acoustic frame ranks into the 26 monopole boundary ports of the canonical
//!   404-node G(3) crystal (378 cortex + 26 monopoles, 2,150 semilinear edges), propagate
//!   exactly in R = Z[phi, sqrt(2)], and measure the THREE distinct crystal bands separately:
//!     1. Acoustic Band  (`band_acoustic`): exact Galois trace energy across the 978 unit (`u`) cortex edges
//!     2. Torsion Band   (`band_torsion`):  exact Galois trace energy across the 818 Galois-twisted (`s`) edges
//!     3. Monopole Band  (`band_monopole`): exact Galois trace energy across the 26 monopole boundary nodes
//!                                          (282 bridges `b` + 72 Disdyakis Dodecahedron pole edges `c`)
//!
//! Zero floats, zero unsafe, 100% exact R = Z[phi, sqrt(2)] arithmetic!

use crate::graph::{transport_edge, EdgeKind, GraphG3};
use crate::hear_cues::{causal_frame_energy_above_scaled_floor, frame_exact_ranks};
use crate::ring::{fiber_add, fiber_energy_q, fiber_zero, Fiber, R};
use crate::sensory::ResonatorSignature;
use num_bigint::BigInt;
use num_bigint::BigInt as Z;

#[derive(Debug, Clone)]
pub struct CrystalThreeBandResponse {
    pub band_acoustic: Z,
    pub band_torsion: Z,
    pub band_monopole: Z,
    /// Exact integer basis-point shares (0..=10000) of total 3-band energy (zero floats!)
    pub acoustic_bp: u32,
    pub torsion_bp: u32,
    pub monopole_bp: u32,
    pub active_cortex_sites: usize,
    pub active_monopole_sites: usize,
    /// Preserves all 26 individual Q29 monopole node IDs (`378..=403`) without orbit collapsing!
    pub pole_ids: Vec<usize>,
    /// Exact per-pole BigInt energies aligned 1-to-1 with `pole_ids` (zero floats!).
    pub pole_energies: Vec<Z>,
    /// Dominant crystal band label ("quiet" | "acoustic" | "torsion" | "monopole")
    pub dominant_band: &'static str,
}

/// Drive the canonical 404-node G(3) crystal (378 cortex + 26 monopoles, 2,150 edges) from an
/// exact acoustic frame sequence using ONLY exact R = Z[phi, sqrt(2)] arithmetic!
///
/// Injection map (deterministic, zero floats, no labels/filenames):
///   - Aggregate exact 6-channel energy ranks over all causal active frames (skipping raw silence
///     and below-floor room frames). If 0 active frames, returns exact zero across all 3 bands!
///   - Map the 6 exact cumulative channel-rank sums onto the 26 monopole boundary input ports
///     (`pole_idx = 0..26`, `ch = pole_idx % 6`) as exact R fibers anchored by each pole's winding.
///   - Propagate TWO exact semilinear sweeps over all 2,150 canonical G(3) edges:
///       Sweep 1: 26 monopole ports -> cortex bridges (`b`) + pole-to-pole DD ring (`c`)
///       Sweep 2: excited cortex & poles -> unit acoustic (`u`), Galois-twisted torsion (`s`),
///                and monopole feedback (`b`, `c`) — accumulating exact `fiber_energy_q` separately
///                for each of the 3 spectral bands!
pub fn measure_crystal_three_bands(
    g: &GraphG3,
    frames: &[(ResonatorSignature, bool)],
    scale_sq: u64,
    floor_a: i128,
) -> CrystalThreeBandResponse {
    let mut rank_sum = [0i64; 6];
    let mut early_sum = [0i64; 6];
    let mut active_cnt = 0usize;
    for (sig, raw_sil) in frames {
        if *raw_sil {
            continue;
        }
        if causal_frame_energy_above_scaled_floor(sig, scale_sq, floor_a) {
            let r = frame_exact_ranks(sig);
            for c in 0..6 {
                rank_sum[c] += r[c];
                if active_cnt < 8 {
                    early_sum[c] += r[c];
                }
            }
            active_cnt += 1;
        }
    }
    if active_cnt == 0 {
        let pole_ids: Vec<usize> = (0..g.n_poles).map(|p| g.n_cortex + p).collect();
        let pole_energies: Vec<Z> = vec![BigInt::from(0u8); g.n_poles];
        return CrystalThreeBandResponse {
            band_acoustic: BigInt::from(0u8),
            band_torsion: BigInt::from(0u8),
            band_monopole: BigInt::from(0u8),
            acoustic_bp: 0,
            torsion_bp: 0,
            monopole_bp: 0,
            active_cortex_sites: 0,
            active_monopole_sites: 0,
            pole_ids,
            pole_energies,
            dominant_band: "quiet",
        };
    }

    let n = g.n_cortex + g.n_poles; // 404
    let mut state: Vec<Fiber> = vec![fiber_zero(); n];

    // Step 1: Inject exact acoustic excitation ONLY at the 26 monopole boundary ports (378..404)!
    for p_idx in 0..g.n_poles {
        let node = g.n_cortex + p_idx;
        let c0 = p_idx % 6;
        let c1 = (p_idx + 1) % 6;
        let w = g.poles[p_idx].winding;
        state[node] = [
            R::new(rank_sum[c0], early_sum[c0], 0, 0),
            R::new(early_sum[c1], rank_sum[c1], 0, 0),
            R::new(w[0] * early_sum[c0], 0, w[2], 0),
            R::new(0, w[1], 0, w[3] * (active_cnt as i64)),
        ];
    }

    // Step 2: Sweep 1 — boundary injection crosses bridges (`b`) into the 378-node cortex + DD ring (`c`)
    let mut after_s1: Vec<Fiber> = vec![fiber_zero(); n];
    for &(u, v, kind) in &g.edges {
        if matches!(kind, EdgeKind::Bridge | EdgeKind::Corridor) {
            if !state[u].iter().all(|r| r.is_zero()) {
                let (tf, _) = transport_edge(g, u, v, &state[u]);
                after_s1[v] = fiber_add(&after_s1[v], &tf);
            }
            if !state[v].iter().all(|r| r.is_zero()) {
                let (tf, _) = transport_edge(g, v, u, &state[v]);
                after_s1[u] = fiber_add(&after_s1[u], &tf);
            }
        }
    }

    // Step 3: Sweep 2 — measure the THREE DISTINCT CRYSTAL BANDS across all 2,150 canonical edges!
    let mut band_acoustic = BigInt::from(0u8);
    let mut band_torsion = BigInt::from(0u8);
    let mut band_monopole = BigInt::from(0u8);
    let mut next_state: Vec<Fiber> = vec![fiber_zero(); n];

    for &(u, v, kind) in &g.edges {
        let mut edge_e = BigInt::from(0u8);
        if !after_s1[u].iter().all(|r| r.is_zero()) {
            let (tf, _) = transport_edge(g, u, v, &after_s1[u]);
            edge_e += fiber_energy_q(&tf);
            next_state[v] = fiber_add(&next_state[v], &tf);
        }
        if !after_s1[v].iter().all(|r| r.is_zero()) {
            let (tf, _) = transport_edge(g, v, u, &after_s1[v]);
            edge_e += fiber_energy_q(&tf);
            next_state[u] = fiber_add(&next_state[u], &tf);
        }
        match kind {
            EdgeKind::Unit => band_acoustic += edge_e,
            EdgeKind::Short => band_torsion += edge_e,
            EdgeKind::Bridge | EdgeKind::Corridor => band_monopole += edge_e,
        }
    }

    let active_cortex_sites = (0..g.n_cortex).filter(|&i| !next_state[i].iter().all(|r| r.is_zero())).count();
    let active_monopole_sites = (g.n_cortex..n).filter(|&i| !next_state[i].iter().all(|r| r.is_zero())).count();
    let pole_ids: Vec<usize> = (0..g.n_poles).map(|p| g.n_cortex + p).collect();
    let pole_energies: Vec<Z> = (0..g.n_poles).map(|p| fiber_energy_q(&next_state[g.n_cortex + p])).collect();

    let tot = &band_acoustic + &band_torsion + &band_monopole;
    let to_bp = |v: &Z| -> u32 {
        if tot == BigInt::from(0u8) {
            0
        } else {
            let q = (v * BigInt::from(10_000u32)) / &tot;
            let (_, digits) = q.to_u32_digits();
            digits.first().copied().unwrap_or(0)
        }
    };
    let acoustic_bp = to_bp(&band_acoustic);
    let torsion_bp = to_bp(&band_torsion);
    let monopole_bp = to_bp(&band_monopole);
    let dominant_band = if band_acoustic >= band_torsion && band_acoustic >= band_monopole {
        "acoustic"
    } else if band_torsion >= band_monopole {
        "torsion"
    } else {
        "monopole"
    };

    CrystalThreeBandResponse {
        band_acoustic,
        band_torsion,
        band_monopole,
        acoustic_bp,
        torsion_bp,
        monopole_bp,
        active_cortex_sites,
        active_monopole_sites,
        pole_ids,
        pole_energies,
        dominant_band,
    }
}

pub fn run_gate_g36(g: &GraphG3) {
    use crate::hear_cues::{CAUSAL_FLOOR_24BIT, SCALE_SQ_24BIT};
    use crate::sensory::{analyze_integer_stream, make_period10_pcm, FRAME_LEN};

    // 1. Raw silence must produce exact 0 across all 3 crystal bands!
    let sil_frames = vec![(analyze_integer_stream(&[0i32; FRAME_LEN]), true); 4];
    let r_sil = measure_crystal_three_bands(g, &sil_frames, SCALE_SQ_24BIT, CAUSAL_FLOOR_24BIT);
    assert_eq!(r_sil.dominant_band, "quiet");
    assert_eq!(r_sil.active_cortex_sites, 0);
    assert_eq!(r_sil.active_monopole_sites, 0);

    // 2. Non-silent exact integer PCM scaled to 24-bit amplitude must excite all 3 crystal bands distinctly!
    let mut pcm_hi = make_period10_pcm();
    for x in &mut pcm_hi {
        *x = x.saturating_mul(256);
    }
    let sig_hi = analyze_integer_stream(&pcm_hi);
    let active_frames = vec![(sig_hi, false); 6];
    let r_act = measure_crystal_three_bands(g, &active_frames, SCALE_SQ_24BIT, CAUSAL_FLOOR_24BIT);
    assert!(r_act.band_acoustic > BigInt::from(0u8), "G36: acoustic cortex band must excite");
    assert!(r_act.band_torsion > BigInt::from(0u8), "G36: Galois torsion band must excite");
    assert!(r_act.band_monopole > BigInt::from(0u8), "G36: monopole boundary band must excite");
    assert!(r_act.active_cortex_sites > 100 && r_act.active_monopole_sites == 26);
    println!(
        "[PASS] G36 (404-Node Three-Band Crystal Observer): silence=quiet(0/378 cortex, 0/26 poles) | active={}/378 cortex, {}/26 poles | band_bp(ac={}, tor={}, mon={}, dom={})",
        r_act.active_cortex_sites, r_act.active_monopole_sites,
        r_act.acoustic_bp, r_act.torsion_bp, r_act.monopole_bp, r_act.dominant_band
    );
}
