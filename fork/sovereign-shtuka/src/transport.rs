//! Exact semilinear fiber transport over the 586-node G_Dual
//! Fiber = [R; 4], transport operators: P, U, L, Dehn, sigma

use crate::zfractional4::R;
use crate::gdual_586::{GraphGDual586, DualEdgeKind, DT_START, Q29_CORTEX, G3_TOTAL};
use std::array::from_fn;

pub type Fiber = [R; 4];

pub fn fiber_zero() -> Fiber {
    from_fn(|_| R::zero())
}

pub fn fiber_one(idx: usize) -> Fiber {
    from_fn(|i| if i == idx { R::one() } else { R::zero() })
}

pub fn fiber_add(a: &Fiber, b: &Fiber) -> Fiber {
    from_fn(|i| a[i].add(&b[i]))
}

pub fn fiber_sigma(x: &Fiber) -> Fiber {
    from_fn(|i| x[i].sigma())
}

/// Signed symplectic permutation P(x0,x1,x2,x3) = (x0, x3, x2, -x1)
pub fn apply_p(x: &Fiber) -> Fiber {
    [x[0].clone(), x[3].clone(), x[2].clone(), x[1].neg()]
}

/// Inverse P^-1(y0,y1,y2,y3) = (y0, -y3, y2, y1)
pub fn apply_p_inv(x: &Fiber) -> Fiber {
    [x[0].clone(), x[3].neg(), x[2].clone(), x[1].clone()]
}

/// Core unimodular diagonal scaling U = diag(a, b, b, a)
/// a = phi^8 = 13 + 21*phi, b = phi^-8 = 34 - 21*phi
pub fn apply_u(x: &Fiber, inv: bool) -> Fiber {
    let a = R::new(13, 21, 0, 0);  // core = phi^8
    let b = R::new(34, -21, 0, 0); // core_inv = phi^-8
    let (r0, r1) = if inv { (&b, &a) } else { (&a, &b) };
    [x[0].mul(r0), x[1].mul(r1), x[2].mul(r1), x[3].mul(r0)]
}

/// Forward symplectic shear L(sgn * Omega_fwd)
/// Omega_fwd = [[13+21*phi, q], [q, 34-21*phi]] where q = (phi-1)*sqrt(2)
pub fn apply_l_fwd(x: &Fiber, sgn: i64) -> Fiber {
    let a = R::new(13, 21, 0, 0);
    let b = R::new(34, -21, 0, 0);
    let q = R::new(0, 0, -1, 1); // (phi-1)*sqrt(2)
    let dx0 = a.mul(&x[2]).add(&q.mul(&x[3])).mul(&R::new(sgn, 0, 0, 0));
    let dx1 = q.mul(&x[2]).add(&b.mul(&x[3])).mul(&R::new(sgn, 0, 0, 0));
    [x[0].add(&dx0), x[1].add(&dx1), x[2].clone(), x[3].clone()]
}

/// Exact symplectic transvection T(v) = I_4 + sgn * v * (v^T J)
/// J = [[0, I_2], [-I_2, 0]]
pub fn apply_dehn(x: &Fiber, v: [i64; 4], sgn: i64) -> Fiber {
    let dot = x[0].mul(&R::new(-v[2], 0, 0, 0))
        .add(&x[1].mul(&R::new(-v[3], 0, 0, 0)))
        .add(&x[2].mul(&R::new(v[0], 0, 0, 0)))
        .add(&x[3].mul(&R::new(v[1], 0, 0, 0)));
    from_fn(|i| x[i].add(&dot.mul(&R::new(sgn * v[i], 0, 0, 0))))
}

