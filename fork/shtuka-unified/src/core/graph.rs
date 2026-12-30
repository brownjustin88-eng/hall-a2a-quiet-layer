//! L1: Canonical Q29 G(3) Topology, Q37 Exact 26-Pole Table, Exact 4,300-Edge
//! Semilinear Transport (fixing ALL defects in logos_core.rs), Hecke T_5/T_47,
//! 336-tick SL(2,7) Clock, and Star/Edge-Ablation Causal Interventions.

use crate::ring::{fiber_sigma, sha256, Fiber, R};
use std::array::from_fn;
use std::collections::{BTreeMap, VecDeque};
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    Unit,
    Short,
    Bridge,
    Corridor,
}

#[derive(Debug, Clone)]
pub struct PoleMeta {
    pub id: usize,      // 378..=403
    pub k: usize,       // original Q23 index
    pub pos_3d: [i64; 3],
    pub prime: i64,     // 2, 3, 7, 47
    pub winding: [i64; 4],
    pub shift: i64,     // mod 42
    pub quota: usize,   // bridge count
}

#[derive(Debug, Clone)]
pub struct GraphG3 {
    pub n_cortex: usize, // 378
    pub n_poles: usize,  // 26
    pub adj: Vec<Vec<(usize, EdgeKind)>>,
    pub edges: Vec<(usize, usize, EdgeKind)>,
    pub edge_map: BTreeMap<(usize, usize), EdgeKind>,
    pub poles: Vec<PoleMeta>, // indexed by pole_id - 378 (0..26)
    pub digest: [u8; 32],
    pub name: String,
}

impl GraphG3 {
    /// Load canonical frozen Q29 (g3_control_2150.json) + Q37_poles.json without external JSON deps.
    pub fn load_canonical(g3_json_path: &str, q37_json_path: &str) -> Result<Self, String> {
        let g3_bytes = fs::read(g3_json_path).map_err(|e| format!("read {}: {}", g3_json_path, e))?;
        let digest = sha256(&g3_bytes);
        let g3_str = String::from_utf8(g3_bytes).map_err(|e| e.to_string())?;
        let edges = parse_g3_edges(&g3_str)?;

        let q37_str = fs::read_to_string(q37_json_path).map_err(|e| format!("read {}: {}", q37_json_path, e))?;
        let poles = parse_q37_poles(&q37_str)?;
        if poles.len() != 26 {
            return Err(format!("expected 26 poles, got {}", poles.len()));
        }

        let mut g = Self::from_edges_and_poles("Q29_canonical".into(), edges, poles);
        g.digest = digest;
        Ok(g)
    }

    pub fn from_edges_and_poles(name: String, edges: Vec<(usize, usize, EdgeKind)>, mut poles: Vec<PoleMeta>) -> Self {
        poles.sort_by_key(|p| p.id);
        let n_cortex = 378usize;
        let n_poles = 26usize;
        let total = n_cortex + n_poles;
        let mut adj = vec![Vec::new(); total];
        let mut edge_map = BTreeMap::new();
        for &(u, v, kind) in &edges {
            assert!(u < v && v < total);
            edge_map.insert((u, v), kind);
            adj[u].push((v, kind));
            adj[v].push((u, kind));
        }
        for nbrs in &mut adj {
            nbrs.sort_by_key(|&(nb, _)| nb);
        }
        // Compute topology digest from canonical edge list
        let mut buf = Vec::new();
        for &(u, v, kind) in &edges {
            buf.extend_from_slice(&(u as u32).to_le_bytes());
            buf.extend_from_slice(&(v as u32).to_le_bytes());
            buf.push(match kind {
                EdgeKind::Unit => 1,
                EdgeKind::Short => 2,
                EdgeKind::Bridge => 3,
                EdgeKind::Corridor => 4,
            });
        }
        let digest = sha256(&buf);
        Self {
            n_cortex,
            n_poles,
            adj,
            edges,
            edge_map,
            poles,
            digest,
            name,
        }
    }

