#![forbid(unsafe_code)]
//! Unit Rescaling for Bit-Width Control in Z[φ,√2]
//!
//! Reference: 4×4 matrix doc, Section "Bit-width explosion and the CRT solution"
//! and "Unit Rescaling" subsection.
//!
//! Problem: Repeated ring multiplication causes coefficient bit-widths to grow
//! linearly (~9.5 bits per multiply). After 47 multiplications, coefficients
//! can reach ~450 bits, making CRT reconstruction expensive.
//!
//! Solution: Multiply by algebraic UNITS (Norm = ±1) to shift magnitude
//! between components without changing the mathematical value up to a known
//! unit factor. The unit group of Z[φ,√2] has rank 3:
//!   - φ (golden ratio): φ⁻¹ = φ - 1
//!   - 1 + √2 (silver ratio): (1+√2)⁻¹ = √2 - 1
//!   - -1 (torsion)
//!
//! Rescaling by φ⁻¹ or (1+√2)⁻¹ reduces the dominant coefficient while
//! spreading magnitude to smaller ones — a lossless "floating exponent".

use crate::zfractional4::R;

/// Unit: an invertible element of Z[φ,√2] with Norm = ±1
#[derive(Debug, Clone)]
pub struct Unit {
    pub value: R,
    pub inverse: R,
    pub name: &'static str,
}

/// The fundamental units of Z[φ,√2]
pub fn unit_phi() -> Unit {
    Unit {
        value: R::new(0, 1, 0, 0),      // φ
        inverse: R::new(-1, 1, 0, 0),   // φ - 1 = φ⁻¹
        name: "phi",
    }
}

pub fn unit_silver() -> Unit {
    Unit {
        value: R::new(1, 0, 1, 0),      // 1 + √2
        inverse: R::new(-1, 0, 1, 0),   // √2 - 1 = (1+√2)⁻¹
        name: "1+sqrt2",
    }
}

pub fn unit_neg() -> Unit {
    Unit {
        value: R::new(-1, 0, 0, 0),
        inverse: R::new(-1, 0, 0, 0),
        name: "-1",
    }
}

/// Rescaled value: tracks the value and the cumulative unit exponents
#[derive(Debug, Clone)]
pub struct Rescaled {
    pub value: R,
    pub phi_exp: i32,     // exponent of φ factor
    pub silver_exp: i32,  // exponent of (1+√2) factor
    pub neg_exp: i32,     // exponent of -1 factor (parity)
}

impl Rescaled {
    pub fn new(value: R) -> Self {
        Self { value, phi_exp: 0, silver_exp: 0, neg_exp: 0 }
    }

    /// Multiply the value by φ^k (positive = multiply, negative = divide)
    pub fn rescale_phi(&mut self, k: i32) {
        let u = unit_phi();
        let (factor, inv) = if k > 0 { (&u.value, &u.inverse) } else { (&u.inverse, &u.value) };
        for _ in 0..k.unsigned_abs() {
            self.value = self.value.mul(factor);
        }
        self.phi_exp += k;
    }

    /// Multiply the value by (1+√2)^k
    pub fn rescale_silver(&mut self, k: i32) {
        let u = unit_silver();
        let (factor, _) = if k > 0 { (&u.value, &u.inverse) } else { (&u.inverse, &u.value) };
        for _ in 0..k.unsigned_abs() {
            self.value = self.value.mul(factor);
        }
        self.silver_exp += k;
    }

    /// Recover the original value by multiplying by the inverse of all applied units
    pub fn recover(&self) -> R {
        let mut result = self.value.clone();
        let phi_u = unit_phi();
        let silver_u = unit_silver();

        // Undo phi rescaling
        let phi_undo = if self.phi_exp > 0 { &phi_u.inverse } else { &phi_u.value };
        for _ in 0..self.phi_exp.unsigned_abs() {
            result = result.mul(phi_undo);
        }

        // Undo silver rescaling
        let silver_undo = if self.silver_exp > 0 { &silver_u.inverse } else { &silver_u.value };
        for _ in 0..self.silver_exp.unsigned_abs() {
            result = result.mul(silver_undo);
        }

        // Undo negation
        if self.neg_exp % 2 != 0 {
            result = result.mul(&R::new(-1, 0, 0, 0));
        }

        result
    }

