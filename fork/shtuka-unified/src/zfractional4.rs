#![forbid(unsafe_code)]
//! Exact Fraction Field K = Q(phi, sqrt(2)) over Canonical R = Z[phi, sqrt(2)].
//!
//! Originated from claude-chat's `zfractional4.rs` and unified directly onto
//! Meridian's single canonical `crate::ring::R` (zero duplicate ring types,
//! zero floats, zero unsafe).
//!
//! Uses the exact Klein-4 Galois adjugate:
//!   adjGal(x) = sigma_s2(x) * sigma_phi(x * sigma_s2(x))
//!   x * adjGal(x) = Norm_{K/Q}(x) * 1_R,  Norm_{K/Q}(x) in Z \ {0}
//! so every nonzero fraction num / den has an exact inverse in K.

use crate::ring::R;
use num_bigint::BigInt as Z;
use std::cmp::Ordering;

fn bigint_abs(x: &Z) -> Z {
    if *x < Z::from(0) { -x } else { x.clone() }
}

fn bigint_gcd(a: &Z, b: &Z) -> Z {
    let mut x = bigint_abs(a);
    let mut y = bigint_abs(b);
    let z0 = Z::from(0);
    while y != z0 {
        let t = &x % &y;
        x = y;
        y = t;
    }
    x
}

/// Canonical exact element of the biquadratic number field K = Q(phi, sqrt(2)).
/// Always stored in reduced form with `den > 0` and `gcd(num[0..4], den) = 1`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ZFractional4 {
    pub num: R,
    pub den: Z,
}

impl ZFractional4 {
    pub fn new(num: R, den: Z) -> Self {
        assert!(den != Z::from(0), "ZFractional4 denominator cannot be zero");
        let (num, den) = if den < Z::from(0) { (num.neg(), -den) } else { (num, den) };
        Self { num, den }.reduce()
    }

    pub fn from_ring(x: R) -> Self {
        Self { num: x, den: Z::from(1) }
    }

    pub fn from_int(n: i64) -> Self {
        Self::from_ring(R::k(n))
    }

    pub fn zero() -> Self {
        Self::from_ring(R::zero())
    }

