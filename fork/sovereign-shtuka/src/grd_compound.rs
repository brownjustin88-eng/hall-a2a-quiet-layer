//! GRD compound: 524-node graph = 404 G(3) + 120 GRD outer shell.
//! Toward the full 586-node G_Dual.
use crate::zfractional4::R;
use crate::canonical_g3::{CanonicalG3, EdgeKind, TypedEdge, CORTEX_COUNT, NODE_COUNT as G3_COUNT};

pub const GRD_VERTEX_COUNT: usize = 120;
pub const GRD_EDGE_COUNT: usize = 180;
pub const GRD_FACE_COUNT: usize = 62;

pub const DT_VERTEX_COUNT: usize = 62;
pub const DT_EDGE_COUNT: usize = 180;
pub const DT_FACE_COUNT: usize = 120;

pub const COMPOUND_NODE_COUNT: usize = G3_COUNT + GRD_VERTEX_COUNT;
pub const GDUAL_CORTEX: usize = CORTEX_COUNT + GRD_VERTEX_COUNT;
pub const DD_MONOPOLES: usize = 26;
pub const DT_MONOPOLES: usize = 62;
pub const GDUAL_MONOPOLES: usize = DD_MONOPOLES + DT_MONOPOLES;
pub const GDUAL_TOTAL: usize = GDUAL_CORTEX + GDUAL_MONOPOLES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompoundEdgeKind {
    G3Unit, G3Short, G3Bridge, G3Corridor,
    GrdEdge,
    Shell,
    Trial,
}

#[derive(Clone, Debug)]
pub struct CompoundEdge {
    pub src: usize,
    pub dst: usize,
    pub kind: CompoundEdgeKind,
}

#[derive(Clone, Debug)]
pub struct GrdVertex {
    pub coords: [i64; 6],
}

#[derive(Clone, Debug)]
pub struct GrdCompound {
    pub g3: CanonicalG3,
    pub grd_vertices: Vec<GrdVertex>,
    pub grd_edges: Vec<(usize, usize)>,
    pub compound_edges: Vec<CompoundEdge>,
    pub compound_adj: Vec<Vec<(usize, CompoundEdgeKind)>>,
    pub fibers: Vec<R>,
}

impl GrdCompound {
    pub fn build(g3: CanonicalG3) -> Self {
        let grd_vertices = build_grd_120();
        let grd_edges = build_grd_edges(&grd_vertices);

        let mut compound_edges = Vec::new();
        let mut compound_adj = vec![Vec::new(); COMPOUND_NODE_COUNT];

        for e in &g3.edges {
            let ck = match e.kind {
                EdgeKind::Unit => CompoundEdgeKind::G3Unit,
                EdgeKind::Short => CompoundEdgeKind::G3Short,
                EdgeKind::Bridge => CompoundEdgeKind::G3Bridge,
                EdgeKind::Corridor => CompoundEdgeKind::G3Corridor,
            };
            compound_edges.push(CompoundEdge { src: e.src, dst: e.dst, kind: ck });
            compound_adj[e.src].push((e.dst, ck));
            compound_adj[e.dst].push((e.src, ck));
        }

        for &(a, b) in &grd_edges {
            let ga = G3_COUNT + a;
            let gb = G3_COUNT + b;
            compound_edges.push(CompoundEdge { src: ga, dst: gb, kind: CompoundEdgeKind::GrdEdge });
            compound_adj[ga].push((gb, CompoundEdgeKind::GrdEdge));
            compound_adj[gb].push((ga, CompoundEdgeKind::GrdEdge));
        }

        let shell_edges = build_shell_connections(&g3, &grd_vertices);
        for (g3_node, grd_idx) in &shell_edges {
            let grd_node = G3_COUNT + grd_idx;
            compound_edges.push(CompoundEdge { src: *g3_node, dst: grd_node, kind: CompoundEdgeKind::Shell });
            compound_adj[*g3_node].push((grd_node, CompoundEdgeKind::Shell));
            compound_adj[grd_node].push((*g3_node, CompoundEdgeKind::Shell));
        }

        let fibers = vec![R::zero(); COMPOUND_NODE_COUNT];

        GrdCompound { g3, grd_vertices, grd_edges, compound_edges, compound_adj, fibers }
    }