    /// Build Astra's 403-edge Star Intervention control (0 linked to 1..403).
    pub fn make_star_intervention(&self) -> Self {
        let mut edges = Vec::with_capacity(403);
        for i in 1..404 {
            let kind = if i < 378 { EdgeKind::Unit } else { EdgeKind::Bridge };
            edges.push((0, i, kind));
        }
        Self::from_edges_and_poles("Star_403_intervention".into(), edges, self.poles.clone())
    }

    /// Build an edge-ablated copy of this graph (removing undirected edge {a, b}).
    pub fn without_edge(&self, a: usize, b: usize) -> Self {
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        let edges: Vec<_> = self.edges.iter().copied().filter(|&(u, v, _)| !(u == lo && v == hi)).collect();
        Self::from_edges_and_poles(format!("{}_no_{}_{}", self.name, lo, hi), edges, self.poles.clone())
    }

    pub fn pole(&self, node_id: usize) -> &PoleMeta {
        &self.poles[node_id - self.n_cortex]
    }

    pub fn edge_kind(&self, u: usize, v: usize) -> Option<EdgeKind> {
        let (lo, hi) = if u < v { (u, v) } else { (v, u) };
        self.edge_map.get(&(lo, hi)).copied()
    }

    /// Shortest path in BFS (optionally restricted to Unit edges only, e.g., D02 0->2->29->28).
    pub fn shortest_path(&self, start: usize, end: usize, unit_only: bool) -> Option<Vec<usize>> {
        let mut pred = vec![usize::MAX; self.adj.len()];
        let mut q = VecDeque::from([start]);
        pred[start] = start;
        while let Some(u) = q.pop_front() {
            if u == end {
                break;
            }
            for &(v, kind) in &self.adj[u] {
                if unit_only && kind != EdgeKind::Unit {
                    continue;
                }
                if pred[v] == usize::MAX {
                    pred[v] = u;
                    q.push_back(v);
                }
            }
        }
        if pred[end] == usize::MAX {
            return None;
        }
        let mut path = vec![end];
        while *path.last().unwrap() != start {
            path.push(pred[*path.last().unwrap()]);
        }
        path.reverse();
        Some(path)
    }

    pub fn edge_counts(&self) -> (usize, usize, usize, usize) {
        let (mut u, mut s, mut b, mut c) = (0, 0, 0, 0);
        for &(_, _, k) in &self.edges {
            match k {
                EdgeKind::Unit => u += 1,
                EdgeKind::Short => s += 1,
                EdgeKind::Bridge => b += 1,
                EdgeKind::Corridor => c += 1,
            }
        }
        (u, s, b, c)
    }
}

// =========================================================================
// Exact Symplectic & Semilinear Transport Operators over R = Z[phi, sqrt(2)]
// =========================================================================

/// Signed symplectic permutation P(x1,x2,x3,x4) = (x1, x4, x3, -x2), P^T J P = J.
pub fn apply_p(x: &Fiber) -> Fiber {
    [x[0].clone(), x[3].clone(), x[2].clone(), x[1].neg()]
}

/// Exact inverse P^(-1)(y1,y2,y3,y4) = (y1, -y4, y3, y2).
pub fn apply_p_inv(x: &Fiber) -> Fiber {
    [x[0].clone(), x[3].neg(), x[2].clone(), x[1].clone()]
}

/// Core unimodular diagonal scaling U = diag(a, b, b, a), a = phi^8, b = phi^(-8).
pub fn apply_u(x: &Fiber, inv: bool) -> Fiber {
    let a = R::core();
    let b = R::core_inv();
    let (r0, r1) = if inv { (&b, &a) } else { (&a, &b) };
    [x[0].mul(r0), x[1].mul(r1), x[2].mul(r1), x[3].mul(r0)]
}

/// Polarized H = P U P^(-1) = diag(a, a, b, b) (commutes identically with T_5 and T_47!).
pub fn apply_h(x: &Fiber) -> Fiber {
    apply_p(&apply_u(&apply_p_inv(x), false))
}

