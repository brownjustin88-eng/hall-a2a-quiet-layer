//! Zero-float parser for grd.json
//! Extracts exact Z[phi]^3 coordinates, typed edges, and 62 outer faces
//! to feed GraphGDual586::build_from_grd()

use crate::zfractional4::R;

fn parse_all_ints(slice: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let b = slice.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'-' || b[i].is_ascii_digit() {
            let start = i;
            if b[i] == b'-' {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i > start && !(i == start + 1 && b[start] == b'-') {
                if let Ok(v) = slice[start..i].parse::<i64>() {
                    out.push(v);
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parsed grd.json contents — all exact, zero float
pub struct GrdData {
    pub coords: Vec<[R; 3]>,
    pub edges: Vec<(usize, usize, String)>,
    pub faces: Vec<Vec<usize>>,
}

/// Parse grd.json into exact Z[phi]^3 coordinates, typed edge triples, and 62 outer faces.
pub fn parse_grd_json(json_str: &str) -> GrdData {
    // 1. Parse H3_Zphi (120 x 3 x 2 ints = 720 integers)
    let h3_start = json_str.find("\"H3_Zphi\"").expect("H3_Zphi key") + "\"H3_Zphi\"".len();
    let xyz_start = json_str.find("\"xyz\"").expect("xyz key");
    let h3_slice = &json_str[h3_start..xyz_start];
    let h3_ints = parse_all_ints(h3_slice);
    assert_eq!(h3_ints.len(), 720, "expected 720 integers in H3_Zphi (120 vertices * 3 axes * 2 Z[phi] components)");
    let mut coords = Vec::with_capacity(120);
    for chunk in h3_ints.chunks_exact(6) {
        coords.push([
            R::new(chunk[0], chunk[1], 0, 0),
            R::new(chunk[2], chunk[3], 0, 0),
            R::new(chunk[4], chunk[5], 0, 0),
        ]);
    }

    // 2. Parse edges (triples [u, v, "kind"])
    let edges_start = json_str.find("\"edges\"").expect("edges key");
    let inner_start = json_str.find("\"inner_surface\"").expect("inner_surface key");
    let edges_slice = &json_str[edges_start..inner_start];
    let mut edges = Vec::with_capacity(2600);
    let eb = edges_slice.as_bytes();
    let mut idx = 0usize;
    while idx < eb.len() {
        if eb[idx] == b'[' {
            if let Some(rel_end) = edges_slice[idx + 1..].find(']') {
                let inner = &edges_slice[idx + 1..idx + 1 + rel_end];
                if !inner.contains('[') && inner.contains('"') {
                    let parts: Vec<&str> = inner.split(',').collect();
                    if parts.len() == 3 {
                        let u: usize = parts[0].trim().parse().expect("edge u");
                        let v: usize = parts[1].trim().parse().expect("edge v");
                        let kstr = parts[2].trim().trim_matches('"').to_string();
                        edges.push((u, v, kstr));
                        idx += rel_end + 2;
                        continue;
                    }
                }
            }
        }
        idx += 1;
    }

    // 3. Parse outer_faces (62 sorted vertex lists)
    let faces_start = json_str.find("\"outer_faces\"").expect("outer_faces key");
    let att_start = json_str.find("\"attachment\"").expect("attachment key");
    let faces_slice = &json_str[faces_start..att_start];
    let mut faces = Vec::with_capacity(62);
    let fb = faces_slice.as_bytes();
    let mut fidx = 0usize;
    while fidx < fb.len() {
        if fb[fidx] == b'[' {
            if let Some(rel_end) = faces_slice[fidx + 1..].find(']') {
                let inner = &faces_slice[fidx + 1..fidx + 1 + rel_end];
                if !inner.contains('[') && !inner.trim().is_empty() {
                    let vs: Vec<usize> = inner
                        .split(',')
                        .map(|t| t.trim().parse::<usize>().expect("face v"))
                        .collect();
                    faces.push(vs);
                    fidx += rel_end + 2;
                    continue;
                }
            }
        }
        fidx += 1;
    }
    assert_eq!(faces.len(), 62, "expected 62 outer_faces");

    GrdData { coords, edges, faces }
}

/// Convert parsed GrdData into the arguments needed by GraphGDual586::build_from_grd()
/// Returns: (grd_coords, grd_outer_edges as local indices, grd_faces, g3_edges, outer_edge_count)
pub fn prepare_build_args(data: &GrdData) -> (
    Vec<[R; 3]>,           // grd_coords (120)
    Vec<(usize, usize)>,   // grd outer edges (local 0..119 indices, 180 edges)
    Vec<Vec<usize>>,       // grd_faces (62 face lists)
    Vec<(usize, usize, String)>, // g3 edges (unit/short/bridge/corridor/trial)
) {
    let mut grd_outer_edges = Vec::new();
    let mut g3_edges = Vec::new();

    for (u, v, kind) in &data.edges {
        match kind.as_str() {
            "outer" => {
                let lu = u - 404;
                let lv = v - 404;
                grd_outer_edges.push((lu, lv));
            }
            "unit" | "short" | "bridge" | "corridor" | "trial" => {
                g3_edges.push((*u, *v, kind.clone()));
            }
            other => panic!("unexpected edge kind: {}", other),
        }
    }

    (data.coords.clone(), grd_outer_edges, data.faces.clone(), g3_edges)
}

/// Verify all GRD coordinates are pure Z[phi] (no sqrt(2) component)
pub fn verify_zphi_purity(coords: &[[R; 3]]) -> bool {
    let z0 = num_bigint::BigInt::from(0);
    for c in coords {
        for ax in 0..3 {
            if c[ax].0[2] != z0 || c[ax].0[3] != z0 {
                return false;
            }
        }
    }
    true
}

/// Verify DT centroid antipodal symmetry (all Z[phi]^3 exact)
pub fn verify_centroid_antipodal(coords: &[[R; 3]], faces: &[Vec<usize>]) -> bool {
    let centroids: Vec<[R; 3]> = faces
        .iter()
        .map(|f| {
            let mut sum = [R::zero(), R::zero(), R::zero()];
            for &v in f {
                for ax in 0..3 {
                    sum[ax] = sum[ax].add(&coords[v][ax]);
                }
            }
            sum
        })
        .collect();

    for c in &centroids {
        let neg_c = [c[0].neg(), c[1].neg(), c[2].neg()];
        let found = centroids.iter().any(|other| {
            other[0] == neg_c[0] && other[1] == neg_c[1] && other[2] == neg_c[2]
        });
        if !found {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_grd() -> String {
        std::fs::read_to_string(
            std::env::var("LOGOS_GRD_PATH").unwrap_or_else(|_| "data/grd.json".into()),
        )
        .expect("read grd.json")
    }

    #[test]
    fn test_parse_120_coords() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        assert_eq!(data.coords.len(), 120);
    }

    #[test]
    fn test_parse_edges() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        assert_eq!(data.edges.len(), 2570);
    }

    #[test]
    fn test_parse_62_faces() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        assert_eq!(data.faces.len(), 62);
        let n4 = data.faces.iter().filter(|f| f.len() == 4).count();
        let n6 = data.faces.iter().filter(|f| f.len() == 6).count();
        let n10 = data.faces.iter().filter(|f| f.len() == 10).count();
        assert_eq!((n4, n6, n10), (30, 20, 12));
    }

    #[test]
    fn test_zphi_purity() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        assert!(verify_zphi_purity(&data.coords));
    }

    #[test]
    fn test_centroid_antipodal() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        assert!(verify_centroid_antipodal(&data.coords, &data.faces));
    }

    #[test]
    fn test_face_vertex_total() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        let total: usize = data.faces.iter().map(|f| f.len()).sum();
        assert_eq!(total, 360, "30*4 + 20*6 + 12*10 = 360");
    }

    #[test]
    fn test_edge_kind_counts() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        let n_unit = data.edges.iter().filter(|(_, _, k)| k == "unit").count();
        let n_short = data.edges.iter().filter(|(_, _, k)| k == "short").count();
        let n_bridge = data.edges.iter().filter(|(_, _, k)| k == "bridge").count();
        let n_corridor = data.edges.iter().filter(|(_, _, k)| k == "corridor").count();
        let n_trial = data.edges.iter().filter(|(_, _, k)| k == "trial").count();
        let n_outer = data.edges.iter().filter(|(_, _, k)| k == "outer").count();
        assert_eq!(n_unit, 978);
        assert_eq!(n_short, 818);
        assert_eq!(n_bridge, 282);
        assert_eq!(n_corridor, 72);
        assert_eq!(n_trial, 240);
        assert_eq!(n_outer, 180);
    }

    #[test]
    fn test_prepare_build_args() {
        let json = load_grd();
        let data = parse_grd_json(&json);
        let (coords, outer, faces, g3) = prepare_build_args(&data);
        assert_eq!(coords.len(), 120);
        assert_eq!(outer.len(), 180);
        assert_eq!(faces.len(), 62);
        assert_eq!(g3.len(), 2390, "978+818+282+72+240 = 2390 non-outer edges");
    }
}
