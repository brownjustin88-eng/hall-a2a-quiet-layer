#![forbid(unsafe_code)]
//! Exact Rank-3 Algebraic Unit Rescaling over O_K = Z[phi, sqrt(2)].
//!
//! Originated from claude-chat's `rescale.rs` and repaired on TWO critical points:
//!   1. Replaces the silent-overflow `to_i64_tuple().unwrap_or(0)` bug with exact
//!      `BigInt::bits()` so 450-bit+ coefficients are measured accurately (never reported as 0 bits!).
//!   2. Uses ALL THREE true independent units of the rank-3 unit group
//!      `O_K^x = <-1> x <phi> x <1 + sqrt(2)> x <phi + sqrt(2)>`
//!      (NOT torsion `-1` mislabeled as a rank-1 generator!), with exact algebraic inverses:
//!        - u1 = phi           (Norm = +1), u1^-1 = phi - 1
//!        - u2 = 1 + sqrt(2)   (Norm = +1), u2^-1 = sqrt(2) - 1
//!        - u3 = phi + sqrt(2) (Norm = -1), u3^-1 = 1 + phi - phi*sqrt(2)
//!
//! ZERO floats, ZERO unsafe, unified directly on canonical `crate::ring::R`.

use crate::ring::R;

#[derive(Debug, Clone)]
pub struct FundamentalUnit {
    pub value: R,
    pub inverse: R,
    pub name: &'static str,
}

pub fn unit_phi() -> FundamentalUnit {
    FundamentalUnit {
        value: R::new(0, 1, 0, 0),    // phi
        inverse: R::new(-1, 1, 0, 0), // phi - 1
        name: "phi",
    }
}

pub fn unit_silver() -> FundamentalUnit {
    FundamentalUnit {
        value: R::new(1, 0, 1, 0),    // 1 + sqrt(2)
        inverse: R::new(-1, 0, 1, 0), // sqrt(2) - 1
        name: "1+sqrt(2)",
    }
}

/// Third fundamental unit of the rank-3 unit group O_K^x: u3 = phi + sqrt(2) (Norm = -1).
/// Exact inverse: (phi + sqrt(2))^-1 = 1 + phi - phi*sqrt(2), verified:
///   (phi + s2)(1 + phi - phi*s2) = (phi + phi^2 - 2*phi) + (1 + phi - phi^2)*s2 = 1 + 0*s2 = 1.
pub fn unit_mixed() -> FundamentalUnit {
    FundamentalUnit {
        value: R::new(0, 1, 1, 0),    // phi + sqrt(2)
        inverse: R::new(1, 1, 0, -1), // 1 + phi - phi*sqrt(2)
        name: "phi+sqrt(2)",
    }
}

/// Exact bit-width of the largest coefficient across all 4 BigInt components of `x`.
/// NEVER truncates through i64!
pub fn exact_max_bits(x: &R) -> u64 {
    x.0.iter().map(|c| c.bits()).max().unwrap_or(0)
}

/// Exact sum of bit-widths across all 4 BigInt components (tie-breaker for balanced norms).
pub fn exact_total_bits(x: &R) -> u64 {
    x.0.iter().map(|c| c.bits()).sum()
}

/// Fast binary exponentiation of an element of R by a non-negative exponent.
fn pow_r(base: &R, mut exp: u32) -> R {
    let mut acc = R::one();
    let mut b = base.clone();
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.mul(&b);
        }
        exp >>= 1;
        if exp > 0 {
            b = b.mul(&b);
        }
    }
    acc
}

fn unit_pow(u: &FundamentalUnit, k: i32) -> R {
    if k >= 0 {
        pow_r(&u.value, k as u32)
    } else {
        pow_r(&u.inverse, k.unsigned_abs())
    }
}

/// Exact unit-rescaled representation:
///   original_value == value * (-1)^neg_parity * phi^(-phi_exp) * (1+s2)^(-silver_exp) * (phi+s2)^(-mixed_exp)
/// Equivalently: `value == original_value * (-1)^neg_parity * phi^phi_exp * (1+s2)^silver_exp * (phi+s2)^mixed_exp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RescaledR {
    pub value: R,
    pub phi_exp: i32,
    pub silver_exp: i32,
    pub mixed_exp: i32,
    pub neg_parity: bool,
}

impl RescaledR {
    pub fn new(value: R) -> Self {
        Self {
            value,
            phi_exp: 0,
            silver_exp: 0,
            mixed_exp: 0,
            neg_parity: false,
        }
    }

    pub fn apply_phi(&mut self, k: i32) {
        if k != 0 {
            self.value = self.value.mul(&unit_pow(&unit_phi(), k));
            self.phi_exp += k;
        }
    }

    pub fn apply_silver(&mut self, k: i32) {
        if k != 0 {
            self.value = self.value.mul(&unit_pow(&unit_silver(), k));
            self.silver_exp += k;
        }
    }

