//! 586-node G_Dual: unified Archimedean+Catalan dual graph
//! 498 cortex (378 Q29 + 120 GRD) + 88 monopoles (26 DD + 62 DT) = 586 nodes, 3110 edges

use crate::zfractional4::R;
use std::collections::{BTreeMap, BTreeSet};

pub const GDUAL_TOTAL: usize = 586;
pub const Q29_CORTEX: usize = 378;
pub const DD_MONOPOLES: usize = 26;
pub const G3_TOTAL: usize = 404;
pub const GRD_CORTEX: usize = 120;
pub const DT_MONOPOLES: usize = 62;
pub const TOTAL_MONOPOLES: usize = 88;
pub const CORTEX_TOTAL: usize = 498;
pub const TOTAL_EDGES: usize = 3110;

pub const GRD_START: usize = 404;
pub const GRD_END: usize = 523;
pub const DT_START: usize = 524;
pub const DT_END: usize = 585;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DualEdgeKind {
    Unit,        // 978 Q29 cortex symplectic P
    Short,       // 818 Q29 cortex identity
    Bridge,      // 282 Q29 cortex <-> 26 DD monopoles
    Corridor,    // 72  DD monopole corridors
    Trial,       // 240 DD monopoles <-> GRD cortex
    OuterGrd,    // 180 GRD internal shell edges
    DualGdt,     // 180 DT internal corridors (face-adjacency dual of GRD)
    DualBridge,  // 360 GRD cortex <-> 62 DT monopoles
}

impl DualEdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Short => "short",
            Self::Bridge => "bridge",
            Self::Corridor => "corridor",
            Self::Trial => "trial",
            Self::OuterGrd => "outer_grd",
            Self::DualGdt => "dual_gdt",
            Self::DualBridge => "dual_bridge",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "unit" => Self::Unit,
            "short" => Self::Short,
            "bridge" => Self::Bridge,
            "corridor" => Self::Corridor,
            "trial" => Self::Trial,
            "outer_grd" => Self::OuterGrd,
            "dual_gdt" => Self::DualGdt,
            "dual_bridge" => Self::DualBridge,
            other => panic!("unknown edge kind: {}", other),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DualPoleMeta {
    pub id: usize,
    pub face_size: usize, // 0 for DD octahedral, 4/6/10 for DT icosahedral
    pub prime: i64,
    pub shift: i64,
    pub winding: [i64; 4],
    pub zphi_centroid: Option<[R; 3]>,
}

#[derive(Debug)]
pub struct GraphGDual586 {
    pub edges: Vec<(usize, usize, DualEdgeKind)>,
    pub adj: Vec<Vec<(usize, DualEdgeKind)>>,
    pub poles_88: BTreeMap<usize, DualPoleMeta>,
    pub grd_coords: Vec<[R; 3]>,
    pub grd_faces: Vec<Vec<usize>>,
}

impl GraphGDual586 {
    /// Build from the edge TSV (3110 lines: "src\tdst\tkind")
    pub fn from_edge_tsv(tsv: &str) -> Self {
        let mut edges = Vec::with_capacity(TOTAL_EDGES);
        for line in tsv.lines() {
            let line = line.trim();
            if line.is_empty() { continue; }
            let parts: Vec<&str> = line.split('\t').collect();
            assert_eq!(parts.len(), 3, "bad TSV line: {}", line);
            let u: usize = parts[0].parse().expect("parse src");
            let v: usize = parts[1].parse().expect("parse dst");
            let k = DualEdgeKind::from_str(parts[2]);
            edges.push((u, v, k));
        }
        assert_eq!(edges.len(), TOTAL_EDGES, "expected {} edges, got {}", TOTAL_EDGES, edges.len());

        let mut adj = vec![Vec::new(); GDUAL_TOTAL];
        for &(u, v, k) in &edges {
            adj[u].push((v, k));
            adj[v].push((u, k));
        }
        for list in &mut adj {
            list.sort_by_key(|&(v, _)| v);
        }

        Self {
            edges,
            adj,
            poles_88: BTreeMap::new(),
            grd_coords: Vec::new(),
            grd_faces: Vec::new(),
        }
    }