    pub fn one() -> Self {
        Self::from_ring(R::one())
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// Reduce num/den to lowest terms with strictly positive denominator.
    pub fn reduce(&self) -> Self {
        let z0 = Z::from(0);
        let z1 = Z::from(1);
        if self.num.is_zero() {
            return Self { num: R::zero(), den: z1 };
        }
        let (num, den) = if self.den < z0 {
            (self.num.neg(), -&self.den)
        } else {
            (self.num.clone(), self.den.clone())
        };
        let mut g = den.clone();
        for c in &num.0 {
            g = bigint_gcd(&g, c);
            if g == z1 {
                return Self { num, den };
            }
        }
        if g <= z1 {
            return Self { num, den };
        }
        let new_num = R(std::array::from_fn(|i| &num.0[i] / &g));
        let new_den = &den / &g;
        Self { num: new_num, den: new_den }
    }

    pub fn neg(&self) -> Self {
        Self { num: self.num.neg(), den: self.den.clone() }
    }

    pub fn add(&self, other: &Self) -> Self {
        let new_num = self.num.scale_big(&other.den).add(&other.num.scale_big(&self.den));
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    pub fn sub(&self, other: &Self) -> Self {
        let new_num = self.num.scale_big(&other.den).sub(&other.num.scale_big(&self.den));
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    pub fn mul(&self, other: &Self) -> Self {
        let new_num = self.num.mul(&other.num);
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    /// Exact multiplicative inverse via canonical Klein-4 Galois adjugate:
    ///   (a / d)^-1 = (d * adjGal(a)) / Norm_{K/Q}(a).
    pub fn inv(&self) -> Self {
        assert!(!self.is_zero(), "ZFractional4::inv called on zero");
        let (adj, norm) = self.num.exact_rational_inv();
        let num = adj.scale_big(&self.den);
        Self::new(num, norm)
    }

    pub fn div(&self, other: &Self) -> Self {
        self.mul(&other.inv())
    }

    /// Exact sign in canonical real embedding (phi = (1+sqrt(5))/2, sqrt(2) > 0).
    pub fn sign_real_exact(&self) -> i8 {
        // den is guaranteed > 0 in canonical reduced form.
        self.num.sign_real_exact()
    }

    /// Exact comparison in canonical real embedding.
    pub fn cmp_real(&self, other: &Self) -> Ordering {
        let lhs = self.num.scale_big(&other.den);
        let rhs = other.num.scale_big(&self.den);
        match lhs.sub(&rhs).sign_real_exact() {
            -1 => Ordering::Less,
            0 => Ordering::Equal,
            1 => Ordering::Greater,
            _ => unreachable!(),
        }
    }

    /// Exact half-unit dead-band quantizer on K = Q(phi, sqrt(2)):
    ///   x >  1/2 => +1
    ///   x < -1/2 => -1
    ///   |x| <= 1/2 (including exact +-1/2 ties!) => 0
    pub fn half_unit_quantize(&self) -> i8 {
        // Compare 2 * num against +/- den (since den > 0)
        let two_num = self.num.scale(2);
        let d_ring = R([self.den.clone(), Z::from(0), Z::from(0), Z::from(0)]);
        if two_num.sub(&d_ring).sign_real_exact() > 0 {
            return 1;
        }
        if two_num.add(&d_ring).sign_real_exact() < 0 {
            return -1;
        }
        0
    }
}

impl Ord for ZFractional4 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_real(other)
    }
}

impl PartialOrd for ZFractional4 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_field_inverses_exact() {
        let cases = [
            ZFractional4::from_ring(R::phi_unit()),
            ZFractional4::from_ring(R::sqrt2()),
            ZFractional4::from_ring(R::new(0, 1, 1, 0)), // phi + sqrt(2)
            ZFractional4::from_ring(R::core()),
            ZFractional4::new(R::new(3, -7, 2, 5), Z::from(13)),
            ZFractional4::new(R::new(-11, 4, -9, 6), Z::from(-29)),
        ];
        for x in &cases {
            let inv = x.inv();
            assert_eq!(x.mul(&inv), ZFractional4::one(), "x * x^-1 must be 1 for {:?}", x);
            assert_eq!(inv.mul(x), ZFractional4::one());
            assert_eq!(x.div(x), ZFractional4::one());
        }
    }

    #[test]
    fn test_field_distributivity_and_ordering() {
        let a = ZFractional4::new(R::new(1, 2, -1, 1), Z::from(7));
        let b = ZFractional4::new(R::new(3, -1, 2, 0), Z::from(5));
        let c = ZFractional4::new(R::new(0, 1, 1, -2), Z::from(11));
        assert_eq!(a.mul(&b.add(&c)), a.mul(&b).add(&a.mul(&c)));

        // Exact tie handling in half_unit_quantize: +/- 1/2 -> 0, +/- 501/1000 -> +/- 1
        assert_eq!(ZFractional4::new(R::k(1), Z::from(2)).half_unit_quantize(), 0);
        assert_eq!(ZFractional4::new(R::k(-1), Z::from(2)).half_unit_quantize(), 0);
        assert_eq!(ZFractional4::new(R::k(501), Z::from(1000)).half_unit_quantize(), 1);
        assert_eq!(ZFractional4::new(R::k(-501), Z::from(1000)).half_unit_quantize(), -1);

        // phi/2 = 0.809 > 1/2 => +1; (phi - 1)/2 = 0.309 < 1/2 => 0
        assert_eq!(ZFractional4::new(R::phi_unit(), Z::from(2)).half_unit_quantize(), 1);
        assert_eq!(ZFractional4::new(R::new(-1, 1, 0, 0), Z::from(2)).half_unit_quantize(), 0);
    }
}
