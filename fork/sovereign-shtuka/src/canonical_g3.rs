//! Canonical G(3) graph loader.
use crate::zfractional4::R;
use num_bigint::BigInt;

pub const CORTEX_COUNT: usize = 378;
pub const MONOPOLE_COUNT: usize = 26;
pub const NODE_COUNT: usize = 404;
pub const EDGE_COUNT: usize = 2150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind { Unit, Short, Bridge, Corridor }

#[derive(Clone, Debug)]
pub struct TypedEdge { pub src: usize, pub dst: usize, pub kind: EdgeKind }

#[derive(Clone, Debug)]
pub struct CanonicalG3 {
    pub sites: Vec<[i32; 6]>,
    pub poles: Vec<[i32; 3]>,
    pub edges: Vec<TypedEdge>,
    pub adj: Vec<Vec<(usize, EdgeKind)>>,
    pub node_fibers: Vec<R>,
}

impl CanonicalG3 {
    pub fn from_json(json: &str) -> Self {
        let sites = parse_sites(json);
        let poles = parse_poles(json);
        let edges = parse_edges(json);
        assert_eq!(sites.len(), CORTEX_COUNT);
        assert_eq!(poles.len(), MONOPOLE_COUNT);
        assert_eq!(edges.len(), EDGE_COUNT);
        let mut adj = vec![Vec::new(); NODE_COUNT];
        for e in &edges {
            adj[e.src].push((e.dst, e.kind));
            adj[e.dst].push((e.src, e.kind));
        }
        let node_fibers = vec![R::zero(); NODE_COUNT];
        CanonicalG3 { sites, poles, edges, adj, node_fibers }
    }

    pub fn load_embedded() -> Self {
        let json = include_str!("../data/g3_control_2150.json");
        Self::from_json(json)
    }

    pub fn is_monopole(idx: usize) -> bool { idx >= CORTEX_COUNT }
    pub fn inject(&mut self, node: usize, value: R) { self.node_fibers[node] = value; }
    pub fn reset_fibers(&mut self) { for f in &mut self.node_fibers { *f = R::zero(); } }

    pub fn jacobi_sweep(&mut self) {
        let old = self.node_fibers.clone();
        let mut nf = vec![R::zero(); NODE_COUNT];
        for i in 0..NODE_COUNT {
            let mut sum = R::zero();
            for &(j, kind) in &self.adj[i] {
                sum = sum + transport(&old[j], kind);
            }
            nf[i] = old[i].clone() + sum;
        }
        self.node_fibers = nf;
    }

    pub fn propagate(&mut self, sweeps: usize) {
        for _ in 0..sweeps { self.jacobi_sweep(); }
    }

    pub fn extract_monopole_fibers(&self) -> Vec<R> {
        (CORTEX_COUNT..NODE_COUNT).map(|i| self.node_fibers[i].clone()).collect()
    }

    pub fn nonzero_monopoles(&self) -> Vec<(usize, R)> {
        self.extract_monopole_fibers().into_iter().enumerate()
            .filter(|(_, r)| *r != R::zero()).collect()
    }

    pub fn edge_type_counts(&self) -> (usize, usize, usize, usize) {
        let (mut u, mut s, mut b, mut c) = (0, 0, 0, 0);
        for e in &self.edges {
            match e.kind {
                EdgeKind::Unit => u += 1, EdgeKind::Short => s += 1,
                EdgeKind::Bridge => b += 1, EdgeKind::Corridor => c += 1,
            }
        }
        (u, s, b, c)
    }

    pub fn degree_stats(&self) -> (usize, usize, f64) {
        let min = self.adj.iter().map(|a| a.len()).min().unwrap_or(0);
        let max = self.adj.iter().map(|a| a.len()).max().unwrap_or(0);
        let avg = self.adj.iter().map(|a| a.len()).sum::<usize>() as f64 / NODE_COUNT as f64;
        (min, max, avg)
    }
}

pub fn transport(value: &R, kind: EdgeKind) -> R {
    match kind {
        EdgeKind::Unit => apply_symplectic_p(value),
        EdgeKind::Short | EdgeKind::Corridor => value.clone(),
        EdgeKind::Bridge => apply_sigma_phi(value),
    }
}

fn apply_symplectic_p(r: &R) -> R {
    R([r.0[1].clone(), r.0[0].clone(), r.0[3].clone(), r.0[2].clone()])
}

fn apply_sigma_phi(r: &R) -> R {
    let (a, b, c, d) = (&r.0[0], &r.0[1], &r.0[2], &r.0[3]);
    R([a + b, -b.clone(), c + d, -d.clone()])
}

fn find_array_start(json: &str, key: &str) -> usize {
    let pat = format!("\"{}\"", key);
    let pos = json.find(&pat).expect("key not found");
    let after = pos + pat.len();
    let bracket = json[after..].find('[').expect("no [") + after;
    bracket
}

fn parse_number_array(json: &str, start: usize) -> (Vec<i32>, usize) {
    let open = json[start..].find('[').expect("no [") + start;
    let mut pos = open + 1;
    let mut nums = Vec::new();
    loop {
        while pos < json.len() && (json.as_bytes()[pos] == b' ' || json.as_bytes()[pos] == b'\n') { pos += 1; }
        if json.as_bytes()[pos] == b']' { return (nums, pos + 1); }
        if json.as_bytes()[pos] == b',' { pos += 1; continue; }
        let end = json[pos..].find(|c: char| c == ',' || c == ']').unwrap() + pos;
        nums.push(json[pos..end].trim().parse().expect("bad number"));
        pos = end;
    }
}