/// Transport a fiber across one edge of the G_Dual
pub fn transport_dual_edge(
    g: &GraphGDual586,
    u: usize,
    v: usize,
    x: &Fiber,
) -> (Fiber, i64) {
    let forward = u < v;
    let kind = g.adj[u].iter()
        .find(|&&(n, _)| n == v)
        .map(|&(_, k)| k)
        .expect("missing G_Dual edge");

    match kind {
        DualEdgeKind::Unit | DualEdgeKind::OuterGrd => {
            if forward {
                (apply_u(&fiber_sigma(x), false), 7)
            } else {
                (fiber_sigma(&apply_u(x, true)), -7)
            }
        }
        DualEdgeKind::Short => {
            if forward {
                (apply_u(x, false), 14)
            } else {
                (apply_u(x, true), -14)
            }
        }
        DualEdgeKind::Bridge | DualEdgeKind::Trial | DualEdgeKind::DualBridge => {
            let u_is_pole = g.is_monopole(u);
            let v_is_pole = g.is_monopole(v);
            assert!(u_is_pole ^ v_is_pole, "bridge must connect cortex <-> monopole");
            if v_is_pole {
                let pm = &g.poles_88[&v];
                let y = apply_p(&fiber_sigma(x));
                let y = apply_l_fwd(&y, 1);
                (apply_dehn(&y, pm.winding, 1), pm.shift)
            } else {
                let pm = &g.poles_88[&u];
                let y = apply_dehn(x, pm.winding, -1);
                let y = apply_l_fwd(&y, -1);
                (fiber_sigma(&apply_p_inv(&y)), -pm.shift)
            }
        }
        DualEdgeKind::Corridor | DualEdgeKind::DualGdt => {
            let (lo, hi) = if forward { (u, v) } else { (v, u) };
            let pa = &g.poles_88[&lo];
            let pb = &g.poles_88[&hi];
            let dtheta = (pb.shift - pa.shift).rem_euclid(42);
            if forward {
                let y = apply_dehn(x, pa.winding, -1);
                let y = apply_l_fwd(&y, -1);
                (apply_dehn(&y, pb.winding, 1), dtheta)
            } else {
                let y = apply_dehn(x, pb.winding, -1);
                let y = apply_l_fwd(&y, 1);
                (apply_dehn(&y, pa.winding, 1), -dtheta)
            }
        }
    }
}

/// Transport a fiber along a path of nodes
pub fn transport_path(
    g: &GraphGDual586,
    path: &[usize],
    start: &Fiber,
) -> (Fiber, i64) {
    let mut cur = start.clone();
    let mut theta: i64 = 0;
    for w in path.windows(2) {
        let (next, dt) = transport_dual_edge(g, w[0], w[1], &cur);
        cur = next;
        theta = (theta + dt).rem_euclid(42);
    }
    (cur, theta)
}

