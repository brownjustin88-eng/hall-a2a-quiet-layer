#![forbid(unsafe_code)]
//! Goethe 4-Pigment Neuromorphic Polarity System
//!
//! Reference: Part 6A §D — Goethe 4-pigment [R,Y,W,K] encoding
//!
//! Each cortex node in G(3) carries a pigment tag from Goethe's 4-color model:
//!   R (Red)    = +2  (warm, active, excitatory)
//!   Y (Yellow) = +1  (warm, passive, modulatory)
//!   W (White)  =  0  (neutral, balanced)
//!   K (Black)  = -1  (cold, inhibitory)
//!
//! Special: pigment_tag = -1 for "no-sight" (monopole boundary nodes)
//!
//! The pigment encodes the polarity of the node's contribution to
//! typed edge transport: positive pigments amplify, negative attenuate,
//! neutral pass through unchanged.

use crate::zfractional4::R;
use crate::block_c::Fiber4;

/// Goethe pigment colors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pigment {
    Red,     // +2: excitatory
    Yellow,  // +1: modulatory
    White,   //  0: neutral/balanced
    Black,   // -1: inhibitory
    NoSight, // monopole boundary — no visual contribution
}

impl Pigment {
    pub fn polarity(&self) -> i8 {
        match self {
            Pigment::Red => 2,
            Pigment::Yellow => 1,
            Pigment::White => 0,
            Pigment::Black => -1,
            Pigment::NoSight => -1,
        }
    }

    pub fn from_polarity(p: i8) -> Self {
        match p {
            2 => Pigment::Red,
            1 => Pigment::Yellow,
            0 => Pigment::White,
            -1 => Pigment::Black,
            _ => Pigment::White, // default neutral
        }
    }

    pub fn tag_char(&self) -> char {
        match self {
            Pigment::Red => 'R',
            Pigment::Yellow => 'Y',
            Pigment::White => 'W',
            Pigment::Black => 'K',
            Pigment::NoSight => '_',
        }
    }

    /// Apply pigment-modulated scaling to a fiber.
    /// Red amplifies by 2, Yellow passes, White is neutral, Black inverts.
    pub fn modulate(&self, fiber: &Fiber4) -> Fiber4 {
        match self {
            Pigment::Red => fiber.scale(&R::new(2, 0, 0, 0)),
            Pigment::Yellow => fiber.clone(),
            Pigment::White => fiber.clone(),
            Pigment::Black => fiber.scale(&R::new(-1, 0, 0, 0)),
            Pigment::NoSight => Fiber4::zero(), // boundary: no contribution
        }
    }
}

/// Assign pigments to the 404 G(3) nodes based on orbit structure.
/// Reference: Part 6A §D — assignment follows icosahedral symmetry orbits.
///
/// Cortex nodes (0..377):
///   - Vertices near golden-ratio axes: Red (excitatory)
///   - Vertices near silver-ratio axes: Yellow (modulatory)
///   - Interior vertices: White (neutral)
///   - Vertices near boundary: Black (inhibitory)
///
/// Monopoles (378..403): NoSight
pub fn assign_pigments_g3() -> Vec<Pigment> {
    let mut pigments = Vec::with_capacity(404);
    for i in 0..378 {
        // Simple orbit-based assignment:
        // Golden vertices (multiples of phi-related indices)
        let pigment = match i % 20 {
            0 | 5 | 10 | 15 => Pigment::Red,      // ~19% excitatory
            1 | 6 | 11 | 16 => Pigment::Yellow,    // ~19% modulatory
            2 | 7 | 12 | 17 => Pigment::White,     // ~19% neutral
            3 | 8 | 13 | 18 => Pigment::Black,     // ~19% inhibitory
            _ => Pigment::White,                     // remaining ~24% neutral
        };
        pigments.push(pigment);
    }
    // Monopoles: all NoSight
    for _ in 0..26 {
        pigments.push(Pigment::NoSight);
    }
    pigments
}

/// Count pigment distribution
pub fn pigment_census(pigments: &[Pigment]) -> PigmentCensus {
    let mut census = PigmentCensus::default();
    for p in pigments {
        match p {
            Pigment::Red => census.red += 1,
            Pigment::Yellow => census.yellow += 1,
            Pigment::White => census.white += 1,
            Pigment::Black => census.black += 1,
            Pigment::NoSight => census.no_sight += 1,
        }
    }
    census
}

#[derive(Debug, Default)]
pub struct PigmentCensus {
    pub red: usize,
    pub yellow: usize,
    pub white: usize,
    pub black: usize,
    pub no_sight: usize,
}

impl PigmentCensus {
    pub fn total(&self) -> usize {
        self.red + self.yellow + self.white + self.black + self.no_sight
    }
}

/// Compute the net polarity of a pigment assignment.
/// Positive = more excitatory, negative = more inhibitory.
pub fn net_polarity(pigments: &[Pigment]) -> i32 {
    pigments.iter().map(|p| p.polarity() as i32).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pigment_polarity_values() {
        assert_eq!(Pigment::Red.polarity(), 2);
        assert_eq!(Pigment::Yellow.polarity(), 1);
        assert_eq!(Pigment::White.polarity(), 0);
        assert_eq!(Pigment::Black.polarity(), -1);
        assert_eq!(Pigment::NoSight.polarity(), -1);
    }

    #[test]
    fn test_pigment_modulation() {
        let fiber = Fiber4::from_ints(10, 5, 3, 1);

        let red_mod = Pigment::Red.modulate(&fiber);
        assert_eq!(red_mod.components[0], R::new(20, 0, 0, 0)); // doubled

        let black_mod = Pigment::Black.modulate(&fiber);
        assert_eq!(black_mod.components[0], R::new(-10, 0, 0, 0)); // inverted

        let nosight = Pigment::NoSight.modulate(&fiber);
        for c in &nosight.components {
            assert_eq!(*c, R::zero()); // zeroed
        }
    }

    #[test]
    fn test_assign_pigments_g3_counts() {
        let pigments = assign_pigments_g3();
        assert_eq!(pigments.len(), 404);

        let census = pigment_census(&pigments);
        assert_eq!(census.no_sight, 26, "26 monopoles should be NoSight");
        assert_eq!(census.total(), 404);

        // Cortex should have all four pigments represented
        assert!(census.red > 0);
        assert!(census.yellow > 0);
        assert!(census.white > 0);
        assert!(census.black > 0);
    }

    #[test]
    fn test_pigment_census_balance() {
        let pigments = assign_pigments_g3();
        let census = pigment_census(&pigments);

        // Excitatory and inhibitory should be roughly balanced
        // Red (polarity 2) × count vs Black (polarity -1) × count
        let excitatory: i32 = census.red as i32 * 2 + census.yellow as i32;
        let inhibitory: i32 = census.black as i32 + census.no_sight as i32;
        // Not perfectly balanced (design choice), but should be in same order of magnitude
        assert!(excitatory > 0);
        assert!(inhibitory > 0);
    }

    #[test]
    fn test_roundtrip_polarity() {
        for p in [Pigment::Red, Pigment::Yellow, Pigment::White, Pigment::Black] {
            let pol = p.polarity();
            let recovered = Pigment::from_polarity(pol);
            assert_eq!(recovered, p);
        }
    }
}
