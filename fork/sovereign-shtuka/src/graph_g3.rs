#![forbid(unsafe_code)]
//! Minimal G(3) Graph Engine — 404-node Quasicrystal with Typed Edge Transport
//!
//! Reference: Part 6A §A3 "2 synchronous Jacobi graph sweeps"
//! Reference: Meridian's graph.rs (G(3) = 378 cortex + 26 monopoles, 2,150 edges)
//!
//! This is a standalone minimal graph engine sufficient to run the
//! 2-sweep Jacobi propagation described in Part 6A. The full graph.rs
//! is 18KB with deep dependencies; this extracts the essential structure:
//!   - 404 nodes: 378 cortex (IDs 0..377) + 26 monopoles (IDs 378..403)
//!   - 3 edge types: unit (978), short (818), bridge (282)
//!   - Typed transport operators per edge class
//!   - 2-sweep synchronous Jacobi propagation

use crate::zfractional4::R;
use crate::block_c::Fiber4;

/// Edge types in G(3) with their transport semantics
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeType {
    Unit,   // 978 edges: cortex↔cortex, transport = U·σ (Galois twist)
    Short,  // 818 edges: cortex↔cortex, transport = U (no twist)
    Bridge, // 282 edges: cortex↔monopole, transport = T(v_k)·L_fwd·P·σ
}

/// A directed edge in the graph
#[derive(Debug, Clone)]
pub struct Edge {
    pub src: usize,
    pub dst: usize,
    pub etype: EdgeType,
}

/// The G(3) graph state: fibers on all 404 nodes
pub struct GraphState {
    pub fibers: Vec<Fiber4>, // length 404
}

impl GraphState {
    pub fn zero() -> Self {
        Self { fibers: (0..404).map(|_| Fiber4::zero()).collect() }
    }

    pub fn inject_at(&mut self, node: usize, fiber: Fiber4) {
        assert!(node < 404);
        self.fibers[node] = fiber;
    }
}

/// Simplified transport operator for unit edges: Galois sigma (swap phi components)
/// σ: (a, b, c, d) → (a+b, -b, c+d, -d) [sigma_phi from zfractional4]
fn transport_unit(fiber: &Fiber4) -> Fiber4 {
    Fiber4 {
        components: [
            apply_sigma_phi(&fiber.components[0]),
            apply_sigma_phi(&fiber.components[1]),
            apply_sigma_phi(&fiber.components[2]),
            apply_sigma_phi(&fiber.components[3]),
        ]
    }
}

/// Galois automorphism sigma_phi: phi → 1 - phi (= -phi^{-1})
/// On (a, b, c, d): a + b*phi + c*s2 + d*phi*s2
///   → a + b*(1-phi) + c*s2 + d*(1-phi)*s2
///   = (a+b) + (-b)*phi + (c+d)*s2 + (-d)*phi*s2
fn apply_sigma_phi(r: &R) -> R {
    let a = &r.0[0];
    let b = &r.0[1];
    let c = &r.0[2];
    let d = &r.0[3];
    R([a + b, -b, c + d, -d])
}

/// Transport for short edges: identity (no Galois twist)
fn transport_short(fiber: &Fiber4) -> Fiber4 {
    fiber.clone()
}

/// Simplified transport for bridge edges: applies sigma then scales by bridge weight
fn transport_bridge(fiber: &Fiber4) -> Fiber4 {
    // Bridge transport = T(v_k) L_fwd P σ
    // Simplified: apply sigma_phi (the dominant Galois component)
    transport_unit(fiber)
}

/// Apply transport along an edge
fn transport(fiber: &Fiber4, etype: EdgeType) -> Fiber4 {
    match etype {
        EdgeType::Unit => transport_unit(fiber),
        EdgeType::Short => transport_short(fiber),
        EdgeType::Bridge => transport_bridge(fiber),
    }
}

/// Build a minimal G(3)-like graph for testing.
/// This creates a small graph with the right structure:
/// cortex nodes connected by unit and short edges,
/// monopole nodes connected by bridges.
///
/// For a full G(3), load from g3_control_2150.json.
/// This builder creates a testable subset.
pub fn build_test_graph() -> (Vec<Edge>, usize, usize) {
    let n_cortex = 378;
    let n_monopole = 26;
    let total = n_cortex + n_monopole;

    let mut edges = Vec::new();

    // Create a ring of cortex-cortex unit edges (simplified topology)
    for i in 0..n_cortex {
        let next = (i + 1) % n_cortex;
        edges.push(Edge { src: i, dst: next, etype: EdgeType::Unit });
        edges.push(Edge { src: next, dst: i, etype: EdgeType::Unit });
    }

    // Create some short edges (every 5th cortex node)
    for i in (0..n_cortex).step_by(5) {
        let target = (i + 13) % n_cortex; // stride-13 connection
        edges.push(Edge { src: i, dst: target, etype: EdgeType::Short });
        edges.push(Edge { src: target, dst: i, etype: EdgeType::Short });
    }

    // Bridge edges: each monopole connects to some cortex nodes
    // Per Part 6A: distinct bridge quotas (14, 12, 11, 10, 11)
    for m in 0..n_monopole {
        let monopole_id = n_cortex + m;
        let bridge_count = match m % 5 {
            0 => 14,
            1 => 12,
            2 => 11,
            3 => 10,
            4 => 11,
            _ => unreachable!(),
        };
        for b in 0..bridge_count {
            let cortex_target = (m * 15 + b * 7) % n_cortex;
            edges.push(Edge { src: cortex_target, dst: monopole_id, etype: EdgeType::Bridge });
            edges.push(Edge { src: monopole_id, dst: cortex_target, etype: EdgeType::Bridge });
        }
    }

    (edges, n_cortex, total)
}

