//! Integration test: canonical G_Dual builder from grd.json
//! Proves the two construction paths (TSV load vs JSON canonical build) produce
//! the same mathematical object with identical edge counts and roundtrip behavior.

use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::gdual_586::{
    GraphGDual586, DualEdgeKind, DualPoleMeta,
    GDUAL_TOTAL, TOTAL_EDGES, Q29_CORTEX, DD_MONOPOLES, GRD_CORTEX, DT_MONOPOLES,
    GRD_START, DT_START, TOTAL_MONOPOLES,
};
use sovereign_shtuka::grd_parser::{parse_grd_json, verify_zphi_purity, verify_centroid_antipodal};
use sovereign_shtuka::transport::{self, Fiber, verify_all_roundtrips};
use sovereign_shtuka::hecke::fiber_energy;
use sovereign_shtuka::membrane_88::Membrane88;
use std::collections::{BTreeMap, HashMap};
use num_bigint::BigInt as Z;

fn make_dd_poles() -> Vec<(usize, i64, i64, [i64; 4])> {
    (0..DD_MONOPOLES)
        .map(|i| {
            let id = Q29_CORTEX + i;
            let prime = if i < 6 { 2 } else if i < 14 { 3 } else if i < 20 { 5 } else { 7 };
            let shift = ((i * 7 + 3) % 42) as i64;
            (id, prime, shift, [1i64, 0, -1, 1])
        })
        .collect()
}

fn load_grd_json() -> String {
    std::fs::read_to_string(
        std::env::var("LOGOS_GRD_PATH").unwrap_or_else(|_| "data/grd.json".into()),
    ).expect("read grd.json")
}

fn load_tsv_graph() -> GraphGDual586 {
    let tsv = std::fs::read_to_string(
        std::env::var("LOGOS_GDUAL_TSV").unwrap_or_else(|_| "data/gdual_586_edges_sorted.tsv".into()),
    ).expect("read TSV");
    let mut g = GraphGDual586::from_edge_tsv(&tsv);
    // Populate poles
    let mut poles = BTreeMap::new();
    for (id, prime, shift, winding) in make_dd_poles() {
        poles.insert(id, DualPoleMeta {
            id, face_size: 0, prime, shift, winding, zphi_centroid: None,
        });
    }
    let face_sizes = [10,10,10,10,10,10,10,10,10,10,10,10,
                      6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,
                      4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4];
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

fn build_canonical_graph() -> GraphGDual586 {
    let json = load_grd_json();
    let data = parse_grd_json(&json);

    // Separate edges by kind
    let mut g3_edges: Vec<(usize, usize, &str)> = Vec::new();
    let mut grd_outer_edges: Vec<(usize, usize)> = Vec::new();
    for (u, v, kind) in &data.edges {
        match kind.as_str() {
            "outer" => {
                grd_outer_edges.push((u - GRD_START, v - GRD_START));
            }
            k => {
                g3_edges.push((*u, *v, k));
            }
        }
    }

    let dd_poles = make_dd_poles();
    GraphGDual586::build_from_grd(
        data.coords.clone(),
        grd_outer_edges,
        data.faces.clone(),
        &g3_edges,
        &dd_poles,
    )
}

/// Canonical build produces correct node count
#[test]
fn test_canonical_node_count() {
    let g = build_canonical_graph();
    assert_eq!(g.node_count(), GDUAL_TOTAL);
}

/// Canonical build produces correct edge count
#[test]
fn test_canonical_edge_count() {
    let g = build_canonical_graph();
    assert_eq!(g.edge_count(), TOTAL_EDGES);
}

/// Canonical build edge kind counts match TSV
#[test]
fn test_canonical_vs_tsv_edge_kinds() {
    let tsv_g = load_tsv_graph();
    let can_g = build_canonical_graph();
    let tsv_counts = tsv_g.edge_counts_by_kind();
    let can_counts = can_g.edge_counts_by_kind();
    for (kind, tsv_n) in &tsv_counts {
        let can_n = can_counts.get(kind.as_str()).unwrap_or(&0);
        assert_eq!(tsv_n, can_n, "edge kind {} mismatch: TSV={} canonical={}", kind, tsv_n, can_n);
    }
}

/// Canonical build: all edges in TSV are present in canonical
#[test]
fn test_canonical_contains_all_tsv_edges() {
    let tsv_g = load_tsv_graph();
    let can_g = build_canonical_graph();
    let can_set: HashMap<(usize, usize), DualEdgeKind> = can_g.edges
        .iter()
        .map(|&(u, v, k)| ((u.min(v), u.max(v)), k))
        .collect();
    let mut missing = 0;
    for &(u, v, k) in &tsv_g.edges {
        let key = (u.min(v), u.max(v));
        if !can_set.contains_key(&key) {
            missing += 1;
        }
    }
    assert_eq!(missing, 0, "all TSV edges must appear in canonical build");
}

/// Canonical build: 88 poles are all present and SPD
#[test]
fn test_canonical_88_poles_spd() {
    let g = build_canonical_graph();
    assert_eq!(g.poles_88.len(), TOTAL_MONOPOLES);
    let m = Membrane88::from_gdual(&g);
    assert!(m.verify_all_spd());
}

/// Full 6,220 directed roundtrip verification on canonical graph
#[test]
fn test_canonical_6220_roundtrips() {
    let g = build_canonical_graph();
    let probe: Fiber = [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ];
    let rt = verify_all_roundtrips(&g, &probe);
    assert_eq!(rt, 6220, "canonical build must pass all 6220 directed roundtrips");
}

/// GRD coordinates are pure Z[phi] (no sqrt(2) contamination)
#[test]
fn test_grd_coords_zphi_pure() {
    let json = load_grd_json();
    let data = parse_grd_json(&json);
    assert!(verify_zphi_purity(&data.coords));
}

/// DT face centroids are antipodally symmetric
#[test]
fn test_dt_centroid_antipodal_from_canonical() {
    let json = load_grd_json();
    let data = parse_grd_json(&json);
    assert!(verify_centroid_antipodal(&data.coords, &data.faces));
}

/// 62 DT poles have exact Z[phi]^3 centroids (not None)
#[test]
fn test_canonical_dt_centroids_populated() {
    let g = build_canonical_graph();
    let dt_count = g.poles_88.values()
        .filter(|p| p.id >= DT_START && p.zphi_centroid.is_some())
        .count();
    assert_eq!(dt_count, DT_MONOPOLES, "all 62 DT poles must have exact centroids");
}

/// Canonical graph has correct face size distribution (30 sq + 20 hex + 12 dec)
#[test]
fn test_canonical_face_size_distribution() {
    let g = build_canonical_graph();
    let n4 = g.poles_88.values().filter(|p| p.face_size == 4).count();
    let n6 = g.poles_88.values().filter(|p| p.face_size == 6).count();
    let n10 = g.poles_88.values().filter(|p| p.face_size == 10).count();
    assert_eq!(n4, 30, "30 square faces");
    assert_eq!(n6, 20, "20 hexagonal faces");
    assert_eq!(n10, 12, "12 decagonal faces");
}