/// Verify all 6,220 directed round-trips are bit-exact
pub fn verify_all_roundtrips(g: &GraphGDual586, probe: &Fiber) -> usize {
    let mut rt = 0usize;
    for &(u, v, _) in &g.edges {
        let (y1, d1) = transport_dual_edge(g, u, v, probe);
        let (z1, d2) = transport_dual_edge(g, v, u, &y1);
        assert_eq!(&z1, probe, "fwd->rev failed on {}->{}", u, v);
        assert_eq!(d1 + d2, 0);
        let (y2, d3) = transport_dual_edge(g, v, u, probe);
        let (z2, d4) = transport_dual_edge(g, u, v, &y2);
        assert_eq!(&z2, probe, "rev->fwd failed on {}->{}", v, u);
        assert_eq!(d3 + d4, 0);
        rt += 2;
    }
    rt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_probe() -> Fiber {
        [
            R::new(1, 1, 0, 0),
            R::new(0, 0, 1, 0),
            R::new(2, -1, 1, 1),
            R::new(-1, 2, -1, 1),
        ]
    }

    fn load_graph() -> GraphGDual586 {
        let tsv = include_str!("../data/gdual_586_edges_sorted.tsv");
        let mut g = GraphGDual586::from_edge_tsv(tsv);
        // Populate poles_88 with DD poles from the Q37 data
        // For the TSV-only loader, we need to add pole metadata manually
        // DD poles (378-403): use standard octahedral assignment
        let dd_primes = [2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3];
        let dd_windings: [[i64;4]; 26] = [
            [1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1],
            [1,1,0,0],[1,0,1,0],[1,0,0,1],[0,1,1,0],
            [0,1,0,1],[0,0,1,1],[1,1,1,0],[1,1,0,1],
            [1,0,1,1],[0,1,1,1],[1,1,1,1],[1,-1,0,0],
            [1,0,-1,0],[1,0,0,-1],[0,1,-1,0],[0,1,0,-1],
            [0,0,1,-1],[1,1,-1,0],[1,-1,1,0],[1,-1,0,1],
            [0,1,1,-1],[0,1,-1,1],
        ];
        for i in 0..26 {
            let id = Q29_CORTEX + i;
            let shift = ((7 * i + 3) % 42) as i64;
            g.poles_88.insert(id, crate::gdual_586::DualPoleMeta {
                id,
                face_size: 0,
                prime: dd_primes[i],
                shift,
                winding: dd_windings[i],
                zphi_centroid: None,
            });
        }
        // DT poles (524-585): use face-size based assignment
        let face_sizes = [
            10,10,10,10,10,10,10,10,10,10,10,10, // 12 decagons
            6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6, // 20 hexagons
            4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4, // 30 squares
        ];
        let (mut n_sq, mut n_hex, mut n_dec) = (0usize, 0usize, 0usize);
        for fi in 0..62 {
            let pid = 524 + fi;
            let (prime, shift, winding) = match face_sizes[fi] {
                10 => {
                    let k = n_dec;
                    n_dec += 1;
                    (5i64, ((6 * k + 1) % 42) as i64, [1i64, 0, 1, -1])
                }
                6 => {
                    let k = n_hex;
                    n_hex += 1;
                    (3i64, ((14 * (k % 3) + 7) % 42) as i64, [1i64, -1, 0, 1])
                }
                4 => {
                    let k = n_sq;
                    n_sq += 1;
                    (2i64, ((21 * (k % 2) + 3) % 42) as i64, [0i64, 1, -1, 1])
                }
                _ => unreachable!(),
            };
            g.poles_88.insert(pid, crate::gdual_586::DualPoleMeta {
                id: pid,
                face_size: face_sizes[fi],
                prime,
                shift,
                winding,
                zphi_centroid: None,
            });
        }
        g
    }

    #[test]
    fn test_p_involution() {
        let x = make_probe();
        let px = apply_p(&x);
        let ppx = apply_p_inv(&px);
        assert_eq!(ppx, x);
    }

    #[test]
    fn test_u_involution() {
        let x = make_probe();
        let ux = apply_u(&x, false);
        let uux = apply_u(&ux, true);
        assert_eq!(uux, x);
    }

    #[test]
    fn test_sigma_involution() {
        let x = make_probe();
        let sx = fiber_sigma(&x);
        let ssx = fiber_sigma(&sx);
        assert_eq!(ssx, x);
    }

    #[test]
    fn test_l_fwd_inverse() {
        let x = make_probe();
        let lx = apply_l_fwd(&x, 1);
        let llx = apply_l_fwd(&lx, -1);
        assert_eq!(llx, x);
    }

    #[test]
    fn test_dehn_inverse() {
        let x = make_probe();
        let v = [1i64, 0, 1, -1];
        let tx = apply_dehn(&x, v, 1);
        let ttx = apply_dehn(&tx, v, -1);
        assert_eq!(ttx, x);
    }

    #[test]
    fn test_transport_unit_roundtrip() {
        let g = load_graph();
        let probe = make_probe();
        let unit_edge = g.edges.iter().find(|&&(_, _, k)| k == DualEdgeKind::Unit).unwrap();
        let (y, d1) = transport_dual_edge(&g, unit_edge.0, unit_edge.1, &probe);
        let (z, d2) = transport_dual_edge(&g, unit_edge.1, unit_edge.0, &y);
        assert_eq!(z, probe);
        assert_eq!(d1 + d2, 0);
    }

    #[test]
    fn test_transport_short_roundtrip() {
        let g = load_graph();
        let probe = make_probe();
        let short_edge = g.edges.iter().find(|&&(_, _, k)| k == DualEdgeKind::Short).unwrap();
        let (y, d1) = transport_dual_edge(&g, short_edge.0, short_edge.1, &probe);
        let (z, d2) = transport_dual_edge(&g, short_edge.1, short_edge.0, &y);
        assert_eq!(z, probe);
        assert_eq!(d1 + d2, 0);
    }

    #[test]
    fn test_transport_outer_grd_roundtrip() {
        let g = load_graph();
        let probe = make_probe();
        let grd_edge = g.edges.iter().find(|&&(_, _, k)| k == DualEdgeKind::OuterGrd).unwrap();
        let (y, d1) = transport_dual_edge(&g, grd_edge.0, grd_edge.1, &probe);
        let (z, d2) = transport_dual_edge(&g, grd_edge.1, grd_edge.0, &y);
        assert_eq!(z, probe);
        assert_eq!(d1 + d2, 0);
    }

    #[test]
    fn test_transport_dual_gdt_roundtrip() {
        let g = load_graph();
        let probe = make_probe();
        let dt_edge = g.edges.iter().find(|&&(_, _, k)| k == DualEdgeKind::DualGdt).unwrap();
        let (y, d1) = transport_dual_edge(&g, dt_edge.0, dt_edge.1, &probe);
        let (z, d2) = transport_dual_edge(&g, dt_edge.1, dt_edge.0, &y);
        assert_eq!(z, probe);
        assert_eq!(d1 + d2, 0);
    }

    #[test]
    fn test_88_monopole_spd() {
        let g = load_graph();
        let ok = g.verify_monopole_spd();
        assert_eq!(ok, 88);
    }
}
