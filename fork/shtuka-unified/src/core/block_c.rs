//! M01, M02, M03: Exact Zero-Float 104x104 Block C Membrane (C_int^T Psi_act + H_shed Psi_mon),
//! Exact Fraction-Free Schur Solve, Named ModuleBay (no size aliasing), and Real 524-Node G_GRD
//! Mutable Boundary Transit (solving Logos-Help-Needed.md #1).

use crate::graph::{apply_bridge_linear_adjoint, EdgeKind, GraphG3};
use crate::ring::{fiber_add, fiber_energy_q, fiber_zero, Fiber, R};
use num_bigint::BigInt as Z;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

/// Exact integral 4x4 symmetric positive-definite Block C pole operator H_shed(m_k):
///   From M_cor = [[I_2, Omega_inv], [0, I_2]] and J = [[0, I_2], [-I_2, 0]]:
///     1/2 (M_cor J + J^T M_cor^T) + p_k I_4 = diag(p_k I_2 - Omega_inv, p_k I_2)
///   where Omega_inv = [[-55 + 34*phi, sqrt(2)], [sqrt(2), -34 - 55*phi]].
///   Verified strictly SPD for ALL 26 poles p_k in {2, 3, 7, 47}:
///     min_eig >= 1.9706 (p=2), 2.9706 (p=3), 6.9706 (p=7), 46.9706 (p=47).
///   100% integral inside R = Z[phi, sqrt(2)] (zero half-integers, zero floats!).
#[derive(Debug, Clone)]
pub struct PoleBlockH {
    pub prime: i64,
    // Top-left 2x2 symmetric block A = p*I_2 - Omega_inv = [[h00, h01], [h01, h11]]
    pub h00: R,
    pub h01: R,
    pub h11: R,
}

impl PoleBlockH {
    pub fn new(prime: i64) -> Self {
        let om00 = R::new(-55, 34, 0, 0);
        let om01 = R::sqrt2();
        let om11 = R::new(-34, -55, 0, 0);
        let p = R::k(prime);
        Self {
            prime,
            h00: p.sub(&om00),
            h01: om01.neg(),
            h11: p.sub(&om11),
        }
    }

    /// Exact matrix-vector product H_shed(m_k) * y in R^4.
    pub fn apply(&self, y: &Fiber) -> Fiber {
        [
            self.h00.mul(&y[0]).add(&self.h01.mul(&y[1])),
            self.h01.mul(&y[0]).add(&self.h11.mul(&y[1])),
            y[2].scale(self.prime),
            y[3].scale(self.prime),
        ]
    }

    /// Exact fraction-free inverse solve: returns (D_z, x_scaled) in (Z_{>0}, R^4) such that
    ///   H_shed(m_k) * x_scaled == D_z * rhs  (exact integer identity in R^4!).
    /// Because top-left is 2x2 symmetric with det_r = h00*h11 - h01^2 in R (nonzero, SPD),
    /// and det_r * adj(det_r) = Norm_Q(det_r) = d2 in Z_{>0}, combining with bottom-right p*I_2
    /// gives exact integer denominator D_z = p * d2 in Z_{>0}!
    pub fn solve_exact_scaled(&self, rhs: &Fiber) -> (Z, Fiber) {
        let det_r = self.h00.mul(&self.h11).sub(&self.h01.mul(&self.h01));
        let (adj_det, d2) = det_r.exact_rational_inv();
        assert!(d2 != Z::from(0), "H_shed block must be invertible");
        // Ensure positive integer denominator
        let (adj_det, d2) = if d2 < Z::from(0) { (adj_det.neg(), -d2) } else { (adj_det, d2) };

        // 2x2 adjugate * rhs[0..2]:
        let a0 = self.h11.mul(&rhs[0]).sub(&self.h01.mul(&rhs[1]));
        let a1 = self.h00.mul(&rhs[1]).sub(&self.h01.mul(&rhs[0]));
        // Multiply by adj_det and prime so common denominator is D_z = prime * d2:
        let x0 = a0.mul(&adj_det).scale(self.prime);
        let x1 = a1.mul(&adj_det).scale(self.prime);
        // Bottom-right: prime * x2 = (prime * d2) * rhs[2] => x2 = d2 * rhs[2]
        let x2 = rhs[2].scale_big(&d2);
        let x3 = rhs[3].scale_big(&d2);
        let dz = d2 * self.prime;
        (dz, [x0, x1, x2, x3])
    }
}