    /// Build from grd.json + g3 data (canonical construction)
    pub fn build_from_grd(
        grd_coords: Vec<[R; 3]>,
        grd_edges: Vec<(usize, usize)>,
        grd_faces: Vec<Vec<usize>>,
        g3_edges: &[(usize, usize, &str)],
        dd_poles: &[(usize, i64, i64, [i64; 4])],
    ) -> Self {
        assert_eq!(grd_coords.len(), GRD_CORTEX);
        assert_eq!(grd_faces.len(), DT_MONOPOLES);

        let mut edges: Vec<(usize, usize, DualEdgeKind)> = Vec::with_capacity(TOTAL_EDGES);

        // G(3) edges (unit, short, bridge, corridor)
        for &(u, v, kind_str) in g3_edges {
            let k = DualEdgeKind::from_str(kind_str);
            let (a, b) = if u < v { (u, v) } else { (v, u) };
            edges.push((a, b, k));
        }

        // GRD outer edges (180)
        for &(u, v) in &grd_edges {
            let (a, b) = if GRD_START + u < GRD_START + v {
                (GRD_START + u, GRD_START + v)
            } else {
                (GRD_START + v, GRD_START + u)
            };
            edges.push((a, b, DualEdgeKind::OuterGrd));
        }

        // Trial edges (G3 DD monopoles <-> GRD cortex)
        // These come from g3_edges with kind "trial"
        // Already included above from g3_edges

        // Build face sets for DT construction
        let face_sets: Vec<BTreeSet<usize>> =
            grd_faces.iter().map(|f| f.iter().copied().collect()).collect();

        // DT dual corridors (180): each GRD outer edge shared by exactly 2 faces
        let mut dual_corridors: BTreeSet<(usize, usize)> = BTreeSet::new();
        for &(u, v) in &grd_edges {
            let inc: Vec<usize> = (0..DT_MONOPOLES)
                .filter(|&fi| face_sets[fi].contains(&u) && face_sets[fi].contains(&v))
                .collect();
            assert_eq!(inc.len(), 2, "GRD edge ({},{}) must belong to exactly 2 faces", u, v);
            let (a, b) = if inc[0] < inc[1] { (inc[0], inc[1]) } else { (inc[1], inc[0]) };
            dual_corridors.insert((DT_START + a, DT_START + b));
        }
        assert_eq!(dual_corridors.len(), 180);
        for (a, b) in dual_corridors {
            edges.push((a, b, DualEdgeKind::DualGdt));
        }

        // Dual bridges (360): each GRD vertex touches all faces it belongs to
        let mut dual_bridges = 0usize;
        for (fi, f) in grd_faces.iter().enumerate() {
            let pid = DT_START + fi;
            for &lv in f {
                let grd_node = GRD_START + lv;
                let (a, b) = if grd_node < pid { (grd_node, pid) } else { (pid, grd_node) };
                edges.push((a, b, DualEdgeKind::DualBridge));
                dual_bridges += 1;
            }
        }
        assert_eq!(dual_bridges, 360);

        // Build poles_88
        let mut poles_88: BTreeMap<usize, DualPoleMeta> = BTreeMap::new();

        // 26 DD octahedral poles
        for &(id, prime, shift, winding) in dd_poles {
            poles_88.insert(id, DualPoleMeta {
                id,
                face_size: 0,
                prime,
                shift,
                winding,
                zphi_centroid: None,
            });
        }

        // 62 DT icosahedral poles from face centers
        let (mut n_sq, mut n_hex, mut n_dec) = (0usize, 0usize, 0usize);
        for (fi, f) in grd_faces.iter().enumerate() {
            let mut sum = [R::zero(), R::zero(), R::zero()];
            for &v in f {
                for ax in 0..3 {
                    sum[ax] = sum[ax].add(&grd_coords[v][ax]);
                }
            }
            let (prime, shift, winding) = match f.len() {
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
                other => panic!("unexpected face size {}", other),
            };
            let pid = DT_START + fi;
            poles_88.insert(pid, DualPoleMeta {
                id: pid,
                face_size: f.len(),
                prime,
                shift,
                winding,
                zphi_centroid: Some(sum),
            });
        }
        assert_eq!((n_sq, n_hex, n_dec), (30, 20, 12));
        assert_eq!(poles_88.len(), TOTAL_MONOPOLES);

        // Sort and dedup edges
        edges.sort();
        edges.dedup();

        // Build adjacency
        let mut adj = vec![Vec::new(); GDUAL_TOTAL];
        for &(u, v, k) in &edges {
            adj[u].push((v, k));
            adj[v].push((u, k));
        }
        for list in &mut adj {
            list.sort_by_key(|&(v, _)| v);
        }

        Self {
            edges,
            adj,
            poles_88,
            grd_coords,
            grd_faces,
        }
    }

