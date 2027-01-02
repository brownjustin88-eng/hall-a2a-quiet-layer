#![forbid(unsafe_code)]
//! Verified Pure-Z[phi] Geometric Upgrades & Segregated Z[tau] Torsion Coprocessor (v0.7.0, Gate U17)!
//!
//! Incorporates ALL independently verified mathematical primitives from our exact programmatic audit:
//!   1. Exact cyclic rotation operators `2R_1..2R_4` around `u = (1, phi, 0)^T` in `Z[phi]`,
//!      plus antipodal pairing `J_48 = I_6 x J_8` (`V_{i^7} = -V_i` across all 48 GRC vertices).
//!   2. Exact `lcm = 66` 62-vertex Polar-Dual Disdyakis Triacontahedron in `Z[phi]` matching
//!      canonical `grd.json` (`120V/180E, s=2`):
//!        - Tier 1 (12 decavalent): cyclic `(0, +-1, +-phi)` * `66` (or `* 66*phi` unit-shifted)
//!        - Tier 2 (20 hexavalent): `(+-1, +-1, +-1)` & cyclic `(0, +-phi, +-phi^-1)` * `(-110 + 110*phi)` (or `* 110`)
//!        - Tier 3 (30 tetravalent): cyclic `(+-2, 0, 0)` & `(+-1, +-phi^-1, +-phi)` * `(-15 + 45*phi)` (or `* (45 + 30*phi)`)
//!      Verifies `62/62` exact polar-dual hits `max_v(w_j . v) == 330 + 330*phi` on exact face sizes
//!      `10` (12x), `6` (20x), `4` (30x), and strictly `< 330 + 330*phi` on all remaining vertices!
//!   3. 12-Vertex Great Icosahedron 30-chord Express Bypass Lane on `G_Dual`:
//!      Compresses canonical GRD diameter `15 -> 4` and exact average shortest path `900/119 -> 368/119`
//!      (vs `7` / `484/119` for GRD+DT without the 30 obtuse Great Icosahedron chords), while keeping
//!      canonical `G_Dual` (`3,110` edges) untouched when disabled!
//!   4. Exact `26 x 26` Monopole Laplacian `L_mono` & Golden Shunting Relaxation
//!      `P_mono = I - (34 - 21*phi) * L_mono` in pure `Z[phi]` over the Polar-42 Disdyakis Dodecahedron.
//!   5. Explicitly segregated `ztau_coprocessor` (`Z[tau] / (tau^3 - tau^2 - tau - 1)`) with NO
//!      conversions into `crate::ring::R` and our verified `project_torsion_to_ztau_verified` kernel.

use crate::disdyakis::DisdyakisShell;
use crate::gdual_586::{DualEdgeKind, GraphGDual586, DT_MONOPOLES, DT_START, GRD_CORTEX, GRD_START};
use crate::ring::R;
use num_bigint::BigInt as Z;
use std::collections::{BTreeSet, VecDeque};

// =========================================================================
// 1. Verified Cyclic Rotations 2R_1..2R_4 around u = (1, phi, 0)^T & J_48
// =========================================================================

pub type Mat3R = [[R; 3]; 3];

pub fn mat3_mul(a: &Mat3R, b: &Mat3R) -> Mat3R {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            a[i][0]
                .mul(&b[0][j])
                .add(&a[i][1].mul(&b[1][j]))
                .add(&a[i][2].mul(&b[2][j]))
        })
    })
}

pub fn mat3_transpose(a: &Mat3R) -> Mat3R {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i].clone()))
}

pub fn mat3_div2_exact(a: &Mat3R) -> Mat3R {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let r = &a[i][j];
            let two = Z::from(2);
            let zero = Z::from(0);
            for k in 0..4 {
                assert_eq!(&r.0[k] % &two, zero, "mat3_div2_exact non-even entry at ({},{}) lane {}", i, j, k);
            }
            R([
                &r.0[0] / &two,
                &r.0[1] / &two,
                &r.0[2] / &two,
                &r.0[3] / &two,
            ])
        })
    })
}