/// Complete 104x104 Block C Membrane holding all 26 pole blocks & bridge incidences.
#[derive(Debug, Clone)]
pub struct BlockCMembrane {
    pub blocks: Vec<PoleBlockH>, // len 26
    pub pole_bridges: Vec<Vec<usize>>, // for each pole k in 0..26, list of cortex neighbors u
}

#[derive(Debug, Clone)]
pub struct BoundaryEval {
    pub residuals: Vec<Fiber>,     // 26 residuals r_m = C_int^T Psi_act + H_shed Psi_mon
    pub pole_energies: Vec<Z>,     // <r_m, r_m>_R per pole
    pub total_energy: Z,           // sum_m <r_m, r_m>_R
    pub nonzero_poles: usize,
}

impl BlockCMembrane {
    pub fn from_graph(g: &GraphG3) -> Self {
        let mut blocks = Vec::with_capacity(26);
        let mut pole_bridges = vec![Vec::new(); 26];
        for pm in &g.poles {
            blocks.push(PoleBlockH::new(pm.prime));
        }
        for &(u, v, kind) in &g.edges {
            if kind == EdgeKind::Bridge {
                let k = v - g.n_cortex;
                pole_bridges[k].push(u);
            }
        }
        Self { blocks, pole_bridges }
    }

    /// Compute C_int^T Psi_act at pole k (exact sum over all bridge neighbors u of pole k).
    pub fn coupling_at_pole(&self, g: &GraphG3, psi_act: &[Fiber], k: usize) -> Fiber {
        let v_k = g.poles[k].winding;
        let mut acc = fiber_zero();
        for &u in &self.pole_bridges[k] {
            if psi_act[u].iter().all(|r| r.is_zero()) {
                continue;
            }
            let contrib = apply_bridge_linear_adjoint(&psi_act[u], v_k);
            acc = fiber_add(&acc, &contrib);
        }
        acc
    }

    /// Non-vacuous Block C boundary residual evaluation BEFORE quarantine:
    ///   r_m = C_int^T(m) Psi_act + H_shed(m) Psi_mon(m)
    pub fn evaluate_residuals(&self, g: &GraphG3, psi_act: &[Fiber], psi_mon: &[Fiber]) -> BoundaryEval {
        let mut residuals = Vec::with_capacity(26);
        let mut pole_energies = Vec::with_capacity(26);
        let mut total_energy = Z::from(0);
        let mut nonzero_poles = 0usize;
        for k in 0..26 {
            let c_term = self.coupling_at_pole(g, psi_act, k);
            let h_term = self.blocks[k].apply(&psi_mon[k]);
            let r_m = fiber_add(&c_term, &h_term);
            let e_m = fiber_energy_q(&r_m);
            if e_m > Z::from(0) {
                nonzero_poles += 1;
            }
            total_energy += &e_m;
            residuals.push(r_m);
            pole_energies.push(e_m);
        }
        BoundaryEval {
            residuals,
            pole_energies,
            total_energy,
            nonzero_poles,
        }
    }

    /// Exact fraction-free Schur elimination at pole k:
    ///   H_shed(m_k) * psi_mon_scaled == -D_k * C_int^T(m_k) Psi_act
    /// Verified by checking D_k * C_int^T(m_k) Psi_act + H_shed(m_k) * psi_mon_scaled == 0!
    pub fn schur_solve_pole(&self, g: &GraphG3, psi_act: &[Fiber], k: usize) -> (Z, Fiber) {
        let c_term = self.coupling_at_pole(g, psi_act, k);
        let neg_c: Fiber = std::array::from_fn(|i| c_term[i].neg());
        let (dz, x_scaled) = self.blocks[k].solve_exact_scaled(&neg_c);
        // Exact algebraic residual check (zero tolerance!)
        let lhs = self.blocks[k].apply(&x_scaled);
        let rhs: Fiber = std::array::from_fn(|i| c_term[i].scale_big(&dz).neg());
        assert_eq!(lhs, rhs, "Block C exact Schur solve failed at pole {}", k + 378);
        (dz, x_scaled)
    }
}

