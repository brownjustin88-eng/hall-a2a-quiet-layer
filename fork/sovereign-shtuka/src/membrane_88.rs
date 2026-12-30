//! 352×352 Block C Membrane: exact boundary solver across all 88 G_Dual monopoles
//!
//! Extends the 26-monopole Block C to the full 88-monopole G_Dual:
//!   26 DD octahedral (primes 2,3,5,7) + 62 DT icosahedral (primes 2,3,5)
//! = 88 poles × 4 fiber components = 352-dimensional exact membrane
//!
//! H_shed(m_k) = [[p_k I_2 + Omega_inv_top, 0], [0, p_k I_2]]
//! where Omega_inv = [[-8+5φ, -(1+φ)√2], [-(1+φ)√2, 55+89φ]]

use crate::zfractional4::R;
use crate::transport::Fiber;
use crate::gdual_586::{GraphGDual586, DualEdgeKind, GDUAL_TOTAL, TOTAL_MONOPOLES};
use crate::hecke::{fiber_energy, sqrt2};
use num_bigint::BigInt as Z;

/// Exact 4×4 symmetric positive-definite H_shed block for one monopole
#[derive(Debug, Clone)]
pub struct HshedBlock {
    pub pole_id: usize,
    pub prime: i64,
    pub h00: R,
    pub h01: R,
    pub h11: R,
}

impl HshedBlock {
    pub fn new(pole_id: usize, prime: i64) -> Self {
        let om00 = R::new(-8, 5, 0, 0);
        let om01 = R::new(0, 0, -1, -1); // -(1+φ)√2
        let om11 = R::new(55, 89, 0, 0);
        let p = R::new(prime, 0, 0, 0);
        Self {
            pole_id,
            prime,
            h00: p.add(&om00),
            h01: om01.neg(),
            h11: p.add(&om11),
        }
    }

    pub fn apply(&self, y: &Fiber) -> Fiber {
        let p = R::new(self.prime, 0, 0, 0);
        [
            self.h00.mul(&y[0]).add(&self.h01.mul(&y[1])),
            self.h01.mul(&y[0]).add(&self.h11.mul(&y[1])),
            p.mul(&y[2]),
            p.mul(&y[3]),
        ]
    }

    pub fn verify_spd(&self) -> bool {
        let det = self.h00.mul(&self.h11).sub(&self.h01.mul(&self.h01));
        self.h00.sign_real_exact() == 1 && det.sign_real_exact() == 1
    }

    /// Fraction-free exact solve: H * x_scaled = D * rhs
    pub fn solve_exact(&self, rhs: &Fiber) -> (Z, Fiber) {
        let det_r = self.h00.mul(&self.h11).sub(&self.h01.mul(&self.h01));
        let (adj_det, d2) = det_r.exact_rational_inv();
        assert!(d2 != Z::from(0), "H_shed must be invertible at pole {}", self.pole_id);
        let (adj_det, d2) = if d2 < Z::from(0) { (adj_det.neg(), -d2) } else { (adj_det, d2) };

        let a0 = self.h11.mul(&rhs[0]).sub(&self.h01.mul(&rhs[1]));
        let a1 = self.h00.mul(&rhs[1]).sub(&self.h01.mul(&rhs[0]));
        let p_big = Z::from(self.prime);
        let x0 = a0.mul(&adj_det).scale_big(&p_big);
        let x1 = a1.mul(&adj_det).scale_big(&p_big);
        let x2 = rhs[2].scale_big(&d2);
        let x3 = rhs[3].scale_big(&d2);
        let dz = &d2 * self.prime;
        (dz, [x0, x1, x2, x3])
    }
}

/// 352×352 Block C Membrane: 88 poles, each with an H_shed block + bridge incidence
#[derive(Debug)]
pub struct Membrane88 {
    pub blocks: Vec<HshedBlock>,
    pub pole_ids: Vec<usize>,
    pub bridge_neighbors: Vec<Vec<(usize, DualEdgeKind)>>,
}

/// Evaluation result
#[derive(Debug)]
pub struct MembraneEval {
    pub residual_energies: Vec<Z>,
    pub total_energy: Z,
    pub nonzero_count: usize,
    pub all_spd: bool,
}