    pub fn node_count(&self) -> usize { COMPOUND_NODE_COUNT }
    pub fn edge_count(&self) -> usize { self.compound_edges.len() }

    pub fn g3_edge_count(&self) -> usize {
        self.compound_edges.iter().filter(|e| matches!(e.kind,
            CompoundEdgeKind::G3Unit | CompoundEdgeKind::G3Short |
            CompoundEdgeKind::G3Bridge | CompoundEdgeKind::G3Corridor)).count()
    }

    pub fn grd_internal_edge_count(&self) -> usize {
        self.compound_edges.iter().filter(|e| e.kind == CompoundEdgeKind::GrdEdge).count()
    }

    pub fn shell_edge_count(&self) -> usize {
        self.compound_edges.iter().filter(|e| e.kind == CompoundEdgeKind::Shell).count()
    }

    pub fn is_g3_node(idx: usize) -> bool { idx < G3_COUNT }
    pub fn is_grd_node(idx: usize) -> bool { idx >= G3_COUNT && idx < COMPOUND_NODE_COUNT }

    pub fn inject(&mut self, node: usize, value: R) { self.fibers[node] = value; }
    pub fn reset_fibers(&mut self) { for f in &mut self.fibers { *f = R::zero(); } }
}

fn build_grd_120() -> Vec<GrdVertex> {
    let coords = grd_120_integer_coords();
    coords.iter().map(|c| GrdVertex { coords: *c }).collect()
}

fn grd_120_integer_coords() -> Vec<[i64; 6]> {
    let mut result = Vec::new();
    let vals: &[&[[i64; 3]]] = &[
        &[[0,1,3],[0,1,-3],[0,-1,3],[0,-1,-3],
          [1,3,0],[1,-3,0],[-1,3,0],[-1,-3,0],
          [3,0,1],[3,0,-1],[-3,0,1],[-3,0,-1]],
        &[[1,2,2],[1,2,-2],[1,-2,2],[1,-2,-2],
          [-1,2,2],[-1,2,-2],[-1,-2,2],[-1,-2,-2],
          [2,1,2],[2,1,-2],[2,-1,2],[2,-1,-2],
          [-2,1,2],[-2,1,-2],[-2,-1,2],[-2,-1,-2],
          [2,2,1],[2,2,-1],[2,-2,1],[2,-2,-1],
          [-2,2,1],[-2,2,-1],[-2,-2,1],[-2,-2,-1]],
        &[[0,2,3],[0,2,-3],[0,-2,3],[0,-2,-3],
          [2,3,0],[2,-3,0],[-2,3,0],[-2,-3,0],
          [3,0,2],[3,0,-2],[-3,0,2],[-3,0,-2]],
        &[[1,1,3],[1,1,-3],[1,-1,3],[1,-1,-3],
          [-1,1,3],[-1,1,-3],[-1,-1,3],[-1,-1,-3],
          [1,3,1],[1,3,-1],[1,-3,1],[1,-3,-1],
          [-1,3,1],[-1,3,-1],[-1,-3,1],[-1,-3,-1],
          [3,1,1],[3,1,-1],[3,-1,1],[3,-1,-1],
          [-3,1,1],[-3,1,-1],[-3,-1,1],[-3,-1,-1]],
        &[[0,0,4],[0,0,-4],[0,4,0],[0,-4,0],[4,0,0],[-4,0,0]],
        &[[2,0,3],[2,0,-3],[-2,0,3],[-2,0,-3],
          [0,3,2],[0,3,-2],[0,-3,2],[0,-3,-2],
          [3,2,0],[3,-2,0],[-3,2,0],[-3,-2,0]],
        &[[1,0,4],[1,0,-4],[-1,0,4],[-1,0,-4],
          [0,4,1],[0,4,-1],[0,-4,1],[0,-4,-1],
          [4,1,0],[4,-1,0],[-4,1,0],[-4,-1,0]],
        &[[2,3,1],[2,3,-1],[2,-3,1],[2,-3,-1],
          [-2,3,1],[-2,3,-1],[-2,-3,1],[-2,-3,-1],
          [3,1,2],[3,1,-2],[3,-1,2],[3,-1,-2],
          [-3,1,2],[-3,1,-2],[-3,-1,2],[-3,-1,-2],
          [1,2,3],[1,2,-3],[1,-2,3],[1,-2,-3]],
    ];
    for group in vals {
        for v in *group {
            result.push([v[0], 0, v[1], 0, v[2], 0]);
        }
    }
    result.truncate(120);
    result
}

