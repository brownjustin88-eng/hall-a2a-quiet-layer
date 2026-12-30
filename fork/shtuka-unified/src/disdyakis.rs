#![forbid(unsafe_code)]
//! Exact Polar-42 Disdyakis Dodecahedron 26-Monopole Boundary Shell over R = Z[phi, sqrt(2)].
//!
//! Originated from claude-chat's `disdyakis.rs` and REPAIRED on BOTH geometry and topology:
//!   1. Exact polar-42 coordinates in Z[sqrt(2)]^3 ⊂ R^3 (dual to canonical Great Rhombicuboctahedron
//!      vertices `(±(1+2√2), ±(1+√2), ±1)` with LCM(7, 3, 14) = 42):
//!        - 6  Axial   (deg 8): permutations of `(±(-6 + 12√2), 0, 0)`
//!        - 8  Cubic   (deg 6): `(±(-14 + 14√2), ±(-14 + 14√2), ±(-14 + 14√2))`
//!        - 12 Rhombic (deg 4): permutations of `(±(-6 + 9√2), ±(-6 + 9√2), 0)`
//!   2. True Disdyakis Dodecahedron adjacency: Axial `(±a, 0, 0)` connects to the 4 Rhombic vertices
//!      sharing the SAME sign on that axis (NOT equatorial `x = 0`!).
//!   3. Actual face enumeration (NO hardcoded `48`!): enumerates all 48 triangular faces directly from
//!      the 72 edges, verifies every edge belongs to EXACTLY 2 faces (closed convex 2-manifold),
//!      computes V - E + F = 26 - 72 + 48 = 2 from counted faces, and verifies ALL 144/144 exact
//!      polar dot products `v_DD · v_GRC == R::k(42)`!
//!
//! ZERO floats, ZERO unsafe, unified directly on canonical `crate::ring::R`.

use crate::graph::PoleMeta;
use crate::ring::R;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DDOrbit {
    Axial,   // 6 vertices, degree 8
    Cubic,   // 8 vertices, degree 6
    Rhombic, // 12 vertices, degree 4
}

#[derive(Debug, Clone)]
pub struct DisdyakisVertex {
    pub index: usize,
    pub orbit: DDOrbit,
    pub coords: [R; 3],
    pub sign_dir: [i8; 3], // canonical sign triple in {-1, 0, +1}^3
}

#[derive(Debug, Clone)]
pub struct DisdyakisShell {
    pub vertices: Vec<DisdyakisVertex>, // 26
    pub edges: Vec<(usize, usize)>,     // 72
    pub faces: Vec<[usize; 3]>,         // 48 (actually enumerated!)
    pub grc_dual_vertices: Vec<[R; 3]>, // 48 Great Rhombicuboctahedron vertices paired with faces
}

pub fn dot3_r(a: &[R; 3], b: &[R; 3]) -> R {
    a[0].mul(&b[0]).add(&a[1].mul(&b[1])).add(&a[2].mul(&b[2]))
}