/// Forward/inverse symplectic shear L(sgn * Omega_fwd) = [[I_2, sgn * Omega_fwd], [0, I_2]].
/// Uses TRUE Omega_fwd = [[13+21*phi, (phi-1)*sqrt(2)], [(phi-1)*sqrt(2), 34-21*phi]],
/// fixing logos_core.rs bug which used Omega_inv!
pub fn apply_l_fwd(x: &Fiber, sgn: i64) -> Fiber {
    let a = R::core();
    let b = R::core_inv();
    let q = R::q_off();
    let dx0 = a.mul(&x[2]).add(&q.mul(&x[3])).scale(sgn);
    let dx1 = q.mul(&x[2]).add(&b.mul(&x[3])).scale(sgn);
    [x[0].add(&dx0), x[1].add(&dx1), x[2].clone(), x[3].clone()]
}

/// Exact symplectic transvection T(v) = I_4 + sgn * v * (v^T J), J = [[0, I], [-I, 0]].
/// Note: T_inv(v) is sgn = -1 (NOT T(-v) == T(v)!).
pub fn apply_dehn(x: &Fiber, v: [i64; 4], sgn: i64) -> Fiber {
    // v^T J = (-v[2], -v[3], v[0], v[1])
    let dot = x[0]
        .scale(-v[2])
        .add(&x[1].scale(-v[3]))
        .add(&x[2].scale(v[0]))
        .add(&x[3].scale(v[1]));
    from_fn(|i| x[i].add(&dot.scale(sgn * v[i])))
}

/// Polarized Hecke operators T_5 (T_5^2 = 5 I, multiplier -5 J) and T_47 (T_47^2 = 47 I, multiplier +47 J).
pub fn apply_hecke(x: &Fiber, p: i64) -> Fiber {
    let s5 = R::sqrt5();
    let s2 = R::sqrt2();
    match p {
        5 => [
            s5.mul(&x[0]),
            s5.mul(&x[1]),
            s5.mul(&x[2]).neg(),
            s5.mul(&x[3]).neg(),
        ],
        47 => {
            let s5_3 = s5.scale(3);
            let s5_m3 = s5.scale(-3);
            [
                s5_3.mul(&x[0]).add(&s2.mul(&x[1])),
                s2.mul(&x[0]).add(&s5_m3.mul(&x[1])),
                s5_3.mul(&x[2]).add(&s2.mul(&x[3])),
                s2.mul(&x[2]).add(&s5_m3.mul(&x[3])),
            ]
        }
        _ => panic!("unsupported Hecke prime {}", p),
    }
}

/// Canonical directed edge transport P_{u -> v} + exact mod-42 clock shift.
/// Canonical orientation is lo < hi:
///   Unit:     fwd = U o sigma (+7),                   rev = sigma o U^-1 (-7)
///   Short:    fwd = U (+14),                          rev = U^-1 (-14)
///   Bridge:   fwd = T(v_k) L(+Omega_fwd) P o sigma (+shift_k),
///             rev = sigma o P^-1 L(-Omega_fwd) T^-1(v_k) (-shift_k)
///   Corridor: fwd = T(v_b) L(-Omega_fwd) T^-1(v_a) (+(shift_b - shift_a)),
///             rev = T(v_a) L(+Omega_fwd) T^-1(v_b) (-(shift_b - shift_a))
pub fn transport_edge(g: &GraphG3, u: usize, v: usize, x: &Fiber) -> (Fiber, i64) {
    let kind = g.edge_kind(u, v).unwrap_or_else(|| panic!("missing edge {} -> {}", u, v));
    let forward = u < v;
    let (lo, hi) = if forward { (u, v) } else { (v, u) };
    match kind {
        EdgeKind::Unit => {
            if forward {
                (apply_u(&fiber_sigma(x), false), 7)
            } else {
                (fiber_sigma(&apply_u(x, true)), -7)
            }
        }
        EdgeKind::Short => {
            if forward {
                (apply_u(x, false), 14)
            } else {
                (apply_u(x, true), -14)
            }
        }
        EdgeKind::Bridge => {
            let pm = g.pole(hi);
            if forward {
                let s = fiber_sigma(x);
                let p = apply_p(&s);
                let l = apply_l_fwd(&p, 1);
                (apply_dehn(&l, pm.winding, 1), pm.shift)
            } else {
                let ti = apply_dehn(x, pm.winding, -1);
                let li = apply_l_fwd(&ti, -1);
                let pi = apply_p_inv(&li);
                (fiber_sigma(&pi), -pm.shift)
            }
        }
        EdgeKind::Corridor => {
            let pa = g.pole(lo);
            let pb = g.pole(hi);
            let dtheta = (pb.shift - pa.shift).rem_euclid(42);
            if forward {
                let t1 = apply_dehn(x, pa.winding, -1);
                let l = apply_l_fwd(&t1, -1);
                (apply_dehn(&l, pb.winding, 1), dtheta)
            } else {
                let t1 = apply_dehn(x, pb.winding, -1);
                let l = apply_l_fwd(&t1, 1);
                (apply_dehn(&l, pa.winding, 1), -dtheta)
            }
        }
    }
}