fn parse_sites(json: &str) -> Vec<[i32; 6]> {
    let open = find_array_start(json, "sites");
    let mut pos = open + 1;
    let mut sites = Vec::new();
    loop {
        while pos < json.len() && (json.as_bytes()[pos] == b' ' || json.as_bytes()[pos] == b',' || json.as_bytes()[pos] == b'\n') { pos += 1; }
        if json.as_bytes()[pos] == b']' { break; }
        let (nums, next) = parse_number_array(json, pos);
        assert_eq!(nums.len(), 6);
        sites.push([nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]]);
        pos = next;
    }
    sites
}

fn parse_poles(json: &str) -> Vec<[i32; 3]> {
    let open = find_array_start(json, "poles");
    let mut pos = open + 1;
    let mut poles = Vec::new();
    loop {
        while pos < json.len() && (json.as_bytes()[pos] == b' ' || json.as_bytes()[pos] == b',' || json.as_bytes()[pos] == b'\n') { pos += 1; }
        if json.as_bytes()[pos] == b']' { break; }
        let (nums, next) = parse_number_array(json, pos);
        assert_eq!(nums.len(), 3);
        poles.push([nums[0], nums[1], nums[2]]);
        pos = next;
    }
    poles
}

fn parse_edges(json: &str) -> Vec<TypedEdge> {
    let open = find_array_start(json, "edges");
    let mut pos = open + 1;
    let mut edges = Vec::new();
    loop {
        while pos < json.len() && (json.as_bytes()[pos] == b' ' || json.as_bytes()[pos] == b',' || json.as_bytes()[pos] == b'\n') { pos += 1; }
        if pos >= json.len() || json.as_bytes()[pos] == b']' { break; }
        if json.as_bytes()[pos] != b'[' { pos += 1; continue; }
        pos += 1;
        let c1 = json[pos..].find(',').unwrap() + pos;
        let src: usize = json[pos..c1].trim().parse().unwrap();
        pos = c1 + 1;
        let c2 = json[pos..].find(',').unwrap() + pos;
        let dst: usize = json[pos..c2].trim().parse().unwrap();
        pos = c2 + 1;
        let q1 = json[pos..].find('"').unwrap() + pos;
        let q2 = json[q1+1..].find('"').unwrap() + q1 + 1;
        let kind = match &json[q1+1..q2] {
            "unit" => EdgeKind::Unit, "short" => EdgeKind::Short,
            "bridge" => EdgeKind::Bridge, "corridor" => EdgeKind::Corridor,
            s => panic!("unknown edge type: {}", s),
        };
        let close = json[q2..].find(']').unwrap() + q2;
        pos = close + 1;
        edges.push(TypedEdge { src, dst, kind });
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load() {
        let g = CanonicalG3::load_embedded();
        assert_eq!(g.sites.len(), CORTEX_COUNT);
        assert_eq!(g.poles.len(), MONOPOLE_COUNT);
        assert_eq!(g.edges.len(), EDGE_COUNT);
    }

    #[test]
    fn test_edge_counts() {
        let g = CanonicalG3::load_embedded();
        assert_eq!(g.edge_type_counts(), (978, 818, 282, 72));
    }

    #[test]
    fn test_adj_symmetry() {
        let g = CanonicalG3::load_embedded();
        for e in &g.edges {
            assert!(g.adj[e.src].iter().any(|&(d, k)| d == e.dst && k == e.kind));
            assert!(g.adj[e.dst].iter().any(|&(d, k)| d == e.src && k == e.kind));
        }
    }

    #[test]
    fn test_degrees() {
        let g = CanonicalG3::load_embedded();
        let (mn, mx, avg) = g.degree_stats();
        assert!(mn >= 3 && mx <= 30 && avg > 8.0 && avg < 15.0);
    }

    #[test]
    fn test_monopole_conn() {
        let g = CanonicalG3::load_embedded();
        for m in CORTEX_COUNT..NODE_COUNT {
            assert!(g.adj[m].iter().any(|&(_, k)| k == EdgeKind::Bridge || k == EdgeKind::Corridor));
        }
    }

    #[test]
    fn test_p_involution() {
        let v = R::new(3, 5, 7, 11);
        assert_eq!(apply_symplectic_p(&apply_symplectic_p(&v)), v);
    }

    #[test]
    fn test_sigma_phi_involution() {
        let v = R::new(3, 5, 7, 11);
        assert_eq!(apply_sigma_phi(&apply_sigma_phi(&v)), v);
    }

    #[test]
    fn test_propagation() {
        let mut g = CanonicalG3::load_embedded();
        g.inject(0, R::new(100, 0, 0, 0));
        g.propagate(3);
        assert!(!g.nonzero_monopoles().is_empty());
    }

    #[test]
    fn test_corridor_mono_only() {
        let g = CanonicalG3::load_embedded();
        for e in &g.edges {
            if e.kind == EdgeKind::Corridor {
                assert!(e.src >= CORTEX_COUNT && e.dst >= CORTEX_COUNT);
            }
        }
    }

    #[test]
    fn test_bridge_boundary() {
        let g = CanonicalG3::load_embedded();
        for e in &g.edges {
            if e.kind == EdgeKind::Bridge {
                assert!(e.src >= CORTEX_COUNT || e.dst >= CORTEX_COUNT);
            }
        }
    }
}
