#![forbid(unsafe_code)]
//! Block C Boundary Solver — 26-Monopole Trit Readout
//!
//! Reference: Part 6A "Orla and the living resident" (Spec(Z) document, 20261229-0010)
//! Section A3-A4: Block C boundary solve and half-unit dead-band quantizer
//!
//! Implements the boundary condition solver for the G(3) quasicrystal:
//!   Block C solves: Ψ_mon = Ψ_mon^ref - B^{-1} C_int^† Ψ_act
//!   Then applies: q(D_mon Ψ_mon) ∈ {-1, 0, +1}^26
//!
//! The 26 monopole nodes sit on the Disdyakis Dodecahedron (see disdyakis.rs)
//! in three orbits: 6 axial (deg 8), 8 cubic (deg 6), 12 rhombic (deg 4).
//! The 3-orbit flux readout (axial_6, cubic_8, rhombic_12) aggregates the
//! balanced ternary trit signatures per orbit.

use crate::zfractional4::R;


/// A fiber over a single node — rank-4 vector in R^4 = Z[phi,sqrt(2)]^4
#[derive(Debug, Clone)]
pub struct Fiber4 {
    pub components: [R; 4],
}

impl Fiber4 {
    pub fn zero() -> Self {
        Self { components: [R::zero(), R::zero(), R::zero(), R::zero()] }
    }

    pub fn from_ints(a: i64, b: i64, c: i64, d: i64) -> Self {
        Self {
            components: [
                R::new(a, 0, 0, 0), R::new(b, 0, 0, 0),
                R::new(c, 0, 0, 0), R::new(d, 0, 0, 0),
            ]
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        Self {
            components: [
                self.components[0].add(&other.components[0]),
                self.components[1].add(&other.components[1]),
                self.components[2].add(&other.components[2]),
                self.components[3].add(&other.components[3]),
            ]
        }
    }

    pub fn sub(&self, other: &Self) -> Self {
        Self {
            components: [
                self.components[0].sub(&other.components[0]),
                self.components[1].sub(&other.components[1]),
                self.components[2].sub(&other.components[2]),
                self.components[3].sub(&other.components[3]),
            ]
        }
    }

    pub fn scale(&self, s: &R) -> Self {
        Self {
            components: [
                self.components[0].mul(s),
                self.components[1].mul(s),
                self.components[2].mul(s),
                self.components[3].mul(s),
            ]
        }
    }

    /// Exact squared norm in R: sum of component^2
    pub fn norm_sq(&self) -> R {
        let mut sum = R::zero();
        for c in &self.components {
            sum = sum.add(&c.mul(c));
        }
        sum
    }
}

/// Half-unit dead-band quantizer: maps a ring element to {-1, 0, +1}
/// The quantizer uses exact sign comparison via real embedding:
///   if x > 1/2  → +1
///   if x < -1/2 → -1
///   else        → 0
///
/// Since R has no 1/2, we compare 2*x against 1:
///   if 2*x > 1  → +1
///   if 2*x < -1 → -1
///   else        → 0
pub fn half_unit_quantize(x: &R) -> i8 {
    let two_x = x.add(x); // 2*x
    let one = R::new(1, 0, 0, 0);
    let neg_one = R::new(-1, 0, 0, 0);

    // Use exact real embedding comparison
    // 2x > 1 means 2x - 1 > 0
    let diff_pos = two_x.sub(&one);
    if diff_pos.sign_real_exact() > 0 {
        return 1;
    }
    // 2x < -1 means 2x + 1 < 0
    let diff_neg = two_x.sub(&neg_one); // 2x - (-1) = 2x + 1
    if diff_neg.sign_real_exact() < 0 {
        return -1;
    }
    0
}

/// 26-monopole displacement vector in R^4 each
#[derive(Debug, Clone)]
pub struct MonopoleState {
    pub fibers: Vec<Fiber4>, // length 26
}

impl MonopoleState {
    pub fn zero() -> Self {
        Self { fibers: vec![Fiber4::zero(); 26] }
    }
}

/// Orbit flux: aggregated trit counts per orbit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrbitFlux {
    pub axial_6: [i8; 6],
    pub cubic_8: [i8; 8],
    pub rhombic_12: [i8; 12],
}

impl OrbitFlux {
    /// Total signed flux per orbit
    pub fn axial_sum(&self) -> i32 { self.axial_6.iter().map(|&x| x as i32).sum() }
    pub fn cubic_sum(&self) -> i32 { self.cubic_8.iter().map(|&x| x as i32).sum() }
    pub fn rhombic_sum(&self) -> i32 { self.rhombic_12.iter().map(|&x| x as i32).sum() }
    pub fn total_nonzero(&self) -> usize {
        self.axial_6.iter().filter(|&&x| x != 0).count()
            + self.cubic_8.iter().filter(|&&x| x != 0).count()
            + self.rhombic_12.iter().filter(|&&x| x != 0).count()
    }
}

/// Block C result: the full 26-pole trit readout
#[derive(Debug, Clone)]
pub struct BlockCResult {
    pub trits: [i8; 26],       // balanced ternary readout
    pub orbit_flux: OrbitFlux,  // per-orbit decomposition
    pub monopole_state: MonopoleState, // full R^4 state before quantization
}