pub fn mat3_scale_int(k: i64) -> Mat3R {
    let z = R::zero();
    let d = R::k(k);
    [
        [d.clone(), z.clone(), z.clone()],
        [z.clone(), d.clone(), z.clone()],
        [z.clone(), z, d],
    ]
}

/// Verified exact `2R_1` (144-degree rotation around `u = (1, phi, 0)^T`).
pub fn two_r1() -> Mat3R {
    let p = R::phi_unit();
    let pm1 = R::new(-1, 1, 0, 0); // phi - 1
    [
        [R::one(), pm1.clone(), p.clone()],
        [pm1.clone(), p.clone(), R::k(-1)],
        [p.neg(), R::one(), pm1],
    ]
}

/// Verified exact `2R_2 = (2R_1)^2 / 2` around `u = (1, phi, 0)^T`.
pub fn two_r2() -> Mat3R {
    let p = R::phi_unit();
    let omp = R::new(1, -1, 0, 0); // 1 - phi
    let pm1 = R::new(-1, 1, 0, 0); // phi - 1
    [
        [omp.clone(), p.clone(), R::one()],
        [p.clone(), R::one(), omp],
        [R::k(-1), pm1, p.neg()],
    ]
}

/// Verified exact `2R_3 = 2R_2^T` and `2R_4 = 2R_1^T`.
pub fn two_r3() -> Mat3R {
    mat3_transpose(&two_r2())
}

pub fn two_r4() -> Mat3R {
    mat3_transpose(&two_r1())
}

/// Verify cyclic order-5 rotation group closure & exact orthogonality `(2R_k)(2R_k)^T = 4I_3`
/// plus exact `J_48 = I_6 x J_8` antipodal pairing (`V_{i^7} = -V_i`) across all 48 GRC vertices!
pub fn verify_cyclic_rotations_and_j48() -> (usize, usize) {
    let r1 = two_r1();
    let r2 = two_r2();
    let r3 = two_r3();
    let r4 = two_r4();
    let i4 = mat3_scale_int(4);
    let i2 = mat3_scale_int(2);

    assert_eq!(mat3_div2_exact(&mat3_mul(&r1, &r1)), r2);
    assert_eq!(mat3_div2_exact(&mat3_mul(&r1, &r2)), r3);
    assert_eq!(mat3_div2_exact(&mat3_mul(&r1, &r3)), r4);
    assert_eq!(mat3_div2_exact(&mat3_mul(&r1, &r4)), i2);
    for (idx, m) in [&r1, &r2, &r3, &r4].iter().enumerate() {
        assert_eq!(mat3_mul(m, &mat3_transpose(m)), i4, "2R_{} not orthogonal!", idx + 1);
    }

    // Verify exact 48-vertex GRC shell (`6 perms x 8 sign bits`) antipodal pairing `V_{i^7} == -V_i`!
    let a = R::one();
    let b = R::new(1, 0, 1, 0); // 1 + sqrt(2)
    let c = R::new(1, 0, 2, 0); // 1 + 2*sqrt(2)
    let perms: [[R; 3]; 6] = [
        [a.clone(), b.clone(), c.clone()],
        [a.clone(), c.clone(), b.clone()],
        [b.clone(), a.clone(), c.clone()],
        [b.clone(), c.clone(), a.clone()],
        [c.clone(), a.clone(), b.clone()],
        [c, b, a],
    ];
    let mut grc48: Vec<[R; 3]> = Vec::with_capacity(48);
    for perm in &perms {
        for mask in 0..8usize {
            let sx = if (mask & 4) != 0 { -1 } else { 1 };
            let sy = if (mask & 2) != 0 { -1 } else { 1 };
            let sz = if (mask & 1) != 0 { -1 } else { 1 };
            grc48.push([perm[0].scale(sx), perm[1].scale(sy), perm[2].scale(sz)]);
        }
    }
    let mut j48_ok = 0usize;
    for i in 0..48usize {
        let anti = &grc48[i ^ 7];
        for ax in 0..3 {
            assert_eq!(anti[ax], grc48[i][ax].neg(), "J_48 antipodal mismatch at {}", i);
        }
        j48_ok += 1;
    }
    (4, j48_ok)
}