impl DisdyakisShell {
    pub fn build_polar_42() -> Self {
        let mut vertices = Vec::with_capacity(26);
        let mut idx = 0usize;

        // Exact Z[sqrt(2)] polar-42 magnitudes embedded cleanly in canonical R = Z[phi, sqrt(2)]:
        let mag_ax = R::new(-6, 0, 12, 0);  // -6 + 12*sqrt(2) = 42 / (1 + 2*sqrt(2))
        let mag_cu = R::new(-14, 0, 14, 0); // -14 + 14*sqrt(2) = 42 / (3*(1 + sqrt(2)))
        let mag_rh = R::new(-6, 0, 9, 0);   // -6 + 9*sqrt(2)  = 42 / (2 + 3*sqrt(2))

        // 6 Axial vertices: (±mag_ax, 0, 0) and cyclic permutations
        for axis in 0..3 {
            for &sgn in &[1i8, -1] {
                let mut coords = [R::zero(), R::zero(), R::zero()];
                let mut sign_dir = [0i8; 3];
                coords[axis] = if sgn > 0 { mag_ax.clone() } else { mag_ax.neg() };
                sign_dir[axis] = sgn;
                vertices.push(DisdyakisVertex { index: idx, orbit: DDOrbit::Axial, coords, sign_dir });
                idx += 1;
            }
        }
        assert_eq!(idx, 6);

        // 8 Cubic vertices: (±mag_cu, ±mag_cu, ±mag_cu)
        for &sx in &[1i8, -1] {
            for &sy in &[1i8, -1] {
                for &sz in &[1i8, -1] {
                    let s = [sx, sy, sz];
                    let coords = std::array::from_fn(|k| if s[k] > 0 { mag_cu.clone() } else { mag_cu.neg() });
                    vertices.push(DisdyakisVertex { index: idx, orbit: DDOrbit::Cubic, coords, sign_dir: s });
                    idx += 1;
                }
            }
        }
        assert_eq!(idx, 14);

        // 12 Rhombic vertices: (0, ±mag_rh, ±mag_rh) and cyclic permutations
        for zero_axis in 0..3 {
            let a1 = (zero_axis + 1) % 3;
            let a2 = (zero_axis + 2) % 3;
            for &s1 in &[1i8, -1] {
                for &s2 in &[1i8, -1] {
                    let mut coords = [R::zero(), R::zero(), R::zero()];
                    let mut sign_dir = [0i8; 3];
                    coords[a1] = if s1 > 0 { mag_rh.clone() } else { mag_rh.neg() };
                    coords[a2] = if s2 > 0 { mag_rh.clone() } else { mag_rh.neg() };
                    sign_dir[a1] = s1;
                    sign_dir[a2] = s2;
                    vertices.push(DisdyakisVertex { index: idx, orbit: DDOrbit::Rhombic, coords, sign_dir });
                    idx += 1;
                }
            }
        }
        assert_eq!(idx, 26);

        // Build TRUE Disdyakis Dodecahedron edges (72):
        // Two vertices from different orbits are adjacent iff they agree on EVERY axis where BOTH are nonzero!
        //   - Axial (1 nonzero axis) <-> Cubic (3 nonzero axes): 6 * 4 = 24 edges
        //   - Axial (1 nonzero axis) <-> Rhombic (2 nonzero axes): same nonzero axis & same sign => 6 * 4 = 24 edges
        //   - Cubic (3 nonzero axes) <-> Rhombic (2 nonzero axes): agree on both nonzero axes of Rhombic => 12 * 2 = 24 edges
        let mut edge_set: BTreeSet<(usize, usize)> = BTreeSet::new();
        for i in 0..6 {
            let ax = &vertices[i].sign_dir;
            let ax_axis = (0..3).find(|&k| ax[k] != 0).unwrap();
            // Axial-Cubic
            for j in 6..14 {
                if vertices[j].sign_dir[ax_axis] == ax[ax_axis] {
                    edge_set.insert((i, j));
                }
            }
            // Axial-Rhombic (REPAIRED: Rhombic must be NONZERO with SAME sign on ax_axis!)
            for j in 14..26 {
                if vertices[j].sign_dir[ax_axis] == ax[ax_axis] {
                    edge_set.insert((i, j));
                }
            }
        }
        // Cubic-Rhombic
        for i in 6..14 {
            let cu = &vertices[i].sign_dir;
            for j in 14..26 {
                let rh = &vertices[j].sign_dir;
                let ok = (0..3).all(|k| rh[k] == 0 || rh[k] == cu[k]);
                if ok {
                    edge_set.insert((i, j));
                }
            }
        }
        let edges: Vec<(usize, usize)> = edge_set.iter().copied().collect();

        // ACTUALLY ENUMERATE all triangular faces (Axial, Cubic, Rhombic) from edges (NO hardcoded 48!)
        let mut faces = Vec::new();
        let mut grc_dual_vertices = Vec::new();
        let g_big = R::new(1, 0, 2, 0); // 1 + 2*sqrt(2)
        let g_mid = R::new(1, 0, 1, 0); // 1 + sqrt(2)
        let g_sml = R::one();           // 1

        for i in 0..6 {
            let ax_axis = (0..3).find(|&k| vertices[i].sign_dir[k] != 0).unwrap();
            for j in 6..14 {
                if !edge_set.contains(&(i, j)) {
                    continue;
                }
                for k in 14..26 {
                    if edge_set.contains(&(i, k)) && edge_set.contains(&(j, k)) {
                        faces.push([i, j, k]);
                        // Corresponding dual Great Rhombicuboctahedron vertex:
                        //   axis of Axial gets (1+2s2), remaining nonzero axis of Rhombic gets (1+s2),
                        //   zero axis of Rhombic gets 1, all with signs from Cubic!
                        let rh_zero = (0..3).find(|&a| vertices[k].sign_dir[a] == 0).unwrap();
                        let rh_other = 3 - ax_axis - rh_zero;
                        let cu_s = vertices[j].sign_dir;
                        let mut grc = [R::zero(), R::zero(), R::zero()];
                        grc[ax_axis] = if cu_s[ax_axis] > 0 { g_big.clone() } else { g_big.neg() };
                        grc[rh_other] = if cu_s[rh_other] > 0 { g_mid.clone() } else { g_mid.neg() };
                        grc[rh_zero] = if cu_s[rh_zero] > 0 { g_sml.clone() } else { g_sml.neg() };
                        grc_dual_vertices.push(grc);
                    }
                }
            }
        }

        Self {
            vertices,
            edges,
            faces,
            grc_dual_vertices,
        }
    }