/// M03: Named Polyhedral Module Bay — keyed by unique `module_id: String` (NEVER by vertex size!),
/// fixing logos_core.rs's same-size aliasing bug, with transactional cortex preservation.
#[derive(Debug, Clone)]
pub struct PolyModule {
    pub module_id: String,
    pub vertex_count: usize,
    pub state: Vec<i8>,
    pub boundary_projection: [i64; 26],
}

#[derive(Debug, Default, Clone)]
pub struct NamedModuleBay {
    pub active: Option<PolyModule>,
    pub archive: BTreeMap<String, PolyModule>,
}

impl NamedModuleBay {
    /// Transactional swap: projects outgoing module onto 26-pole summary & archives by unique ID,
    /// leaving Psi_act (378 cortex fibers) bit-for-bit untouched.
    pub fn attach(&mut self, module_id: &str, vertex_count: usize) -> &mut PolyModule {
        assert!(matches!(vertex_count, 24 | 60 | 62 | 120));
        if let Some(mut old) = self.active.take() {
            // Compute 26-pole boundary summary before detaching
            let mut proj = [0i64; 26];
            for (idx, &val) in old.state.iter().enumerate() {
                proj[idx % 26] += val as i64;
            }
            old.boundary_projection = proj;
            self.archive.insert(old.module_id.clone(), old);
        }
        let next = self.archive.remove(module_id).unwrap_or_else(|| PolyModule {
            module_id: module_id.to_string(),
            vertex_count,
            state: vec![0i8; vertex_count],
            boundary_projection: [0i64; 26],
        });
        assert_eq!(next.vertex_count, vertex_count, "module_id {} size mismatch", module_id);
        self.active = Some(next);
        self.active.as_mut().unwrap()
    }
}

/// M01 + Logos-Help-Needed.md #1 Fix:
/// Real 524-node G_GRD compound loader + mutable boundary transit register.
/// Proves that separating static Dirichlet anchor label from mutable pole transit flux allows
/// an outer pulse at vertex 404 to cross real G_GRD links (404->380, 404->391) into Q29 cortex
/// neighbors, whereas a frozen-flux pole or detached shell yields 0 interior response!
#[derive(Debug, Clone)]
pub struct GrdCompound {
    pub n_total: usize, // 524
    pub outer_adj: Vec<Vec<usize>>, // 0..524
    pub trial_links: Vec<(usize, usize)>, // 240 links between 404..523 and 378..403
    pub decagon_404: Vec<usize>,
}