fn build_grd_edges(vertices: &[GrdVertex]) -> Vec<(usize, usize)> {
    let mut edges = Vec::new();
    let n = vertices.len();
    for i in 0..n {
        for j in (i+1)..n {
            let d2 = dist_sq_6(&vertices[i].coords, &vertices[j].coords);
            if d2 == 2 || d2 == 4 {
                edges.push((i, j));
            }
        }
    }
    edges
}

fn dist_sq_6(a: &[i64; 6], b: &[i64; 6]) -> i64 {
    (0..6).map(|i| { let d = a[i] - b[i]; d * d }).sum()
}

fn build_shell_connections(g3: &CanonicalG3, grd: &[GrdVertex]) -> Vec<(usize, usize)> {
    let mut connections = Vec::new();
    for (gi, gv) in grd.iter().enumerate() {
        let mut best_cortex = 0usize;
        let mut best_d = i64::MAX;
        for ci in 0..CORTEX_COUNT {
            let site = &g3.sites[ci];
            let d = site_grd_dist(site, &gv.coords);
            if d < best_d {
                best_d = d;
                best_cortex = ci;
            }
        }
        connections.push((best_cortex, gi));
    }
    connections
}

fn site_grd_dist(site: &[i32; 6], grd: &[i64; 6]) -> i64 {
    (0..6).map(|i| { let d = site[i] as i64 - grd[i]; d * d }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert_eq!(COMPOUND_NODE_COUNT, 524);
        assert_eq!(GDUAL_CORTEX, 498);
        assert_eq!(GDUAL_MONOPOLES, 88);
        assert_eq!(GDUAL_TOTAL, 586);
    }

    #[test]
    fn test_grd_vertex_count() {
        let verts = build_grd_120();
        assert_eq!(verts.len(), GRD_VERTEX_COUNT);
    }

    #[test]
    fn test_grd_edges_exist() {
        let verts = build_grd_120();
        let edges = build_grd_edges(&verts);
        assert!(edges.len() >= 50, "Expected edges, got {}", edges.len());
    }

    #[test]
    fn test_compound_build() {
        let g3 = CanonicalG3::load_embedded();
        let compound = GrdCompound::build(g3);
        assert_eq!(compound.node_count(), 524);
        assert_eq!(compound.g3_edge_count(), 2150);
        assert!(compound.grd_internal_edge_count() > 0);
        assert_eq!(compound.shell_edge_count(), GRD_VERTEX_COUNT);
    }

    #[test]
    fn test_compound_adj_symmetric() {
        let g3 = CanonicalG3::load_embedded();
        let compound = GrdCompound::build(g3);
        for e in &compound.compound_edges {
            assert!(compound.compound_adj[e.src].iter().any(|&(d, _)| d == e.dst));
            assert!(compound.compound_adj[e.dst].iter().any(|&(d, _)| d == e.src));
        }
    }
}