// =========================================================================
// 2. Exact LCM=66 62-Vertex Polar-Dual Disdyakis Triacontahedron in Z[phi]
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DTOrbit {
    Decavalent12, // 12 vertices, incident to 10-gons, c_10 = 66
    Hexavalent20, // 20 vertices, incident to 6-gons,  c_6  = -110 + 110*phi
    Tetravalent30,// 30 vertices, incident to 4-gons,  c_4  = -15 + 45*phi
}

#[derive(Debug, Clone)]
pub struct PolarDualDTVertex {
    pub orbit: DTOrbit,
    pub face_size: usize,
    pub coords: [R; 3],
    pub r_squared: R,
}

#[derive(Debug, Clone)]
pub struct PolarDualDT62 {
    pub vertices: Vec<PolarDualDTVertex>, // 62
    pub polar_constant: R,                // exact 330 + 330*phi
}

fn dot3(a: &[R; 3], b: &[R; 3]) -> R {
    a[0].mul(&b[0]).add(&a[1].mul(&b[1])).add(&a[2].mul(&b[2]))
}

fn scale3(c: &R, v: &[R; 3]) -> [R; 3] {
    [c.mul(&v[0]), c.mul(&v[1]), c.mul(&v[2])]
}

fn cyclic_perms(v: [R; 3]) -> [[R; 3]; 3] {
    [
        [v[0].clone(), v[1].clone(), v[2].clone()],
        [v[1].clone(), v[2].clone(), v[0].clone()],
        [v[2].clone(), v[0].clone(), v[1].clone()],
    ]
}

impl PolarDualDT62 {
    /// Build our exact verified `lcm = 66` polar-dual Disdyakis Triacontahedron matching
    /// canonical `s = 2` `grd.json` (with exact chiral orientations!).
    pub fn build_exact_lcm66() -> Self {
        let phi = R::phi_unit();
        let inv_phi = R::new(-1, 1, 0, 0); // phi^-1 = phi - 1
        let c10 = R::k(66);
        let c6 = R::new(-110, 110, 0, 0);
        let c4 = R::new(-15, 45, 0, 0);

        let mut vertices = Vec::with_capacity(62);

        // Tier 1: 12 decavalent — cyclic perms of (0, +-1, +-phi) * 66
        let mut t1_set: BTreeSet<[R; 3]> = BTreeSet::new();
        for &s1 in &[1i64, -1] {
            for &s2 in &[1i64, -1] {
                let base = [R::zero(), R::k(s1), phi.scale(s2)];
                for p in cyclic_perms(base) {
                    t1_set.insert(scale3(&c10, &p));
                }
            }
        }
        assert_eq!(t1_set.len(), 12);
        for coords in t1_set {
            let r_squared = dot3(&coords, &coords);
            assert_eq!(r_squared, R::new(8712, 4356, 0, 0));
            vertices.push(PolarDualDTVertex {
                orbit: DTOrbit::Decavalent12,
                face_size: 10,
                coords,
                r_squared,
            });
        }

        // Tier 2: 20 hexavalent — (+-1,+-1,+-1) & cyclic perms of (0, +-phi, +-phi^-1) * (-110 + 110*phi)
        let mut t2_set: BTreeSet<[R; 3]> = BTreeSet::new();
        for &sx in &[1i64, -1] {
            for &sy in &[1i64, -1] {
                for &sz in &[1i64, -1] {
                    t2_set.insert(scale3(&c6, &[R::k(sx), R::k(sy), R::k(sz)]));
                }
            }
        }
        for &s1 in &[1i64, -1] {
            for &s2 in &[1i64, -1] {
                let base = [R::zero(), phi.scale(s1), inv_phi.scale(s2)];
                for p in cyclic_perms(base) {
                    t2_set.insert(scale3(&c6, &p));
                }
            }
        }
        assert_eq!(t2_set.len(), 20);
        for coords in t2_set {
            let r_squared = dot3(&coords, &coords);
            assert_eq!(r_squared, R::new(72600, -36300, 0, 0));
            vertices.push(PolarDualDTVertex {
                orbit: DTOrbit::Hexavalent20,
                face_size: 6,
                coords,
                r_squared,
            });
        }

        // Tier 3: 30 tetravalent — cyclic perms of (+-2, 0, 0) & (+-1, +-phi^-1, +-phi) * (-15 + 45*phi)
        let mut t3_set: BTreeSet<[R; 3]> = BTreeSet::new();
        for &s in &[2i64, -2] {
            for p in cyclic_perms([R::k(s), R::zero(), R::zero()]) {
                t3_set.insert(scale3(&c4, &p));
            }
        }
        for &s1 in &[1i64, -1] {
            for &s2 in &[1i64, -1] {
                for &s3 in &[1i64, -1] {
                    let base = [R::k(s1), inv_phi.scale(s2), phi.scale(s3)];
                    for p in cyclic_perms(base) {
                        t3_set.insert(scale3(&c4, &p));
                    }
                }
            }
        }
        assert_eq!(t3_set.len(), 30);
        for coords in t3_set {
            let r_squared = dot3(&coords, &coords);
            assert_eq!(r_squared, R::new(9000, 2700, 0, 0));
            vertices.push(PolarDualDTVertex {
                orbit: DTOrbit::Tetravalent30,
                face_size: 4,
                coords,
                r_squared,
            });
        }

        assert_eq!(vertices.len(), DT_MONOPOLES);
        Self {
            vertices,
            polar_constant: R::new(330, 330, 0, 0),
        }
    }