    /// Estimate the "bit width" of the dominant coefficient
    pub fn max_coeff_bits(&self) -> u32 {
        let (a, b, c, d) = self.value.to_i64_tuple();
        let max_abs = [a.unsigned_abs(), b.unsigned_abs(),
                       c.unsigned_abs(), d.unsigned_abs()]
            .into_iter().max().unwrap_or(0);
        if max_abs == 0 { 0 } else { 64 - max_abs.leading_zeros() }
    }
}

/// Auto-rescale: given a value, find the unit rescaling that minimizes
/// the maximum coefficient bit-width. Tries small exponents of φ and (1+√2).
pub fn auto_rescale(value: &R, max_exp: i32) -> Rescaled {
    let mut best = Rescaled::new(value.clone());
    let mut best_bits = best.max_coeff_bits();

    for phi_k in -max_exp..=max_exp {
        for silver_k in -max_exp..=max_exp {
            let mut trial = Rescaled::new(value.clone());
            trial.rescale_phi(phi_k);
            trial.rescale_silver(silver_k);
            let bits = trial.max_coeff_bits();
            if bits < best_bits {
                best = trial;
                best_bits = bits;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phi_unit_inverse() {
        let u = unit_phi();
        let product = u.value.mul(&u.inverse);
        assert_eq!(product, R::new(1, 0, 0, 0), "φ · φ⁻¹ = 1");
    }

    #[test]
    fn test_silver_unit_inverse() {
        let u = unit_silver();
        let product = u.value.mul(&u.inverse);
        assert_eq!(product, R::new(1, 0, 0, 0), "(1+√2) · (√2-1) = 1");
    }

    #[test]
    fn test_rescale_recover_roundtrip() {
        let original = R::new(42, 17, -3, 8);
        let mut r = Rescaled::new(original.clone());
        r.rescale_phi(3);
        r.rescale_silver(2);
        // Value should be different from original
        assert_ne!(r.value, original);
        // But recovery should give back the original
        let recovered = r.recover();
        assert_eq!(recovered, original, "Rescale + recover = identity");
    }

    #[test]
    fn test_rescale_phi8_gives_core() {
        // φ^8 = 13 + 21φ, so rescaling R(1,0,0,0) by phi^8 should give R(13,21,0,0)
        let one = R::new(1, 0, 0, 0);
        let mut r = Rescaled::new(one);
        r.rescale_phi(8);
        assert_eq!(r.value, R::new(13, 21, 0, 0), "1 · φ⁸ = 13 + 21φ");
    }

    #[test]
    fn test_auto_rescale_reduces_bits() {
        // A value with one large coefficient
        let big = R::new(100000, 1, 0, 0);
        let original_bits = Rescaled::new(big.clone()).max_coeff_bits();

        let rescaled = auto_rescale(&big, 3);
        // The rescaled form should have same or fewer max bits
        // (at minimum, it shouldn't get worse)
        let new_bits = rescaled.max_coeff_bits();
        assert!(new_bits <= original_bits,
            "Auto-rescale should not increase bit width: {} -> {}", original_bits, new_bits);

        // And recovery should give the original
        let recovered = rescaled.recover();
        assert_eq!(recovered, big, "Auto-rescale recovery should be exact");
    }

    #[test]
    fn test_auto_rescale_balanced_value() {
        // A well-balanced value shouldn't change much
        let balanced = R::new(5, 5, 5, 5);
        let rescaled = auto_rescale(&balanced, 2);
        let recovered = rescaled.recover();
        assert_eq!(recovered, balanced);
    }

    #[test]
    fn test_max_coeff_bits() {
        assert_eq!(Rescaled::new(R::new(0, 0, 0, 0)).max_coeff_bits(), 0);
        assert_eq!(Rescaled::new(R::new(1, 0, 0, 0)).max_coeff_bits(), 1);
        assert_eq!(Rescaled::new(R::new(255, 0, 0, 0)).max_coeff_bits(), 8);
        assert_eq!(Rescaled::new(R::new(256, 0, 0, 0)).max_coeff_bits(), 9);
    }
}