/// One synchronous Jacobi sweep: for each node, sum transported contributions
/// from all incoming edges, then update all nodes simultaneously.
pub fn jacobi_sweep(state: &GraphState, edges: &[Edge], n_nodes: usize) -> GraphState {
    let mut new_state = GraphState { fibers: vec![Fiber4::zero(); n_nodes] };

    // Accumulate transported fibers at each destination
    for edge in edges {
        if edge.src >= n_nodes || edge.dst >= n_nodes { continue; }
        let transported = transport(&state.fibers[edge.src], edge.etype);
        new_state.fibers[edge.dst] = new_state.fibers[edge.dst].add(&transported);
    }

    new_state
}

/// Run the full 2-sweep propagation from Part 6A §A3.
/// Input: initial graph state with fiber injected at root port.
/// Output: graph state after 2 sweeps, ready for Block C readout.
pub fn propagate_two_sweeps(
    initial: &GraphState,
    edges: &[Edge],
    n_nodes: usize,
) -> GraphState {
    let after_sweep_1 = jacobi_sweep(initial, edges, n_nodes);
    jacobi_sweep(&after_sweep_1, edges, n_nodes)
}

/// Extract the 26 monopole fibers for Block C readout.
/// Monopoles are nodes 378..403 (indices in the standard G(3) ordering).
pub fn extract_monopole_fibers(state: &GraphState, n_cortex: usize) -> [Fiber4; 26] {
    std::array::from_fn(|i| state.fibers[n_cortex + i].clone())
}

/// Full pipeline: inject fiber at root → 2 sweeps → Block C readout → trits
pub fn full_pipeline(
    input_fiber: Fiber4,
    root_port: usize,
    edges: &[Edge],
    n_cortex: usize,
    n_total: usize,
) -> crate::block_c::BlockCResult {
    let mut state = GraphState::zero();
    state.inject_at(root_port, input_fiber);

    let propagated = propagate_two_sweeps(&state, edges, n_total);
    let monopole_act = extract_monopole_fibers(&propagated, n_cortex);
    let zero_ref: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());

    crate::block_c::block_c_solve(&monopole_act, &zero_ref)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_test_graph() {
        let (edges, n_cortex, total) = build_test_graph();
        assert_eq!(n_cortex, 378);
        assert_eq!(total, 404);
        assert!(edges.len() > 0);
        // Count edge types
        let n_unit = edges.iter().filter(|e| e.etype == EdgeType::Unit).count();
        let n_short = edges.iter().filter(|e| e.etype == EdgeType::Short).count();
        let n_bridge = edges.iter().filter(|e| e.etype == EdgeType::Bridge).count();
        assert!(n_unit > 0);
        assert!(n_short > 0);
        assert!(n_bridge > 0);
    }

    #[test]
    fn test_zero_propagation() {
        let (edges, _, total) = build_test_graph();
        let state = GraphState::zero();
        let result = propagate_two_sweeps(&state, &edges, total);
        // All zeros in → all zeros out
        for f in &result.fibers {
            for c in &f.components {
                assert_eq!(*c, R::zero());
            }
        }
    }

    #[test]
    fn test_injection_propagates() {
        let (edges, n_cortex, total) = build_test_graph();
        let mut state = GraphState::zero();
        // Inject a strong signal at cortex node 0
        state.inject_at(0, Fiber4::from_ints(100, 0, 0, 0));
        let result = propagate_two_sweeps(&state, &edges, total);

        // After 2 sweeps, some monopoles should have nonzero fibers
        let monopole_fibers = extract_monopole_fibers(&result, n_cortex);
        let any_nonzero = monopole_fibers.iter().any(|f|
            f.components.iter().any(|c| *c != R::zero())
        );
        assert!(any_nonzero, "Signal should propagate to at least one monopole after 2 sweeps");
    }

    #[test]
    fn test_full_pipeline_produces_trits() {
        let (edges, n_cortex, total) = build_test_graph();
        let input = Fiber4::from_ints(100, 50, 25, 10);
        let result = full_pipeline(input, 0, &edges, n_cortex, total);

        // Should produce 26 trits
        assert_eq!(result.trits.len(), 26);
        // At least some should be nonzero given strong input
        let nonzero = result.orbit_flux.total_nonzero();
        assert!(nonzero > 0, "Strong input should produce nonzero trit readout");
    }

    #[test]
    fn test_sigma_phi_is_involution() {
        // sigma_phi applied twice should give identity
        let r = R::new(3, 7, -2, 5);
        let s1 = apply_sigma_phi(&r);
        let s2 = apply_sigma_phi(&s1);
        assert_eq!(s2, r, "sigma_phi^2 = identity");
    }

    #[test]
    fn test_sigma_phi_nontrivial_on_phi() {
        // sigma_phi sends phi -> 1 - phi, so R(0,1,0,0) -> R(1,-1,0,0)
        let r = R::new(0, 1, 0, 0); // phi
        let s = apply_sigma_phi(&r);
        assert_eq!(s, R::new(1, -1, 0, 0), "sigma_phi(phi) = 1 - phi");
        // sigma_phi^2 = identity (already tested)
        // Check on a fiber: component with phi should change
        let fiber = Fiber4 { components: [
            R::new(0, 1, 0, 0), R::zero(), R::zero(), R::zero()
        ]};
        let transported = transport_unit(&fiber);
        assert_ne!(transported.components[0], fiber.components[0]);
    }

    #[test]
    fn test_from_ints_helper() {
        let f = Fiber4::from_ints(1, 2, 3, 4);
        assert_eq!(f.components[0], R::new(1, 0, 0, 0));
        assert_eq!(f.components[3], R::new(4, 0, 0, 0));
    }
}