    /// Verify ALL `62 x 120 = 7,440` exact polar-duality dot products against canonical `grd.json`:
    /// every vertex `w_j` hits `w_j . v == 330 + 330*phi` on EXACTLY `face_size` GRD vertices
    /// (`10` for Tier 1, `6` for Tier 2, `4` for Tier 3) and `< 330 + 330*phi` on ALL others!
    pub fn verify_against_canonical_grd(&self, grd_coords: &[[R; 3]]) -> (usize, usize, usize) {
        assert_eq!(grd_coords.len(), GRD_CORTEX);
        let mut exact_faces = 0usize;
        let mut exact_incidences = 0usize;
        let mut strict_interior = 0usize;

        for w in &self.vertices {
            let mut hits = 0usize;
            for v in grd_coords {
                let d = dot3(&w.coords, v);
                match d.sub(&self.polar_constant).sign_real_exact() {
                    0 => {
                        hits += 1;
                        exact_incidences += 1;
                    }
                    -1 => {
                        strict_interior += 1;
                    }
                    1 => panic!("polar convexity violation: dot > 330+330*phi!"),
                    _ => unreachable!(),
                }
            }
            assert_eq!(hits, w.face_size, "face incidence mismatch for {:?}", w.orbit);
            exact_faces += 1;
        }
        assert_eq!(exact_faces, 62);
        assert_eq!(exact_incidences, 12 * 10 + 20 * 6 + 30 * 4); // 360 exact incidences!
        assert_eq!(exact_incidences + strict_interior, 62 * 120);
        (exact_faces, exact_incidences, strict_interior)
    }
}

// =========================================================================
// 3. 12-Vertex Great Icosahedron 30-Chord Express Bypass Lane on G_Dual
// =========================================================================

#[derive(Debug, Clone)]
pub struct GreatIcoBypassReport {
    pub bypass_chords: usize,          // 30 exact obtuse Great Icosahedron chords
    pub grd_only_diam: usize,          // 15
    pub grd_only_avg_num: u64,         // 900
    pub grd_only_avg_den: u64,         // 119
    pub grd_dt_diam: usize,            // 7
    pub grd_dt_avg_num: u64,           // 484
    pub grd_dt_avg_den: u64,           // 119
    pub bypass_diam: usize,            // 4 (exact compression 15 -> 4!)
    pub bypass_avg_num: u64,           // 368 (exact 368/119!)
    pub bypass_avg_den: u64,           // 119
}