    pub fn node_count(&self) -> usize { GDUAL_TOTAL }

    pub fn edge_count(&self) -> usize { self.edges.len() }

    pub fn edge_counts_by_kind(&self) -> BTreeMap<DualEdgeKind, usize> {
        let mut counts = BTreeMap::new();
        for &(_, _, k) in &self.edges {
            *counts.entry(k).or_insert(0) += 1;
        }
        counts
    }

    pub fn degree(&self, node: usize) -> usize {
        self.adj[node].len()
    }

    pub fn is_cortex(&self, node: usize) -> bool {
        node < Q29_CORTEX || (node >= GRD_START && node <= GRD_END)
    }

    pub fn is_monopole(&self, node: usize) -> bool {
        (node >= Q29_CORTEX && node < G3_TOTAL) || (node >= DT_START && node <= DT_END)
    }

    pub fn is_dd_monopole(&self, node: usize) -> bool {
        node >= Q29_CORTEX && node < G3_TOTAL
    }

    pub fn is_dt_monopole(&self, node: usize) -> bool {
        node >= DT_START && node <= DT_END
    }

    pub fn is_grd_cortex(&self, node: usize) -> bool {
        node >= GRD_START && node <= GRD_END
    }

    /// DT vertex degrees: 30 squares->deg 4, 20 hexagons->deg 6, 12 decagons->deg 10
    pub fn dt_degree_distribution(&self) -> (usize, usize, usize) {
        let mut d4 = 0usize;
        let mut d6 = 0usize;
        let mut d10 = 0usize;
        for id in DT_START..=DT_END {
            if let Some(pm) = self.poles_88.get(&id) {
                match pm.face_size {
                    4 => d4 += 1,
                    6 => d6 += 1,
                    10 => d10 += 1,
                    _ => {}
                }
            }
        }
        (d4, d6, d10)
    }

    /// Verify adjacency symmetry: if u->v exists, v->u must exist
    pub fn verify_adj_symmetry(&self) -> bool {
        for u in 0..GDUAL_TOTAL {
            for &(v, k) in &self.adj[u] {
                if !self.adj[v].iter().any(|&(n, k2)| n == u && k2 == k) {
                    return false;
                }
            }
        }
        true
    }

    /// Verify DT centroid antipodal symmetry (each centroid has a negated partner)
    pub fn verify_dt_antipodal(&self) -> bool {
        let centroids: Vec<[R; 3]> = self.poles_88
            .values()
            .filter_map(|p| p.zphi_centroid.clone())
            .collect();
        if centroids.len() != DT_MONOPOLES { return false; }
        for c in &centroids {
            let neg = [c[0].neg(), c[1].neg(), c[2].neg()];
            let found = centroids.iter().any(|other| other[0] == neg[0] && other[1] == neg[1] && other[2] == neg[2]);
            if !found { return false; }
        }
        true
    }