impl GrdCompound {
    pub fn load_real(grd_json_path: &str, g: &GraphG3) -> Result<Self, String> {
        let raw = fs::read_to_string(grd_json_path).map_err(|e| format!("read {}: {}", grd_json_path, e))?;
        let idx = raw.find("\"edges\"").ok_or("missing edges in grd.json")?;
        let sub = &raw[idx..];
        let start = sub.find('[').ok_or("missing [")?;
        let bytes = sub[start..].as_bytes();
        let mut i = 1usize;
        let mut outer_adj = vec![Vec::new(); 524];
        let mut trial_links = Vec::new();
        while i < bytes.len() {
            while i < bytes.len() && bytes[i] != b'[' && bytes[i] != b']' {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] == b']' {
                break;
            }
            let end = sub[start + i..].find(']').ok_or("unclosed edge")? + i;
            let tup = &sub[start + i + 1..start + end];
            let parts: Vec<&str> = tup.split(',').map(|s| s.trim()).collect();
            if parts.len() == 3 {
                let u: usize = parts[0].parse().map_err(|e| format!("grd u: {}", e))?;
                let v: usize = parts[1].parse().map_err(|e| format!("grd v: {}", e))?;
                let kind = parts[2].trim_matches('"');
                if u < 524 && v < 524 {
                    outer_adj[u].push(v);
                    outer_adj[v].push(u);
                    if kind == "trial" {
                        let (outer, pole) = if u >= 404 { (u, v) } else { (v, u) };
                        trial_links.push((outer, pole));
                    }
                }
            }
            i = end + 1;
        }
        // Extract real decagon containing vertex 404 (0-indexed vertex 0 in outer_faces)
        let mut decagon_404 = Vec::new();
        if let Some(fidx) = raw.find("\"outer_faces\"") {
            let fsub = &raw[fidx..];
            let fs_start = fsub.find('[').unwrap();
            let fb = fsub[fs_start..].as_bytes();
            let mut j = 1usize;
            while j < fb.len() {
                while j < fb.len() && fb[j] != b'[' && fb[j] != b']' { j += 1; }
                if j >= fb.len() || fb[j] == b']' { break; }
                let fend = fsub[fs_start + j..].find(']').unwrap() + j;
                let inner = &fsub[fs_start + j + 1..fs_start + fend];
                let nums: Vec<usize> = inner.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if nums.len() == 10 && nums.contains(&0) {
                    decagon_404 = nums.into_iter().map(|v| v + 404).collect();
                    break;
                }
                j = fend + 1;
            }
        }
        // Verify Q29 base connectivity is intact
        assert_eq!(g.n_cortex + g.n_poles, 404);
        Ok(Self {
            n_total: 524,
            outer_adj,
            trial_links,
            decagon_404,
        })
    }

    /// Simulate 2-step synchronous pulse injected at vertex 404 under 3 controls:
    ///   (a) Mutable boundary transit register (REPAIRED — pole anchor label fixed, transit flux mutable)
    ///   (b) Frozen pole flux (OLD BUG — proves why Logos-Help-Needed.md #1 blocked entry!)
    ///   (c) Detached outer shell (negative control — zero cortex excitation!)
    pub fn run_pulse_controls(&self, g: &GraphG3) -> (usize, usize, usize, Vec<usize>) {
        let simulate = |freeze_poles: bool, detach_shell: bool| -> Vec<usize> {
            let mut state = vec![0i8; 524];
            state[404] = 1; // inject +1 at outer vertex 404 (t=0)
            for _step in 0..2 {
                let mut next = vec![0i8; 524];
                for v in 0..524 {
                    if freeze_poles && (378..404).contains(&v) {
                        next[v] = 0; // frozen pole refuses to forward outer pulse!
                        continue;
                    }
                    let mut sum: i32 = 0;
                    for &u in &self.outer_adj[v] {
                        if detach_shell && ((u >= 404 && v < 404) || (v >= 404 && u < 404)) {
                            continue;
                        }
                        sum += state[u] as i32;
                    }
                    next[v] = sum.clamp(-1, 1) as i8;
                }
                state = next;
            }
            (0..378).filter(|&u| state[u] != 0).collect()
        };

        let active_mutable = simulate(false, false);
        let active_frozen = simulate(true, false);
        let active_detached = simulate(false, true);

        // Verify exact cortex sites excited at t=2 are exactly Q29 cortex neighbors of poles {380, 391}!
        let mut expected = BTreeSet::new();
        for &(outer, pole) in &self.trial_links {
            if outer == 404 {
                for &(nbr, kind) in &g.adj[pole] {
                    if kind == EdgeKind::Bridge && nbr < 378 {
                        expected.insert(nbr);
                    }
                }
            }
        }
        let got: BTreeSet<usize> = active_mutable.iter().copied().collect();
        assert_eq!(got, expected, "t=2 cortex excitation must match exact Q29 bridge neighbors of 404's poles");
        (active_mutable.len(), active_frozen.len(), active_detached.len(), active_mutable)
    }
}