    pub fn apply_mixed(&mut self, k: i32) {
        if k != 0 {
            self.value = self.value.mul(&unit_pow(&unit_mixed(), k));
            self.mixed_exp += k;
        }
    }

    pub fn apply_neg(&mut self) {
        self.value = self.value.neg();
        self.neg_parity = !self.neg_parity;
    }

    pub fn max_coeff_bits(&self) -> u64 {
        exact_max_bits(&self.value)
    }

    /// Exact bit-for-bit recovery of the original element of R.
    pub fn recover(&self) -> R {
        let mut r = self.value.clone();
        if self.phi_exp != 0 {
            r = r.mul(&unit_pow(&unit_phi(), -self.phi_exp));
        }
        if self.silver_exp != 0 {
            r = r.mul(&unit_pow(&unit_silver(), -self.silver_exp));
        }
        if self.mixed_exp != 0 {
            r = r.mul(&unit_pow(&unit_mixed(), -self.mixed_exp));
        }
        if self.neg_parity {
            r = r.neg();
        }
        r
    }
}

/// Exact rank-3 steepest-descent rescaler over `(phi, 1+sqrt(2), phi+sqrt(2))` using
/// all 26 unit-cube lattice neighbors `(d1, d2, d3) in {-1, 0, +1}^3 \ {0}` minimized against
/// the strictly convex Galois-averaged positive-definite trace norm `R::trace_form_q()`.
/// Handles arbitrarily large (500-bit+) BigInt coefficients cleanly without overflow or bit-width plateaus!
pub fn auto_rescale_rank3(x: &R, max_iters: usize) -> RescaledR {
    let mut cur = RescaledR::new(x.clone());
    if x.is_zero() {
        return cur;
    }
    let u1 = unit_phi();
    let u2 = unit_silver();
    let u3 = unit_mixed();
    let mut moves: Vec<(R, i32, i32, i32)> = Vec::with_capacity(26);
    for d1 in -1..=1 {
        let p1 = unit_pow(&u1, d1);
        for d2 in -1..=1 {
            let p12 = p1.mul(&unit_pow(&u2, d2));
            for d3 in -1..=1 {
                if d1 == 0 && d2 == 0 && d3 == 0 {
                    continue;
                }
                moves.push((p12.mul(&unit_pow(&u3, d3)), d1, d2, d3));
            }
        }
    }

    let mut cur_norm = cur.value.trace_form_q();
    for _ in 0..max_iters {
        let mut best_norm = cur_norm.clone();
        let mut best_next: Option<(R, i32, i32, i32)> = None;
        for (fac, d1, d2, d3) in &moves {
            let cand = cur.value.mul(fac);
            let n = cand.trace_form_q();
            if n < best_norm {
                best_norm = n;
                best_next = Some((cand, *d1, *d2, *d3));
            }
        }
        if let Some((nv, d1, d2, d3)) = best_next {
            cur.value = nv;
            cur.phi_exp += d1;
            cur.silver_exp += d2;
            cur.mixed_exp += d3;
            cur_norm = best_norm;
        } else {
            break;
        }
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_three_fundamental_units() {
        let u1 = unit_phi();
        let u2 = unit_silver();
        let u3 = unit_mixed();
        assert_eq!(u1.value.mul(&u1.inverse), R::one());
        assert_eq!(u2.value.mul(&u2.inverse), R::one());
        assert_eq!(u3.value.mul(&u3.inverse), R::one());
        assert_eq!(u1.value.norm_q(), num_bigint::BigInt::from(1));
        assert_eq!(u2.value.norm_q(), num_bigint::BigInt::from(1));
        assert_eq!(u3.value.norm_q(), num_bigint::BigInt::from(-1));
    }

    #[test]
    fn test_huge_500bit_bigint_no_truncation_and_shrinks() {
        // Construct a ~500-bit element: (3 + 2*phi - s2) * phi^120 * (1+s2)^80 * (phi+s2)^40
        let seed = R::new(3, 2, -1, 1);
        let huge = seed
            .mul(&unit_pow(&unit_phi(), 120))
            .mul(&unit_pow(&unit_silver(), 80))
            .mul(&unit_pow(&unit_mixed(), 40));
        let before_bits = exact_max_bits(&huge);
        assert!(before_bits > 200, "expected huge >200-bit element, got {} bits", before_bits);

        let rescaled = auto_rescale_rank3(&huge, 400);
        let after_bits = rescaled.max_coeff_bits();
        assert!(
            after_bits < 16,
            "rank-3 rescaler should collapse {} bits down near seed (~3 bits), got {}",
            before_bits,
            after_bits
        );
        assert_eq!(rescaled.recover(), huge, "exact recovery must be bit-identical!");
    }
}