    /// 3-hop transit from DT decagonal pole -> GRD -> DD -> Q29 cortex
    pub fn outer_to_cortex_transit(&self) -> (usize, usize, usize) {
        let start = self.poles_88
            .values()
            .find(|p| p.id >= DT_START && p.face_size == 10)
            .map(|p| p.id)
            .expect("decagonal DT pole");

        let mut grd_hit = BTreeSet::new();
        for &(v, k) in &self.adj[start] {
            if k == DualEdgeKind::DualBridge {
                grd_hit.insert(v);
            }
        }

        let mut dd_hit = BTreeSet::new();
        for &g in &grd_hit {
            for &(v, k) in &self.adj[g] {
                if k == DualEdgeKind::Trial && v >= Q29_CORTEX && v < G3_TOTAL {
                    dd_hit.insert(v);
                }
            }
        }

        let mut cortex_hit = BTreeSet::new();
        for &m in &dd_hit {
            for &(v, k) in &self.adj[m] {
                if k == DualEdgeKind::Bridge && v < Q29_CORTEX {
                    cortex_hit.insert(v);
                }
            }
        }

        (grd_hit.len(), dd_hit.len(), cortex_hit.len())
    }

    /// SPD verification for all 88 monopoles using exact sign_real_exact
    pub fn verify_monopole_spd(&self) -> usize {
        let o00 = R::new(-8, 5, 0, 0);
        let o01 = R::new(0, 0, -1, -1);
        let o11 = R::new(55, 89, 0, 0);
        let mut ok = 0usize;
        for pm in self.poles_88.values() {
            let p = R::new(pm.prime, 0, 0, 0);
            let h00 = p.add(&o00);
            let h11 = p.add(&o11);
            let det2 = h00.mul(&h11).sub(&o01.mul(&o01));
            if h00.sign_real_exact() == 1 && det2.sign_real_exact() == 1 && pm.prime >= 2 {
                ok += 1;
            }
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_tsv() -> GraphGDual586 {
        let tsv = include_str!("../data/gdual_586_edges_sorted.tsv");
        GraphGDual586::from_edge_tsv(tsv)
    }

    #[test]
    fn test_node_count() {
        let g = load_tsv();
        assert_eq!(g.node_count(), 586);
    }

    #[test]
    fn test_edge_count() {
        let g = load_tsv();
        assert_eq!(g.edge_count(), 3110);
    }

    #[test]
    fn test_edge_kind_counts() {
        let g = load_tsv();
        let counts = g.edge_counts_by_kind();
        assert_eq!(counts[&DualEdgeKind::Unit], 978);
        assert_eq!(counts[&DualEdgeKind::Short], 818);
        assert_eq!(counts[&DualEdgeKind::Bridge], 282);
        assert_eq!(counts[&DualEdgeKind::Corridor], 72);
        assert_eq!(counts[&DualEdgeKind::Trial], 240);
        assert_eq!(counts[&DualEdgeKind::OuterGrd], 180);
        assert_eq!(counts[&DualEdgeKind::DualGdt], 180);
        assert_eq!(counts[&DualEdgeKind::DualBridge], 360);
    }

    #[test]
    fn test_adj_symmetry() {
        let g = load_tsv();
        assert!(g.verify_adj_symmetry());
    }

    #[test]
    fn test_q29_cortex_range() {
        let g = load_tsv();
        for &(u, v, k) in &g.edges {
            if k == DualEdgeKind::Unit || k == DualEdgeKind::Short {
                assert!(u < Q29_CORTEX && v < Q29_CORTEX,
                    "unit/short edge {}->{} outside Q29 cortex", u, v);
            }
        }
    }

    #[test]
    fn test_dt_range() {
        let g = load_tsv();
        for &(u, v, k) in &g.edges {
            if k == DualEdgeKind::DualGdt {
                assert!(u >= DT_START && u <= DT_END, "dual_gdt src {} outside DT range", u);
                assert!(v >= DT_START && v <= DT_END, "dual_gdt dst {} outside DT range", v);
            }
        }
    }

    #[test]
    fn test_grd_range() {
        let g = load_tsv();
        for &(u, v, k) in &g.edges {
            if k == DualEdgeKind::OuterGrd {
                assert!(u >= GRD_START && u <= GRD_END, "outer_grd src {} outside GRD range", u);
                assert!(v >= GRD_START && v <= GRD_END, "outer_grd dst {} outside GRD range", v);
            }
        }
    }

    #[test]
    fn test_dual_bridge_connects_grd_to_dt() {
        let g = load_tsv();
        for &(u, v, k) in &g.edges {
            if k == DualEdgeKind::DualBridge {
                let u_grd = u >= GRD_START && u <= GRD_END;
                let v_grd = v >= GRD_START && v <= GRD_END;
                let u_dt = u >= DT_START && u <= DT_END;
                let v_dt = v >= DT_START && v <= DT_END;
                assert!((u_grd && v_dt) || (u_dt && v_grd),
                    "dual_bridge {}->{} must connect GRD<->DT", u, v);
            }
        }
    }

    #[test]
    fn test_trial_connects_dd_to_grd() {
        let g = load_tsv();
        for &(u, v, k) in &g.edges {
            if k == DualEdgeKind::Trial {
                let u_dd = u >= Q29_CORTEX && u < G3_TOTAL;
                let v_dd = v >= Q29_CORTEX && v < G3_TOTAL;
                let u_grd = u >= GRD_START && u <= GRD_END;
                let v_grd = v >= GRD_START && v <= GRD_END;
                assert!((u_dd && v_grd) || (u_grd && v_dd),
                    "trial edge {}->{} must connect DD<->GRD", u, v);
            }
        }
    }

    #[test]
    fn test_all_586_nodes_reachable() {
        let g = load_tsv();
        let mut visited = vec![false; GDUAL_TOTAL];
        let mut stack = vec![0usize];
        visited[0] = true;
        while let Some(u) = stack.pop() {
            for &(v, _) in &g.adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    stack.push(v);
                }
            }
        }
        let reachable = visited.iter().filter(|&&b| b).count();
        assert_eq!(reachable, GDUAL_TOTAL, "graph must be connected: {} of {} reachable", reachable, GDUAL_TOTAL);
    }