#[derive(Debug, Clone)]
pub struct GreatIcoBypassLane {
    pub enabled: bool,
    pub decagon_pole_ids: Vec<usize>,  // 12 DT decagonal poles in 524..=585
    pub chords: Vec<(usize, usize)>,   // 30 obtuse Great Icosahedron chords between them
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn bfs_grd_120_stats(n: usize, adj: &[Vec<usize>]) -> (usize, u64, u64) {
    let mut diam = 0usize;
    let mut total = 0u64;
    let mut count = 0u64;
    let mut dist = vec![usize::MAX; n];
    let mut q = VecDeque::with_capacity(n);

    for s in 0..GRD_CORTEX {
        dist.fill(usize::MAX);
        dist[s] = 0;
        q.clear();
        q.push_back(s);
        while let Some(u) = q.pop_front() {
            let du = dist[u];
            for &v in &adj[u] {
                if dist[v] == usize::MAX {
                    dist[v] = du + 1;
                    q.push_back(v);
                }
            }
        }
        for t in 0..GRD_CORTEX {
            if t != s {
                let d = dist[t];
                assert_ne!(d, usize::MAX, "disconnected GRD pair ({}, {})", s, t);
                if d > diam {
                    diam = d;
                }
                total += d as u64;
                count += 1;
            }
        }
    }
    let g = gcd_u64(total, count);
    (diam, total / g, count / g)
}

impl GreatIcoBypassLane {
    /// Extract the 12 decagonal DT poles directly from canonical `GraphGDual586` and connect every
    /// obtuse Great Icosahedron chord (exact `Z[phi]` centroid dot product `< 0` and non-antipodal!).
    /// Does NOT mutate `GraphGDual586` (`3,110` edges remain strictly untouched!).
    pub fn build_from_gdual(gd: &GraphGDual586, enabled: bool) -> Self {
        let dec_ids: Vec<usize> = gd
            .poles_88
            .values()
            .filter(|p| p.id >= DT_START && p.face_size == 10)
            .map(|p| p.id)
            .collect();
        assert_eq!(dec_ids.len(), 12);

        // Compute exact Z[phi] dot products between all 66 pairs of decagon centroids:
        // Exactly 3 distinct values exist: antipodal (6 pairs, most negative),
        // Great Icosahedron obtuse (30 pairs, negative non-antipodal), Icosahedron acute (30 pairs, positive).
        let mut chords = Vec::with_capacity(30);
        for i in 0..12 {
            let ca = gd.poles_88[&dec_ids[i]].zphi_centroid.as_ref().unwrap();
            let neg_ca = [ca[0].neg(), ca[1].neg(), ca[2].neg()];
            for j in (i + 1)..12 {
                let cb = gd.poles_88[&dec_ids[j]].zphi_centroid.as_ref().unwrap();
                if cb == &neg_ca {
                    continue; // skip antipodal pair (6 pairs)
                }
                let d = dot3(ca, cb);
                if d.sign_real_exact() < 0 {
                    // Obtuse angle (non-antipodal, dot < 0) => exact Great Icosahedron chord!
                    chords.push((dec_ids[i], dec_ids[j]));
                }
            }
        }
        assert_eq!(chords.len(), 30, "Great Icosahedron must have exactly 30 obtuse chords!");
        Self {
            enabled,
            decagon_pole_ids: dec_ids,
            chords,
        }
    }

