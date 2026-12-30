//! D07a: Constructive Dynamic Crystal Inflation G(3) -> G(4) directly on REAL Q29/Q37
//! (g3_control_2150.json + Q37_poles.json), plus exact zero-division alternating projection
//! pi_* o pi^* = id, on-demand selective subtree unfolding, saturation trigger (>85%), and
//! lossless Stage 5 memory + cumulative winding inheritance!

use crate::graph::{EdgeKind, GraphG3};
use crate::ring::{fiber_add, fiber_sub, Fiber};
use crate::stage5::{Stage5Key, Stage5Memory, Stage5Record};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct InflatedG4 {
    pub n_cortex: usize,                                   // 1,134 = 378 * 3
    pub n_poles: usize,                                    // 182   = 26 * 7
    pub pole_torsion_mod42: Vec<u8>,                       // len 182: (parent_shift + 6*s) % 42
    pub cortex_edges_lifted: Vec<(usize, usize, EdgeKind)>,// 5,388 = 3 * 1,796
    pub bridge_edges_lifted: Vec<(usize, usize)>,          // 1,974 = 7 * 282
    pub corridor_edges_lifted: Vec<(usize, usize)>,        // 504   = 7 * 72
    pub internal_k3_edges: Vec<(usize, usize)>,            // 1,134 = 3 * 378 internal triality K_3 edges
    pub internal_c7_edges: Vec<(usize, usize)>,            // 182   = 7 * 26  internal Klein C_7 cycle edges
    pub inherited_stage5: BTreeMap<usize, Stage5Record>,   // parent_prefix_id -> inherited record
    pub inherited_cumulative_w: i64,
}

impl InflatedG4 {
    pub fn total_nodes(&self) -> usize {
        self.n_cortex + self.n_poles
    }

    /// Exact closed-form lifted cover edge count: 3*1,796 + 7*(282+72) = 5,388 + 2,478 = 7,866!
    /// Matches exact Euler scaling chi(G4) = 1,316 - 7,866 = -6,550 = -(1,418*3 + 328*7).
    pub fn lifted_cover_edges(&self) -> usize {
        self.cortex_edges_lifted.len() + self.bridge_edges_lifted.len() + self.corridor_edges_lifted.len()
    }

    /// Exact Euler characteristic of the lifted cover: V - E = -6,550.
    pub fn euler_char_cover(&self) -> i64 {
        (self.total_nodes() as i64) - (self.lifted_cover_edges() as i64)
    }

    /// Full K3 + C7 tower edge count (7,866 + 1,134 + 182 = 9,182; acyclic P3/P7 fibers = 9,182 - 404 = 8,778).
    pub fn full_tower_total_edges(&self) -> usize {
        self.lifted_cover_edges() + self.internal_k3_edges.len() + self.internal_c7_edges.len()
    }
}

/// Constructively inflates the REAL canonical Q29 graph (g3_control_2150.json + Q37_poles.json)
/// from G(3) (404 nodes, 2,150 edges) -> G(4) (1,316 nodes, 7,866 lifted cover edges, 9,182 full K3/C7 tower edges),
/// inheriting all committed Stage 5 entries and cumulative winding `w`.
pub fn inflate_q29_to_g4(g: &GraphG3, stage5: &Stage5Memory, cumulative_w: i64) -> InflatedG4 {
    assert_eq!(g.n_cortex, 378);
    assert_eq!(g.n_poles, 26);

    let n_cortex = g.n_cortex * 3; // 1,134
    let n_poles = g.n_poles * 7;   // 182

    // 1. Unfold 26 Q37 poles -> 182 child poles with Z/7Z Klein torsion shifts (+6*s mod 42)
    let mut pole_torsion_mod42 = Vec::with_capacity(n_poles);
    for pm in &g.poles {
        for s in 0..7u8 {
            pole_torsion_mod42.push(((pm.shift as u8) + 6 * s) % 42);
        }
    }

    // 2. Lift all 1,796 real Q29 cortex edges -> 3 parallel copies (5,388),
    //    all 282 bridge edges -> 7 Klein sector copies (1,974),
    //    all 72 corridor edges -> 7 Klein sector copies (504).
    //    Total lifted cover = 5,388 + 1,974 + 504 = 7,866 exact unique typed edges!
    //    (Note: Q29 only has 354 boundary/corridor edges, NOT 404, so prose "-404" in
    //     fileB line 7107 cannot come from dropping s=0 boundary links; exact formula
    //     1796*3 + 354*7 = 7,866 gives exact Euler scaling chi = -(1418*3 + 328*7) = -6,550!)
    let mut cortex_edges_lifted = Vec::with_capacity(5388);
    let mut bridge_edges_lifted = Vec::with_capacity(1974);
    let mut corridor_edges_lifted = Vec::with_capacity(504);
    for &(u, v, kind) in &g.edges {
        match kind {
            EdgeKind::Unit | EdgeKind::Short => {
                for b in 0..3usize {
                    cortex_edges_lifted.push((3 * u + b, 3 * v + b, kind));
                }
            }
            EdgeKind::Bridge => {
                let m = v - 378;
                for s in 0..7usize {
                    bridge_edges_lifted.push((3 * u + (s % 3), n_cortex + 7 * m + s));
                }
            }
            EdgeKind::Corridor => {
                let m1 = u - 378;
                let m2 = v - 378;
                for s in 0..7usize {
                    corridor_edges_lifted.push((n_cortex + 7 * m1 + s, n_cortex + 7 * m2 + s));
                }
            }
        }
    }
    assert_eq!(cortex_edges_lifted.len(), 5388);
    assert_eq!(bridge_edges_lifted.len(), 1974);
    assert_eq!(corridor_edges_lifted.len(), 504);

    // 3. Internal triality K_3 triangles (1,134) and Klein C_7 cycles (182)
    let mut internal_k3_edges = Vec::with_capacity(n_cortex);
    for p in 0..g.n_cortex {
        let base = 3 * p;
        internal_k3_edges.push((base, base + 1));
        internal_k3_edges.push((base + 1, base + 2));
        internal_k3_edges.push((base + 2, base));
    }
    let mut internal_c7_edges = Vec::with_capacity(n_poles);
    for m in 0..g.n_poles {
        let base = n_cortex + 7 * m;
        for s in 0..7usize {
            internal_c7_edges.push((base + s, base + ((s + 1) % 7)));
        }
    }

    // 4. Stage 5 memory inheritance via parent prefix IDs
    let mut inherited_stage5 = BTreeMap::new();
    for (idx, (_k, rec)) in stage5.entries.iter().enumerate() {
        inherited_stage5.insert(idx, rec.clone());
    }

    InflatedG4 {
        n_cortex,
        n_poles,
        pole_torsion_mod42,
        cortex_edges_lifted,
        bridge_edges_lifted,
        corridor_edges_lifted,
        internal_k3_edges,
        internal_c7_edges,
        inherited_stage5,
        inherited_cumulative_w: cumulative_w,
    }
}

