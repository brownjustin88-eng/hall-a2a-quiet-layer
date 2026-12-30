//! Integration test: exhaustive 6,220 directed semilinear round-trips
//! across the full 586-node G_Dual (all 8 edge types, zero residual)

use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::gdual_586::{
    GraphGDual586, DualPoleMeta, DualEdgeKind,
    GDUAL_TOTAL, TOTAL_EDGES, TOTAL_MONOPOLES,
    Q29_CORTEX, G3_TOTAL, DT_START, DT_END,
};
use sovereign_shtuka::transport::{
    Fiber, transport_dual_edge, verify_all_roundtrips,
};

fn load_graph_with_poles() -> GraphGDual586 {
    let tsv = include_str!("../data/gdual_586_edges_sorted.tsv");
    let mut g = GraphGDual586::from_edge_tsv(tsv);

    // 26 DD octahedral poles (378-403)
    let dd_primes: [i64; 26] = [
        2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3
    ];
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
        let shift = ((7 * i as i64 + 3) % 42) as i64;
        g.poles_88.insert(id, DualPoleMeta {
            id,
            face_size: 0,
            prime: dd_primes[i],
            shift,
            winding: dd_windings[i],
            zphi_centroid: None,
        });
    }

    // 62 DT icosahedral poles (524-585)
    let face_sizes: [usize; 62] = [
        10,10,10,10,10,10,10,10,10,10,10,10,
        6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,
        4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,
    ];
    let (mut n_sq, mut n_hex, mut n_dec) = (0usize, 0usize, 0usize);
    for fi in 0..62 {
        let pid = DT_START + fi;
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
        g.poles_88.insert(pid, DualPoleMeta {
            id: pid,
            face_size: face_sizes[fi],
            prime,
            shift,
            winding,
            zphi_centroid: None,
        });
    }
    assert_eq!(g.poles_88.len(), TOTAL_MONOPOLES);
    g
}

#[test]
fn test_full_6220_roundtrips() {
    let g = load_graph_with_poles();
    assert_eq!(g.node_count(), GDUAL_TOTAL);
    assert_eq!(g.edge_count(), TOTAL_EDGES);
    assert_eq!(g.poles_88.len(), TOTAL_MONOPOLES);

    let probe: Fiber = [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ];

    let rt = verify_all_roundtrips(&g, &probe);
    assert_eq!(rt, 6220, "expected 6220 directed round-trips, got {}", rt);
}

#[test]
fn test_edge_kind_roundtrip_coverage() {
    let g = load_graph_with_poles();
    let probe: Fiber = [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ];

    let mut kind_ok = std::collections::BTreeMap::new();
    for &(u, v, k) in &g.edges {
        let (y, d1) = transport_dual_edge(&g, u, v, &probe);
        let (z, d2) = transport_dual_edge(&g, v, u, &y);
        assert_eq!(&z, &probe, "{} edge {}->{} fwd->rev failed", k.as_str(), u, v);
        assert_eq!(d1 + d2, 0, "{} edge {}->{} shift not zero-sum", k.as_str(), u, v);
        *kind_ok.entry(k).or_insert(0usize) += 1;
    }

    assert_eq!(kind_ok[&DualEdgeKind::Unit], 978);
    assert_eq!(kind_ok[&DualEdgeKind::Short], 818);
    assert_eq!(kind_ok[&DualEdgeKind::Bridge], 282);
    assert_eq!(kind_ok[&DualEdgeKind::Corridor], 72);
    assert_eq!(kind_ok[&DualEdgeKind::Trial], 240);
    assert_eq!(kind_ok[&DualEdgeKind::OuterGrd], 180);
    assert_eq!(kind_ok[&DualEdgeKind::DualGdt], 180);
    assert_eq!(kind_ok[&DualEdgeKind::DualBridge], 360);
}

#[test]
fn test_3hop_outer_to_cortex() {
    let g = load_graph_with_poles();
    let (grd_n, dd_n, cortex_n) = g.outer_to_cortex_transit();
    assert!(grd_n >= 4, "DT pole should touch at least 4 GRD vertices via dual_bridge, got {}", grd_n);
    assert!(dd_n > 0, "GRD vertices should reach DD monopoles via trial edges");
    assert!(cortex_n > 0, "DD monopoles should reach Q29 cortex via bridge edges");
}

#[test]
fn test_spd_all_88() {
    let g = load_graph_with_poles();
    let ok = g.verify_monopole_spd();
    assert_eq!(ok, 88, "all 88 monopoles must be SPD");
}