/// Transport a fiber along a node path, returning (final_fiber, total_mod42_shift).
pub fn transport_path(g: &GraphG3, path: &[usize], start: &Fiber) -> (Fiber, i64) {
    let mut cur = start.clone();
    let mut theta: i64 = 0;
    for w in path.windows(2) {
        let (next, dt) = transport_edge(g, w[0], w[1], &cur);
        cur = next;
        theta = (theta + dt).rem_euclid(42);
    }
    (cur, theta)
}

/// Linear bridge coupling block B_{u->m} = T(v_m) * L(+Omega_fwd) * P (without sigma)
/// and its exact transpose adjoint B^T = P^T * L^T * T^T for Block C C_int^T Psi_act.
pub fn apply_bridge_linear_adjoint(x: &Fiber, v: [i64; 4]) -> Fiber {
    // T(v)^T = I + J^T v v^T = I - J v v^T, where J v = (v2, v3, -v0, -v1).
    let dot_v = x[0]
        .scale(v[0])
        .add(&x[1].scale(v[1]))
        .add(&x[2].scale(v[2]))
        .add(&x[3].scale(v[3]));
    let jv = [v[2], v[3], -v[0], -v[1]];
    let t1: Fiber = from_fn(|i| x[i].sub(&dot_v.scale(jv[i])));

    // L_fwd^T = [[I, 0], [Omega_fwd^T, I]] (Omega_fwd is symmetric!)
    let a = R::core();
    let b = R::core_inv();
    let q = R::q_off();
    let l_t: Fiber = [
        t1[0].clone(),
        t1[1].clone(),
        t1[2].add(&a.mul(&t1[0])).add(&q.mul(&t1[1])),
        t1[3].add(&q.mul(&t1[0])).add(&b.mul(&t1[1])),
    ];

    // P^T = P^(-1)
    apply_p_inv(&l_t)
}

/// C01: Exact 336-tick SL(2,7) master clock with subdivisions (42, 48), spin parity, and monotone w.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MasterClock {
    pub total_ticks: u64,
    pub tick_336: u16,
    pub conductor_42: u8,
    pub subdivision_48: u8,
    pub spin_parity: u8,
    pub cumulative_w: i64,
}

impl MasterClock {
    pub fn advance(&mut self, delta_w: i64) {
        self.total_ticks += 1;
        self.tick_336 = (self.total_ticks % 336) as u16;
        self.conductor_42 = (self.total_ticks % 42) as u8;
        self.subdivision_48 = (self.total_ticks % 48) as u8;
        self.spin_parity = (self.total_ticks % 2) as u8;
        self.cumulative_w += delta_w;
    }