/// Zero-division alternating projection pi_* o pi^* = id over R = Z[phi, sqrt(2)]
/// verified across ALL 404 real Q29 fibers (378 cortex 1->3 + 26 poles 1->7)!
pub fn verify_zero_division_isometry(parent_act: &[Fiber], parent_mon: &[Fiber]) -> usize {
    assert_eq!(parent_act.len(), 378);
    assert_eq!(parent_mon.len(), 26);

    // Pullback pi^* replicates each parent fiber into 3 cortex children / 7 pole children
    let mut child_act: Vec<Fiber> = Vec::with_capacity(1134);
    for f in parent_act {
        child_act.push(f.clone());
        child_act.push(f.clone());
        child_act.push(f.clone());
    }
    let mut child_mon: Vec<Fiber> = Vec::with_capacity(182);
    for f in parent_mon {
        for _ in 0..7 {
            child_mon.push(f.clone());
        }
    }

    // Pushforward pi_*: exact alternating sum (1 - 1 + 1 = +1 and 1 - 1 + 1 - 1 + 1 - 1 + 1 = +1)
    let mut verified = 0usize;
    for (p, orig) in parent_act.iter().enumerate() {
        let b = 3 * p;
        let proj = fiber_add(&fiber_sub(&child_act[b], &child_act[b + 1]), &child_act[b + 2]);
        assert_eq!(&proj, orig, "cortex alternating isometry failed at {}", p);
        verified += 1;
    }
    for (m, orig) in parent_mon.iter().enumerate() {
        let b = 7 * m;
        let mut proj = child_mon[b].clone();
        proj = fiber_sub(&proj, &child_mon[b + 1]);
        proj = fiber_add(&proj, &child_mon[b + 2]);
        proj = fiber_sub(&proj, &child_mon[b + 3]);
        proj = fiber_add(&proj, &child_mon[b + 4]);
        proj = fiber_sub(&proj, &child_mon[b + 5]);
        proj = fiber_add(&proj, &child_mon[b + 6]);
        assert_eq!(&proj, orig, "pole alternating isometry failed at {}", m + 378);
        verified += 1;
    }
    verified
}

/// On-demand selective subtree inflation controller: unfolds ONLY colliding poles (1 -> 7)
/// and their real Q29 bridged cortex anchors (1 -> 3), or triggers full G(4) inflation when
/// active cortex density exceeds 85% (> 321 / 378 sites)!
pub struct DynamicInflationController {
    pub unfolded_poles: BTreeMap<usize, Vec<u8>>,
    pub unfolded_cortex: BTreeMap<usize, [usize; 3]>,
    pub full_g4_triggered: bool,
}

impl DynamicInflationController {
    pub fn new() -> Self {
        Self {
            unfolded_poles: BTreeMap::new(),
            unfolded_cortex: BTreeMap::new(),
            full_g4_triggered: false,
        }
    }

    pub fn handle_monopole_clash(&mut self, g: &GraphG3, pole_idx: usize, delta_theta_42: u8) -> bool {
        if delta_theta_42 % 42 == 0 {
            return false;
        }
        let k = pole_idx % 26;
        if self.unfolded_poles.contains_key(&k) {
            return false;
        }
        let base_shift = g.poles[k].shift as u8;
        let sectors: Vec<u8> = (0..7u8).map(|s| (base_shift + 6 * s) % 42).collect();
        self.unfolded_poles.insert(k, sectors);

        let pole_id = 378 + k;
        for &(nbr, kind) in &g.adj[pole_id] {
            if kind == EdgeKind::Bridge && nbr < 378 {
                self.unfolded_cortex.entry(nbr).or_insert([3 * nbr, 3 * nbr + 1, 3 * nbr + 2]);
            }
        }
        true
    }

    /// Q31 saturation trigger: active density > 85% (> 321 / 378) triggers full G(3) -> G(4) compaction+inflation!
    pub fn check_density_trigger(&mut self, active_cortex_sites: usize) -> bool {
        // Exact integer inequality: active * 100 > 378 * 85  (i.e. active >= 322)
        if active_cortex_sites * 100 > 378 * 85 {
            self.full_g4_triggered = true;
            true
        } else {
            false
        }
    }

    pub fn active_node_count(&self) -> usize {
        404 + self.unfolded_poles.len() * 6 + self.unfolded_cortex.len() * 2
    }

    pub fn inherited_key_lookup<'a>(&self, stage5: &'a Stage5Memory, key: &Stage5Key) -> Option<&'a Stage5Record> {
        stage5.entries.get(key)
    }
}