impl Membrane88 {
    pub fn from_gdual(graph: &GraphGDual586) -> Self {
        let mut blocks = Vec::with_capacity(TOTAL_MONOPOLES);
        let mut pole_ids = Vec::with_capacity(TOTAL_MONOPOLES);
        let mut bridge_neighbors = Vec::with_capacity(TOTAL_MONOPOLES);

        for (id, pm) in &graph.poles_88 {
            blocks.push(HshedBlock::new(*id, pm.prime));
            pole_ids.push(*id);
            let neighbors: Vec<(usize, DualEdgeKind)> = graph.adj[*id]
                .iter()
                .filter(|&&(n, k)| {
                    matches!(k, DualEdgeKind::Bridge | DualEdgeKind::Trial | DualEdgeKind::DualBridge)
                })
                .copied()
                .collect();
            bridge_neighbors.push(neighbors);
        }

        Self { blocks, pole_ids, bridge_neighbors }
    }

    pub fn verify_all_spd(&self) -> bool {
        self.blocks.iter().all(|b| b.verify_spd())
    }

    /// Evaluate boundary residual for each pole given cortex and monopole field states
    pub fn evaluate(&self, psi_cortex: &[Fiber], psi_monopole: &[Fiber]) -> MembraneEval {
        assert_eq!(psi_monopole.len(), self.blocks.len());
        let mut residual_energies = Vec::with_capacity(self.blocks.len());
        let mut total_energy = Z::from(0);
        let mut nonzero_count = 0usize;

        for (k, block) in self.blocks.iter().enumerate() {
            // H_shed contribution
            let h_term = block.apply(&psi_monopole[k]);

            // Coupling sum: sum over bridge neighbors
            let mut coupling = [R::zero(), R::zero(), R::zero(), R::zero()];
            for &(nbr, _kind) in &self.bridge_neighbors[k] {
                if nbr < psi_cortex.len() {
                    for i in 0..4 {
                        coupling[i] = coupling[i].add(&psi_cortex[nbr][i]);
                    }
                }
            }

            // Residual = coupling + H_shed * psi_mon
            let residual: Fiber = [
                coupling[0].add(&h_term[0]),
                coupling[1].add(&h_term[1]),
                coupling[2].add(&h_term[2]),
                coupling[3].add(&h_term[3]),
            ];

            let energy = fiber_energy(&residual);
            if energy > Z::from(0) {
                nonzero_count += 1;
            }
            total_energy += &energy;
            residual_energies.push(energy);
        }

        MembraneEval {
            residual_energies,
            total_energy,
            nonzero_count,
            all_spd: self.verify_all_spd(),
        }
    }

    /// Fraction-free Schur elimination at pole k: solve for monopole state
    /// given cortex field, returning (denominator, scaled solution)
    pub fn schur_solve_pole(&self, psi_cortex: &[Fiber], k: usize) -> (Z, Fiber) {
        let mut coupling = [R::zero(), R::zero(), R::zero(), R::zero()];
        for &(nbr, _kind) in &self.bridge_neighbors[k] {
            if nbr < psi_cortex.len() {
                for i in 0..4 {
                    coupling[i] = coupling[i].add(&psi_cortex[nbr][i]);
                }
            }
        }
        let neg_c: Fiber = [coupling[0].neg(), coupling[1].neg(), coupling[2].neg(), coupling[3].neg()];
        self.blocks[k].solve_exact(&neg_c)
    }