/// Simplified Block C solver.
/// In the full system, this would use the 104x104 boundary operator B.
/// Here we implement the essential structure: take cortex activation that
/// has propagated to the 26 monopole sites, apply the displacement operator,
/// and quantize to balanced ternary.
///
/// Input: 26 Fiber4 vectors (one per monopole site, in DD vertex order:
///   0..5 = axial, 6..13 = cubic, 14..25 = rhombic)
/// Output: BlockCResult with trits, orbit flux, and raw state
pub fn block_c_solve(
    monopole_activation: &[Fiber4; 26],
    reference_state: &[Fiber4; 26],
) -> BlockCResult {
    // Compute displacement: Ψ_mon = Ψ_act - Ψ_ref
    let mut state = MonopoleState::zero();
    let mut trits = [0i8; 26];

    for i in 0..26 {
        let displacement = monopole_activation[i].sub(&reference_state[i]);
        // Quantize the first component (dominant channel) of the displacement
        // The full system would apply D_mon (the boundary diagonal) first
        trits[i] = half_unit_quantize(&displacement.components[0]);
        state.fibers[i] = displacement;
    }

    // Decompose into orbits
    let mut axial_6 = [0i8; 6];
    let mut cubic_8 = [0i8; 8];
    let mut rhombic_12 = [0i8; 12];

    for i in 0..6 { axial_6[i] = trits[i]; }
    for i in 0..8 { cubic_8[i] = trits[6 + i]; }
    for i in 0..12 { rhombic_12[i] = trits[14 + i]; }

    BlockCResult {
        trits,
        orbit_flux: OrbitFlux { axial_6, cubic_8, rhombic_12 },
        monopole_state: state,
    }
}

/// ShortLex transition pair for Stage 5 memory
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransitionPair {
    pub prev_channel: u8, // 0..5 dominant Goertzel channel
    pub curr_channel: u8,
}

/// Stage 5 confirmation state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmState {
    Tentative1,  // 1/3 — first encounter, TransientDenoising (0x1)
    Tentative2,  // 2/3 — second encounter
    Established, // 3/3 — CoherentLocked (0x0)
}

impl ConfirmState {
    pub fn advance(self) -> Self {
        match self {
            ConfirmState::Tentative1 => ConfirmState::Tentative2,
            ConfirmState::Tentative2 => ConfirmState::Established,
            ConfirmState::Established => ConfirmState::Established,
        }
    }

    pub fn e_shed(&self) -> u8 {
        match self {
            ConfirmState::Tentative1 => 0x1, // TransientDenoising
            ConfirmState::Tentative2 => 0x1,
            ConfirmState::Established => 0x0, // CoherentLocked
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_half_unit_quantize_positive() {
        // x = 1 → 2*1 = 2 > 1 → +1
        assert_eq!(half_unit_quantize(&R::new(1, 0, 0, 0)), 1);
        // x = 3 → +1
        assert_eq!(half_unit_quantize(&R::new(3, 0, 0, 0)), 1);
    }

    #[test]
    fn test_half_unit_quantize_negative() {
        // x = -1 → 2*(-1) = -2 < -1 → -1
        assert_eq!(half_unit_quantize(&R::new(-1, 0, 0, 0)), -1);
    }

    #[test]
    fn test_half_unit_quantize_dead_band() {
        // x = 0 → 2*0 = 0, not > 1 and not < -1 → 0
        assert_eq!(half_unit_quantize(&R::zero()), 0);
    }

    #[test]
    fn test_block_c_zero_activation() {
        let zero_act: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
        let zero_ref: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
        let result = block_c_solve(&zero_act, &zero_ref);
        assert!(result.trits.iter().all(|&t| t == 0), "Zero activation should give zero trits");
        assert_eq!(result.orbit_flux.total_nonzero(), 0);
    }

    #[test]
    fn test_block_c_strong_activation() {
        let strong: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::from_ints(5, 0, 0, 0));
        let zero_ref: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
        let result = block_c_solve(&strong, &zero_ref);
        assert!(result.trits.iter().all(|&t| t == 1), "Strong positive should give all +1");
        assert_eq!(result.orbit_flux.axial_sum(), 6);
        assert_eq!(result.orbit_flux.cubic_sum(), 8);
        assert_eq!(result.orbit_flux.rhombic_sum(), 12);
        assert_eq!(result.orbit_flux.total_nonzero(), 26);
    }

    #[test]
    fn test_block_c_mixed_activation() {
        let mut act: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
        // Axial sites get positive activation
        for i in 0..6 { act[i] = Fiber4::from_ints(3, 0, 0, 0); }
        // Cubic sites get negative
        for i in 6..14 { act[i] = Fiber4::from_ints(-3, 0, 0, 0); }
        // Rhombic sites stay zero
        let zero_ref: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
        let result = block_c_solve(&act, &zero_ref);

        assert_eq!(result.orbit_flux.axial_sum(), 6);
        assert_eq!(result.orbit_flux.cubic_sum(), -8);
        assert_eq!(result.orbit_flux.rhombic_sum(), 0);
    }

    #[test]
    fn test_confirm_state_progression() {
        let s = ConfirmState::Tentative1;
        assert_eq!(s.e_shed(), 0x1);
        let s = s.advance();
        assert_eq!(s, ConfirmState::Tentative2);
        assert_eq!(s.e_shed(), 0x1);
        let s = s.advance();
        assert_eq!(s, ConfirmState::Established);
        assert_eq!(s.e_shed(), 0x0); // CoherentLocked
        let s = s.advance();
        assert_eq!(s, ConfirmState::Established); // stays locked
    }

    #[test]
    fn test_fiber4_norm_sq() {
        let f = Fiber4::from_ints(1, 2, 3, 4);
        let n = f.norm_sq(); // 1 + 4 + 9 + 16 = 30
        assert_eq!(n, R::new(30, 0, 0, 0));
    }

    #[test]
    fn test_transition_pair() {
        let t = TransitionPair { prev_channel: 0, curr_channel: 2 };
        assert_eq!(t.prev_channel, 0);
        assert_eq!(t.curr_channel, 2);
    }
}
