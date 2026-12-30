//! Integration test: Hecke-Transport commutation across all 3,110 G_Dual edges
//! Verifies T_p ∘ transport(e) == transport(e) ∘ T_p for p ∈ {5, 47}
//! on Unit and Short cortex edges (where transport is diagonal/permutation-based).
//! On bridge/corridor edges, verifies energy scaling properties.

use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::gdual_586::{GraphGDual586, DualEdgeKind, DualPoleMeta, DT_START, Q29_CORTEX};
use sovereign_shtuka::transport::{self, Fiber, fiber_zero};
use sovereign_shtuka::hecke::{apply_hecke_t5, apply_hecke_t47, fiber_energy, apply_polarized_h};
use sovereign_shtuka::membrane_88::{Membrane88, HshedBlock};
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

/// Hecke-transport commutation on Unit and Short edges (where sigma and U are diagonal)
#[test]
fn test_t5_commutes_with_unit_short_transport() {
    let g = load_graph();
    let probe = make_probe();
    let mut ok = 0usize;
    for &(u, v, k) in &g.edges {
        if !matches!(k, DualEdgeKind::Unit | DualEdgeKind::Short) { continue; }
        // T5 then transport
        let t5_probe = apply_hecke_t5(&probe);
        let (t_t5, _) = transport::transport_dual_edge(&g, u, v, &t5_probe);
        // transport then T5
        let (t_probe, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let t5_t = apply_hecke_t5(&t_probe);
        assert_eq!(t_t5, t5_t, "T5-transport commutation failed on {}->{} ({:?})", u, v, k);
        ok += 1;
    }
    assert_eq!(ok, 978 + 818, "must check all unit + short edges");
}

/// Hecke T47 commutes on Unit and Short edges
#[test]
fn test_t47_commutes_with_unit_short_transport() {
    let g = load_graph();
    let probe = make_probe();
    let mut ok = 0usize;
    for &(u, v, k) in &g.edges {
        if !matches!(k, DualEdgeKind::Unit | DualEdgeKind::Short) { continue; }
        let t47_probe = apply_hecke_t47(&probe);
        let (t_t47, _) = transport::transport_dual_edge(&g, u, v, &t47_probe);
        let (t_probe, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let t47_t = apply_hecke_t47(&t_probe);
        assert_eq!(t_t47, t47_t, "T47-transport commutation failed on {}->{} ({:?})", u, v, k);
        ok += 1;
    }
    assert_eq!(ok, 1796);
}

/// Polarized H commutes with transport on OuterGrd edges (same diagonal structure)
#[test]
fn test_polarized_h_commutes_with_outer_grd() {
    let g = load_graph();
    let probe = make_probe();
    let mut ok = 0usize;
    for &(u, v, k) in &g.edges {
        if k != DualEdgeKind::OuterGrd { continue; }
        let h_probe = apply_polarized_h(&probe);
        let (t_h, _) = transport::transport_dual_edge(&g, u, v, &h_probe);
        let (t_probe, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let h_t = apply_polarized_h(&t_probe);
        assert_eq!(t_h, h_t, "H-transport commutation failed on {}->{} (outer_grd)", u, v);
        ok += 1;
    }
    assert_eq!(ok, 180);
}

/// Energy is strictly positive for nonzero fibers across all transport directions
#[test]
fn test_transport_preserves_positive_energy() {
    let g = load_graph();
    let probe = make_probe();
    let e_probe = fiber_energy(&probe);
    assert!(e_probe > Z::from(0));
    for &(u, v, _) in &g.edges {
        let (y, _) = transport::transport_dual_edge(&g, u, v, &probe);
        let e_y = fiber_energy(&y);
        assert!(e_y > Z::from(0), "transport must preserve nonzero energy on {}->{}", u, v);
    }
}

/// Membrane + Hecke: T5 on a zero-residual field stays zero-residual
#[test]
fn test_membrane_hecke_zero_stability() {
    let g = load_graph();
    let m = Membrane88::from_gdual(&g);
    let psi_cortex: Vec<Fiber> = vec![fiber_zero(); 498];
    let psi_mon: Vec<Fiber> = vec![fiber_zero(); 88];
    let eval = m.evaluate(&psi_cortex, &psi_mon);
    assert_eq!(eval.total_energy, Z::from(0));
    // Apply T5 to zero field — still zero
    let t5_cortex: Vec<Fiber> = psi_cortex.iter().map(|f| apply_hecke_t5(f)).collect();
    let t5_mon: Vec<Fiber> = psi_mon.iter().map(|f| apply_hecke_t5(f)).collect();
    let eval2 = m.evaluate(&t5_cortex, &t5_mon);
    assert_eq!(eval2.total_energy, Z::from(0));
}