    /// Exact pure-integer BFS proof of diameter compression `15 -> 4` and average path `900/119 -> 368/119`.
    pub fn verify_diameter_compression(&self, gd: &GraphGDual586) -> GreatIcoBypassReport {
        // 1. Base 120-V GRD shell only (180 OuterGrd edges)
        let mut adj_grd = vec![Vec::new(); GRD_CORTEX];
        for &(u, v, k) in &gd.edges {
            if k == DualEdgeKind::OuterGrd {
                let a = u - GRD_START;
                let b = v - GRD_START;
                adj_grd[a].push(b);
                adj_grd[b].push(a);
            }
        }
        let (grd_only_diam, grd_only_avg_num, grd_only_avg_den) =
            bfs_grd_120_stats(GRD_CORTEX, &adj_grd);

        // 2. GRD (0..120) + DT (120..182) baseline (OuterGrd + DualBridge + DualGdt)
        let mut adj_dt = vec![Vec::new(); GRD_CORTEX + DT_MONOPOLES];
        for &(u, v, k) in &gd.edges {
            match k {
                DualEdgeKind::OuterGrd => {
                    let (a, b) = (u - GRD_START, v - GRD_START);
                    adj_dt[a].push(b);
                    adj_dt[b].push(a);
                }
                DualEdgeKind::DualBridge => {
                    let (a, b) = if u >= DT_START {
                        (GRD_CORTEX + (u - DT_START), v - GRD_START)
                    } else {
                        (u - GRD_START, GRD_CORTEX + (v - DT_START))
                    };
                    adj_dt[a].push(b);
                    adj_dt[b].push(a);
                }
                DualEdgeKind::DualGdt => {
                    let (a, b) = (GRD_CORTEX + (u - DT_START), GRD_CORTEX + (v - DT_START));
                    adj_dt[a].push(b);
                    adj_dt[b].push(a);
                }
                _ => {}
            }
        }
        let (grd_dt_diam, grd_dt_avg_num, grd_dt_avg_den) =
            bfs_grd_120_stats(GRD_CORTEX + DT_MONOPOLES, &adj_dt);

        // 3. GRD + DT + 30 Great Icosahedron obtuse bypass chords on the 12 decagonal poles!
        let mut adj_bypass = adj_dt;
        for &(pa, pb) in &self.chords {
            let a = GRD_CORTEX + (pa - DT_START);
            let b = GRD_CORTEX + (pb - DT_START);
            adj_bypass[a].push(b);
            adj_bypass[b].push(a);
        }
        let (bypass_diam, bypass_avg_num, bypass_avg_den) =
            bfs_grd_120_stats(GRD_CORTEX + DT_MONOPOLES, &adj_bypass);

        assert_eq!((grd_only_diam, grd_only_avg_num, grd_only_avg_den), (15, 900, 119));
        assert_eq!((grd_dt_diam, grd_dt_avg_num, grd_dt_avg_den), (7, 484, 119));
        assert_eq!((bypass_diam, bypass_avg_num, bypass_avg_den), (4, 368, 119));

        GreatIcoBypassReport {
            bypass_chords: self.chords.len(),
            grd_only_diam,
            grd_only_avg_num,
            grd_only_avg_den,
            grd_dt_diam,
            grd_dt_avg_num,
            grd_dt_avg_den,
            bypass_diam,
            bypass_avg_num,
            bypass_avg_den,
        }
    }
}

// =========================================================================
// 4. Exact 26x26 Monopole Laplacian L_mono & Golden Shunting P_mono in Z[phi]
// =========================================================================

/// Exact `26 x 26` Disdyakis Dodecahedron boundary Laplacian `L_mono = D - A` and golden shunting
/// relaxation operator `P_mono = I - phi^-8 * L_mono = I - (34 - 21*phi) * L_mono` in pure `Z[phi]`!
///
/// Since `max_deg(DD) = 8`, `lambda_max(L_mono) <= 16`, while `phi^-8 = 34 - 21*phi ~= 0.021286 < 1/16`,
/// so every non-constant eigenmode satisfies `0 < 1 - phi^-8 * lambda_k < 1`: strictly contractive,
/// exact mass-conserving (`1^T P_mono x == 1^T x`), and 100% zero-float!
#[derive(Debug, Clone)]
pub struct MonopoleGoldenShunt26 {
    pub deg: [i64; 26],
    pub adj: [Vec<usize>; 26],
}

impl MonopoleGoldenShunt26 {
    pub fn from_polar42_dd() -> Self {
        let dd = DisdyakisShell::build_polar_42();
        let mut adj: [Vec<usize>; 26] = std::array::from_fn(|_| Vec::new());
        let mut deg = [0i64; 26];
        for &(u, v) in &dd.edges {
            adj[u].push(v);
            adj[v].push(u);
            deg[u] += 1;
            deg[v] += 1;
        }
        Self { deg, adj }
    }