    pub fn reset_clock_only(&mut self) {
        // Probe 2 (Q55): resets periodic clock registers ONLY, leaving cumulative_w & Stage 5 intact.
        self.tick_336 = 0;
        self.conductor_42 = 0;
        self.subdivision_48 = 0;
        self.spin_parity = 0;
    }
}

// =========================================================================
// Minimal Zero-Dependency Parsers for g3_control_2150.json & Q37_poles.json
// =========================================================================

fn parse_g3_edges(raw: &str) -> Result<Vec<(usize, usize, EdgeKind)>, String> {
    let idx = raw.find("\"edges\"").ok_or("missing \"edges\" key")?;
    let sub = &raw[idx..];
    let start = sub.find('[').ok_or("missing edges array")?;
    let bytes = sub[start..].as_bytes();
    let mut i = 1usize;
    let mut out = Vec::with_capacity(2150);
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] != b'[' && bytes[i] != b']' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b']' {
            break;
        }
        let end = sub[start + i..].find(']').ok_or("unclosed edge tuple")? + i;
        let tuple_str = &sub[start + i + 1..start + end];
        let parts: Vec<&str> = tuple_str.split(',').map(|s| s.trim()).collect();
        if parts.len() == 3 {
            let u: usize = parts[0].parse().map_err(|e| format!("u: {}", e))?;
            let v: usize = parts[1].parse().map_err(|e| format!("v: {}", e))?;
            let kstr = parts[2].trim_matches('"');
            let kind = match kstr {
                "unit" => EdgeKind::Unit,
                "short" => EdgeKind::Short,
                "bridge" => EdgeKind::Bridge,
                "corridor" => EdgeKind::Corridor,
                other => return Err(format!("unknown edge kind {}", other)),
            };
            out.push((u, v, kind));
        }
        i = end + 1;
    }
    Ok(out)
}

fn extract_i64_field(obj: &str, key: &str) -> Result<i64, String> {
    let pat = format!("\"{}\"", key);
    let p = obj.find(&pat).ok_or_else(|| format!("missing {}", pat))?;
    let after = &obj[p + pat.len()..];
    let colon = after.find(':').ok_or("missing :")?;
    let rest = after[colon + 1..].trim_start();
    let end = rest
        .find(|c: char| !(c == '-' || c.is_ascii_digit()))
        .unwrap_or(rest.len());
    rest[..end].parse().map_err(|e| format!("field {}: {}", key, e))
}

fn extract_i64_vec(obj: &str, key: &str) -> Result<Vec<i64>, String> {
    let pat = format!("\"{}\"", key);
    let p = obj.find(&pat).ok_or_else(|| format!("missing {}", pat))?;
    let after = &obj[p + pat.len()..];
    let lb = after.find('[').ok_or("missing [")?;
    let rb = after[lb..].find(']').ok_or("missing ]")? + lb;
    let inner = &after[lb + 1..rb];
    inner
        .split(',')
        .map(|s| s.trim().parse::<i64>().map_err(|e| e.to_string()))
        .collect()
}

fn parse_q37_poles(raw: &str) -> Result<Vec<PoleMeta>, String> {
    let mut out = Vec::with_capacity(26);
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 0i32;
    let mut obj_start = None;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(s) = obj_start.take() {
                            let obj = &raw[s..=i];
                            let id = extract_i64_field(obj, "id")? as usize;
                            let k = extract_i64_field(obj, "k")? as usize;
                            let prime = extract_i64_field(obj, "p")?;
                            let shift = extract_i64_field(obj, "shift")?;
                            let quota = extract_i64_field(obj, "quota")? as usize;
                            let p3 = extract_i64_vec(obj, "pos_3d")?;
                            let w4 = extract_i64_vec(obj, "winding")?;
                            out.push(PoleMeta {
                                id,
                                k,
                                pos_3d: [p3[0], p3[1], p3[2]],
                                prime,
                                winding: [w4[0], w4[1], w4[2], w4[3]],
                                shift,
                                quota,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    Ok(out)
}