    /// Solve all 88 poles simultaneously
    pub fn schur_solve_all(&self, psi_cortex: &[Fiber]) -> Vec<(Z, Fiber)> {
        (0..self.blocks.len())
            .map(|k| self.schur_solve_pole(psi_cortex, k))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gdual_586::GraphGDual586;

    fn load_graph() -> GraphGDual586 {
        let tsv = std::fs::read_to_string(
            std::env::var("LOGOS_GDUAL_TSV").unwrap_or_else(|_| "data/gdual_586_edges_sorted.tsv".into()),
        ).expect("read gdual TSV");
        let mut g = GraphGDual586::from_edge_tsv(&tsv);
        // Add minimal pole metadata for all 88
        use std::collections::BTreeMap;
        let mut poles = BTreeMap::new();
        for i in 0..26 {
            let id = 378 + i;
            let prime = if i < 6 { 2 } else if i < 14 { 3 } else if i < 20 { 5 } else { 7 };
            poles.insert(id, crate::gdual_586::DualPoleMeta {
                id, face_size: 0,
                prime, shift: ((i * 7 + 3) % 42) as i64,
                winding: [1, 0, -1, 1], zphi_centroid: None,
            });
        }
        let face_sizes = [10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10,
                          6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
                          4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4];
        let mut n_sq = 0usize; let mut n_hex = 0; let mut n_dec = 0;
        for (fi, &fs) in face_sizes.iter().enumerate() {
            let pid = 524 + fi;
            let (prime, shift, winding) = match fs {
                10 => { let k = n_dec; n_dec += 1; (5i64, ((6*k+1)%42) as i64, [1i64,0,1,-1]) }
                6 => { let k = n_hex; n_hex += 1; (3, ((14*(k%3)+7)%42) as i64, [1,-1,0,1]) }
                4 => { let k = n_sq; n_sq += 1; (2, ((21*(k%2)+3)%42) as i64, [0,1,-1,1]) }
                _ => unreachable!(),
            };
            poles.insert(pid, crate::gdual_586::DualPoleMeta {
                id: pid, face_size: fs, prime, shift, winding, zphi_centroid: None,
            });
        }
        g.poles_88 = poles;
        g
    }

    #[test]
    fn test_membrane_88_creation() {
        let g = load_graph();
        let m = Membrane88::from_gdual(&g);
        assert_eq!(m.blocks.len(), 88);
        assert_eq!(m.pole_ids.len(), 88);
    }

    #[test]
    fn test_all_88_spd() {
        let g = load_graph();
        let m = Membrane88::from_gdual(&g);
        assert!(m.verify_all_spd(), "all 88 H_shed blocks must be SPD");
    }

    #[test]
    fn test_hshed_spd_prime_2() {
        let b = HshedBlock::new(378, 2);
        assert!(b.verify_spd());
    }

    #[test]
    fn test_hshed_spd_prime_3() {
        let b = HshedBlock::new(378, 3);
        assert!(b.verify_spd());
    }

    #[test]
    fn test_hshed_spd_prime_5() {
        let b = HshedBlock::new(524, 5);
        assert!(b.verify_spd());
    }

    #[test]
    fn test_hshed_spd_prime_7() {
        let b = HshedBlock::new(390, 7);
        assert!(b.verify_spd());
    }

    #[test]
    fn test_hshed_spd_prime_47() {
        let b = HshedBlock::new(400, 47);
        assert!(b.verify_spd());
    }

    #[test]
    fn test_zero_field_zero_residual() {
        let g = load_graph();
        let m = Membrane88::from_gdual(&g);
        let psi_cortex: Vec<Fiber> = vec![[R::zero(), R::zero(), R::zero(), R::zero()]; 498];
        let psi_mon: Vec<Fiber> = vec![[R::zero(), R::zero(), R::zero(), R::zero()]; 88];
        let eval = m.evaluate(&psi_cortex, &psi_mon);
        assert_eq!(eval.total_energy, Z::from(0));
        assert_eq!(eval.nonzero_count, 0);
    }

    #[test]
    fn test_schur_solve_consistency() {
        let g = load_graph();
        let m = Membrane88::from_gdual(&g);
        let mut psi_cortex: Vec<Fiber> = vec![[R::zero(), R::zero(), R::zero(), R::zero()]; 498];
        // Set a nonzero cortex probe
        psi_cortex[0] = [R::new(1, 1, 0, 0), R::new(0, 0, 1, 0), R::new(2, -1, 1, 1), R::new(-1, 2, -1, 1)];
        let (dz, x_scaled) = m.schur_solve_pole(&psi_cortex, 0);
        assert!(dz > Z::from(0), "denominator must be positive");
        // Verify: H * x_scaled should cancel the coupling
        let h_x = m.blocks[0].apply(&x_scaled);
        let mut coupling = [R::zero(), R::zero(), R::zero(), R::zero()];
        for &(nbr, _) in &m.bridge_neighbors[0] {
            if nbr < psi_cortex.len() {
                for i in 0..4 {
                    coupling[i] = coupling[i].add(&psi_cortex[nbr][i]);
                }
            }
        }
        // H * x_scaled + dz * coupling should be zero
        for i in 0..4 {
            let check = h_x[i].add(&coupling[i].scale_big(&dz));
            assert!(check.is_zero(), "Schur solve residual must vanish at component {}", i);
        }
    }

    #[test]
    fn test_all_bridge_neighbors_exist() {
        let g = load_graph();
        let m = Membrane88::from_gdual(&g);
        for (k, neighbors) in m.bridge_neighbors.iter().enumerate() {
            assert!(!neighbors.is_empty(),
                "pole {} (id={}) must have at least one bridge neighbor",
                k, m.pole_ids[k]);
        }
    }
}
