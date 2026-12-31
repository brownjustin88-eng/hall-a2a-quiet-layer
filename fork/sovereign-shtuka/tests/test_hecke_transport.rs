//! Integration test: Hecke operators, transport energy, and membrane spectral properties
//! on the full 586-node G_Dual graph

use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::gdual_586::{GraphGDual586, DualEdgeKind, DualPoleMeta, DT_START};
use sovereign_shtuka::transport::{self, Fiber, fiber_zero};
use sovereign_shtuka::hecke::{apply_hecke_t5, apply_hecke_t47, fiber_energy, apply_polarized_h};
use sovereign_shtuka::membrane_88::Membrane88;
use std::collections::BTreeMap;
use num_bigint::BigInt as Z;

fn load_graph() -> GraphGDual586 {
    let tsv = std::fs::read_to_string(
        std::env::var("LOGOS_GDUAL_TSV").unwrap_or_else(|_| "data/gdual_586_edges_sorted.tsv".into()),
    ).expect("read gdual TSV");
    let mut g = GraphGDual586::from_edge_tsv(&tsv);
    let mut poles = BTreeMap::new();
    for i in 0..26 {
        let id = 378 + i;
        let prime = if i < 6 { 2 } else if i < 14 { 3 } else if i < 20 { 5 } else { 7 };
        poles.insert(id, DualPoleMeta {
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
        let pid = DT_START + fi;
        let (prime, shift, winding) = match fs {
            10 => { let k = n_dec; n_dec += 1; (5i64, ((6*k+1)%42) as i64, [1i64,0,1,-1]) }
            6 => { let k = n_hex; n_hex += 1; (3, ((14*(k%3)+7)%42) as i64, [1,-1,0,1]) }
            4 => { let k = n_sq; n_sq += 1; (2, ((21*(k%2)+3)%42) as i64, [0,1,-1,1]) }
            _ => unreachable!(),
        };
        poles.insert(pid, DualPoleMeta {
            id: pid, face_size: fs, prime, shift, winding, zphi_centroid: None,
        });
    }
    g.poles_88 = poles;
    g
}

fn make_probe() -> Fiber {
    [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ]
}

/// Transport preserves strictly positive energy on ALL 3,110 edges
#[test]
fn test_transport_preserves_positive_energy() {
    let g = load_graph();
    let probe = make_probe();
    let e_probe = fiber_energy(&probe);
    assert!(e_probe > Z::from(0));
    let mut checked = 0usize;
    for &(u, v, _) in &g.edges {
        let (y_fwd, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let e_fwd = fiber_energy(&y_fwd);
        assert!(e_fwd > Z::from(0), "transport must preserve nonzero energy on {}->{}", u, v);
        let (y_rev, _) = transport::transport_dual_edge(&g, v, u, &probe);
        let e_rev = fiber_energy(&y_rev);
        assert!(e_rev > Z::from(0), "transport must preserve nonzero energy on {}->{}", v, u);
        checked += 2;
    }
    assert_eq!(checked, 6220);
}

/// T5 scales fiber energy by exactly 5 on ALL transported fibers
#[test]
fn test_t5_energy_scaling_after_transport() {
    let g = load_graph();
    let probe = make_probe();
    let mut ok = 0usize;
    for &(u, v, _) in &g.edges {
        let (y, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let e_y = fiber_energy(&y);
        let t5_y = apply_hecke_t5(&y);
        let e_t5y = fiber_energy(&t5_y);
        assert_eq!(e_t5y, &e_y * 5, "T5 must scale energy by 5 on {}->{}", u, v);
        ok += 1;
    }
    assert_eq!(ok, 3110);
}

/// T47 scales fiber energy by exactly 47 on ALL transported fibers  
#[test]
fn test_t47_energy_scaling_after_transport() {
    let g = load_graph();
    let probe = make_probe();
    let mut ok = 0usize;
    for &(u, v, _) in &g.edges {
        let (y, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let e_y = fiber_energy(&y);
        let t47_y = apply_hecke_t47(&y);
        let e_t47y = fiber_energy(&t47_y);
        assert_eq!(e_t47y, &e_y * 47, "T47 must scale energy by 47 on {}->{}", u, v);
        ok += 1;
    }
    assert_eq!(ok, 3110);
}

/// Roundtrip energy is exactly preserved (bit-exact return to original)
#[test]
fn test_roundtrip_energy_exact_preservation() {
    let g = load_graph();
    let probe = make_probe();
    let e0 = fiber_energy(&probe);
    let mut ok = 0usize;
    for &(u, v, _) in &g.edges {
        let (y, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let (z, _) = transport::transport_dual_edge(&g, v, u, &y);
        let ez = fiber_energy(&z);
        assert_eq!(ez, e0, "roundtrip energy must be exactly preserved on {}<->{}", u, v);
        ok += 1;
    }
    assert_eq!(ok, 3110);
}

/// Membrane + Hecke: T5 on zero field stays zero residual
#[test]
fn test_membrane_hecke_zero_stability() {
    let g = load_graph();
    let m = Membrane88::from_gdual(&g);
    let psi_cortex: Vec<Fiber> = vec![fiber_zero(); 498];
    let psi_mon: Vec<Fiber> = vec![fiber_zero(); 88];
    let eval = m.evaluate(&psi_cortex, &psi_mon);
    assert_eq!(eval.total_energy, Z::from(0));
    let t5_cortex: Vec<Fiber> = psi_cortex.iter().map(|f| apply_hecke_t5(f)).collect();
    let t5_mon: Vec<Fiber> = psi_mon.iter().map(|f| apply_hecke_t5(f)).collect();
    let eval2 = m.evaluate(&t5_cortex, &t5_mon);
    assert_eq!(eval2.total_energy, Z::from(0));
}

/// Membrane: Schur solve all 88 poles with nonzero cortex probe
#[test]
fn test_membrane_schur_solve_all_88() {
    let g = load_graph();
    let m = Membrane88::from_gdual(&g);
    let mut psi_cortex: Vec<Fiber> = vec![fiber_zero(); 498];
    psi_cortex[0] = make_probe();
    psi_cortex[100] = [R::new(3, -2, 0, 0), R::new(0, 1, 0, 0), R::new(-1, 0, 1, 0), R::new(1, 1, -1, 1)];
    let solutions = m.schur_solve_all(&psi_cortex);
    assert_eq!(solutions.len(), 88);
    for (k, (dz, _x)) in solutions.iter().enumerate() {
        assert!(*dz > Z::from(0), "denominator must be positive at pole {}", k);
    }
}