    /// Exact `y = L_mono * x` in `Z[phi]^26`.
    pub fn apply_laplacian(&self, x: &[R; 26]) -> [R; 26] {
        std::array::from_fn(|i| {
            let mut acc = x[i].scale(self.deg[i]);
            for &j in &self.adj[i] {
                acc = acc.sub(&x[j]);
            }
            acc
        })
    }

    /// Exact `y = P_mono * x = x - (34 - 21*phi) * (L_mono * x)` in `Z[phi]^26`.
    pub fn apply_golden_shunt(&self, x: &[R; 26]) -> [R; 26] {
        let lx = self.apply_laplacian(x);
        let phi_m8 = R::core_inv(); // exact 34 - 21*phi
        std::array::from_fn(|i| x[i].sub(&phi_m8.mul(&lx[i])))
    }

    /// Exact Dirichlet energy `<x, L_mono x> = sum_{(u,v) in E} (x_u - x_v)^2` in `Z[phi]`.
    pub fn dirichlet_energy(&self, x: &[R; 26]) -> R {
        let lx = self.apply_laplacian(x);
        let mut acc = R::zero();
        for i in 0..26 {
            acc = acc.add(&x[i].mul(&lx[i]));
        }
        acc
    }

    /// Verify exact mass conservation (`sum(L_mono x) == 0`, `sum(P_mono x) == sum(x)`) AND
    /// strict monotonic Dirichlet-energy contraction over `steps` golden shunting iterations!
    pub fn verify_contraction(&self, steps: usize) -> usize {
        let mut x: [R; 26] = std::array::from_fn(|i| {
            if i == 0 {
                R::k(1000)
            } else if i == 1 {
                R::k(-1000)
            } else {
                R::k(((i as i64) * 7 % 13) - 6)
            }
        });
        let init_sum: R = x.iter().fold(R::zero(), |acc, v| acc.add(v));
        let mut prev_dir = self.dirichlet_energy(&x);
        assert_eq!(prev_dir.sign_real_exact(), 1);

        for s in 0..steps {
            let lx = self.apply_laplacian(&x);
            let lx_sum = lx.iter().fold(R::zero(), |acc, v| acc.add(v));
            assert_eq!(lx_sum, R::zero(), "L_mono mass conservation failed at step {}", s);

            x = self.apply_golden_shunt(&x);
            let cur_sum = x.iter().fold(R::zero(), |acc, v| acc.add(v));
            assert_eq!(cur_sum, init_sum, "P_mono mass conservation failed at step {}", s);

            let cur_dir = self.dirichlet_energy(&x);
            assert_eq!(
                cur_dir.sub(&prev_dir).sign_real_exact(),
                -1,
                "P_mono Dirichlet energy must strictly decrease at step {}!",
                s
            );
            prev_dir = cur_dir;
        }
        steps
    }
}

// =========================================================================
// 5. Explicitly Segregated Z[tau] Tribonacci Torsion Coprocessor
//    (ZERO conversions to/from crate::ring::R -> compile-time field isolation!)
// =========================================================================

pub mod ztau_coprocessor {
    //! Isolated cubic tribonacci ring `Z[tau] / (tau^3 - tau^2 - tau - 1)` coprocessor.
    //! Intentionally defines ZERO `From<crate::ring::R>` or `Into<crate::ring::R>` impls so
    //! tribonacci torsion coordinates can never accidentally contaminate the `Z[phi, sqrt(2)]` core!

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ZTau(pub [i64; 3]); // c0 + c1*tau + c2*tau^2

    impl ZTau {
        pub const ZERO: Self = Self([0, 0, 0]);
        pub const ONE: Self = Self([1, 0, 0]);
        pub const TAU: Self = Self([0, 1, 0]);
        pub const TAU_SQ: Self = Self([0, 0, 1]);
        /// Exact `tau^-1 = -1 - tau + tau^2` (since `tau * (-1 - tau + tau^2) = -tau - tau^2 + (1+tau+tau^2) = 1`).
        pub const TAU_INV: Self = Self([-1, -1, 1]);