    /// True Euler characteristic computed from actual counted vertices, edges, and enumerated faces.
    pub fn euler_characteristic(&self) -> i32 {
        self.vertices.len() as i32 - self.edges.len() as i32 + self.faces.len() as i32
    }

    /// Verify closed 2-manifold condition: every edge belongs to EXACTLY 2 enumerated triangular faces!
    pub fn verify_closed_manifold(&self) -> bool {
        let mut counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for &e in &self.edges {
            counts.insert(e, 0);
        }
        for &[a, b, c] in &self.faces {
            for (u, v) in [(a, b), (a, c), (b, c)] {
                let key = if u < v { (u, v) } else { (v, u) };
                *counts.get_mut(&key).unwrap() += 1;
            }
        }
        counts.len() == 72 && counts.values().all(|&c| c == 2)
    }

    /// Verify ALL 144/144 exact polar-42 dot products (every face's 3 DD vertices dot its dual GRC vertex == 42)
    /// AND strict convexity (every other DD vertex dots < 42 with that GRC vertex!).
    pub fn verify_polar_42_and_convexity(&self) -> (usize, usize) {
        let forty_two = R::k(42);
        let mut exact_42 = 0usize;
        let mut strict_interior = 0usize;
        for (fi, &[a, b, c]) in self.faces.iter().enumerate() {
            let grc = &self.grc_dual_vertices[fi];
            for v in 0..26 {
                let d = dot3_r(&self.vertices[v].coords, grc);
                if v == a || v == b || v == c {
                    assert_eq!(d, forty_two, "face {} vertex {} must dot to exact 42", fi, v);
                    exact_42 += 1;
                } else {
                    assert_eq!(
                        d.sub(&forty_two).sign_real_exact(),
                        -1,
                        "convexity violation: vertex {} dots >= 42 with face {}",
                        v,
                        fi
                    );
                    strict_interior += 1;
                }
            }
        }
        (exact_42, strict_interior)
    }

    pub fn degree_distribution(&self) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let mut deg = vec![0usize; self.vertices.len()];
        for &(u, v) in &self.edges {
            deg[u] += 1;
            deg[v] += 1;
        }
        (deg[0..6].to_vec(), deg[6..14].to_vec(), deg[14..26].to_vec())
    }

    /// Bijectively map canonical `Q37_poles.json` 26 poles (378..=403) onto the 26 Disdyakis vertices
    /// by exact sign direction (`pos_3d` signs in {-1, 0, +1}^3). Returns map `pole_id -> dd_vertex_idx`.
    pub fn map_canonical_q37_poles(&self, poles: &[PoleMeta]) -> BTreeMap<usize, usize> {
        let mut by_dir: BTreeMap<[i8; 3], usize> = BTreeMap::new();
        for v in &self.vertices {
            by_dir.insert(v.sign_dir, v.index);
        }
        let mut out = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for pm in poles {
            let dir = [
                pm.pos_3d[0].signum() as i8,
                pm.pos_3d[1].signum() as i8,
                pm.pos_3d[2].signum() as i8,
            ];
            let dd_idx = *by_dir
                .get(&dir)
                .unwrap_or_else(|| panic!("Q37 pole {} pos {:?} dir {:?} not in DD", pm.id, pm.pos_3d, dir));
            assert!(seen.insert(dd_idx), "duplicate DD vertex {} for Q37 pole {}", dd_idx, pm.id);
            out.insert(pm.id, dd_idx);
        }
        assert_eq!(out.len(), 26);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disdyakis_polar42_true_48_face_manifold() {
        let dd = DisdyakisShell::build_polar_42();
        assert_eq!(dd.vertices.len(), 26);
        assert_eq!(dd.edges.len(), 72);
        assert_eq!(dd.faces.len(), 48, "must enumerate exactly 48 real triangular faces!");
        assert_eq!(dd.euler_characteristic(), 2);
        assert!(dd.verify_closed_manifold(), "every edge must lie in exactly 2 faces!");

        let (ax, cu, rh) = dd.degree_distribution();
        assert!(ax.iter().all(|&d| d == 8));
        assert!(cu.iter().all(|&d| d == 6));
        assert!(rh.iter().all(|&d| d == 4));

        // 48 * 3 = 144 exact polar-42 incidences AND 48 * 23 = 1,104 strict convexity inequalities!
        let (n42, n_int) = dd.verify_polar_42_and_convexity();
        assert_eq!(n42, 144);
        assert_eq!(n_int, 48 * 23);
    }
}