    #[test]
    fn test_degree_bounds() {
        let g = load_tsv();
        for i in 0..GDUAL_TOTAL {
            let d = g.degree(i);
            assert!(d > 0, "node {} has degree 0", i);
            assert!(d <= 30, "node {} has unusually high degree {}", i, d);
        }
    }

    #[test]
    fn test_constants() {
        assert_eq!(Q29_CORTEX + DD_MONOPOLES, G3_TOTAL);
        assert_eq!(Q29_CORTEX + GRD_CORTEX, CORTEX_TOTAL);
        assert_eq!(DD_MONOPOLES + DT_MONOPOLES, TOTAL_MONOPOLES);
        assert_eq!(CORTEX_TOTAL + TOTAL_MONOPOLES, GDUAL_TOTAL);
        assert_eq!(GRD_START, G3_TOTAL);
        assert_eq!(DT_START, GRD_START + GRD_CORTEX);
        assert_eq!(DT_END, GDUAL_TOTAL - 1);
    }

    #[test]
    fn test_euler_characteristic() {
        let g = load_tsv();
        let v = GDUAL_TOTAL as i64;
        let e = g.edge_count() as i64;
        let chi = v - e;
        assert_eq!(chi, 586 - 3110);
        assert_eq!(chi, -2524);
    }
}