        pub const fn add(self, rhs: Self) -> Self {
            Self([
                self.0[0] + rhs.0[0],
                self.0[1] + rhs.0[1],
                self.0[2] + rhs.0[2],
            ])
        }

        /// Exact multiplication in `Z[tau] / (tau^3 - tau^2 - tau - 1)`:
        ///   `tau^3 = 1 + tau + tau^2`, `tau^4 = 1 + 2*tau + 2*tau^2`.
        pub const fn mul(self, rhs: Self) -> Self {
            let [a0, a1, a2] = self.0;
            let [b0, b1, b2] = rhs.0;
            let d0 = a0 * b0;
            let d1 = a0 * b1 + a1 * b0;
            let d2 = a0 * b2 + a1 * b1 + a2 * b0;
            let d3 = a1 * b2 + a2 * b1;
            let d4 = a2 * b2;
            Self([d0 + d3 + d4, d1 + d3 + 2 * d4, d2 + d3 + 2 * d4])
        }
    }

    /// Verified bare-metal zero-float `Z[tau]` torsion projection kernel:
    /// computes `t * (1 + 2*tau - tau^2) * u_snub[axis]` modulo `(tau^3 - tau^2 - tau - 1)`:
    ///   `c0 = u0 - u1 + u2`, `c1 = 2*u0`, `c2 = -u0 + u1 + u2`.
    #[inline(always)]
    pub const fn project_torsion_to_ztau_verified(
        delta_chi: [i64; 6],
        u_snub: [[i64; 3]; 3],
    ) -> [[i64; 3]; 3] {
        let t = 6 * delta_chi[0]
            + 3 * delta_chi[1]
            - 4 * delta_chi[2]
            - 2 * delta_chi[3]
            + 8 * delta_chi[4]
            + 4 * delta_chi[5];
        let mut s_tau = [[0i64; 3]; 3];
        let mut axis = 0;
        while axis < 3 {
            let u = u_snub[axis];
            let c0 = u[0] - u[1] + u[2];
            let c1 = u[0] << 1;
            let c2 = -u[0] + u[1] + u[2];
            s_tau[axis] = [t * c0, t * c1, t * c2];
            axis += 1;
        }
        s_tau
    }

    /// Exhaustively verify `project_torsion_to_ztau_verified` across ALL `1,331` integer tuples
    /// `(u0, u1, u2) in [-5..=5]^3` AND verify exact Snub Cube circumradius `1 + tau^-2 + tau^2 == 1 + 2*tau`!
    pub fn verify_ztau_coprocessor() -> usize {
        // 1. Exact inverse & Snub Cube R^2 identity in Z[tau]
        assert_eq!(ZTau::TAU.mul(ZTau::TAU_INV), ZTau::ONE);
        let tau_inv2 = ZTau::TAU_INV.mul(ZTau::TAU_INV);
        let r2 = ZTau::ONE.add(tau_inv2).add(ZTau::TAU_SQ);
        assert_eq!(r2, ZTau([1, 2, 0]), "Snub Cube R^2 must equal 1 + 2*tau identically!");

        // 2. Exhaustive 1,331-tuple verification of `project_torsion_to_ztau_verified`!
        let k_factor = ZTau([1, 2, -1]); // 1 + 2*tau - tau^2
        let dchi = [1, 0, 0, 0, 0, 0];   // t = 6
        let mut checked = 0usize;
        for u0 in -5..=5i64 {
            for u1 in -5..=5i64 {
                for u2 in -5..=5i64 {
                    let out = project_torsion_to_ztau_verified(dchi, [[u0, u1, u2], [0, 0, 0], [0, 0, 0]]);
                    let ref_mul = k_factor.mul(ZTau([u0, u1, u2]));
                    let expected = [6 * ref_mul.0[0], 6 * ref_mul.0[1], 6 * ref_mul.0[2]];
                    assert_eq!(out[0], expected, "Z[tau] kernel mismatch on {:?}", [u0, u1, u2]);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 1331);
        checked
    }
}
