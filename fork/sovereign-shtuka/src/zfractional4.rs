#![forbid(unsafe_code)]
//! ZFractional4: Exact Fraction Field K = Q(phi, sqrt(2)) over R = Z[phi, sqrt(2)]
//!
//! Implements the Klein-4 adjugate division from the sovereign blueprint (Part 3 Option B):
//!   For x in R, adjGal(x) = sigma_sqrt2(x) * sigma_phi(x * sigma_sqrt2(x))
//!   Then x * adjGal(x) = normQ(x) in Z
//!   So x^-1 = adjGal(x) / normQ(x) in K = Q(phi, sqrt(2))
//!
//! ZFractional4 represents exact fractions num/den where den > 0 and gcd(normQ(num), den) = 1.
//! All arithmetic is exact, zero-float, zero-rounding.
//!
//! This fills the gap between Meridian's ring.rs (which has exact_rational_inv returning (adj, denom))
//! and the full fraction field with proper arithmetic (add, sub, mul, div, eq, cmp).

use num_bigint::BigInt as Z;

/// Exact element a + b*phi + c*sqrt(2) + d*phi*sqrt(2) in R = Z[phi, sqrt(2)].
/// Re-exported core type (matches ring.rs R exactly).
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct R(pub [Z; 4]);

impl R {
    pub fn new(a: i64, b: i64, c: i64, d: i64) -> Self {
        Self([a, b, c, d].map(Z::from))
    }

    pub fn zero() -> Self { Self::new(0, 0, 0, 0) }
    pub fn one() -> Self { Self::new(1, 0, 0, 0) }
    pub fn scale(&self, n: i64) -> Self { let n = Z::from(n); Self([&self.0[0] * &n, &self.0[1] * &n, &self.0[2] * &n, &self.0[3] * &n]) }

    /// Positive-definite Galois-averaged trace quadratic form in Z_>=0
    /// q(a,b,c,d) = (2a+b)^2 + 5b^2 + 2(2c+d)^2 + 10d^2
    pub fn trace_form_q(&self) -> Z {
        let [a, b, c, d] = &self.0;
        let u = a * 2 + b;
        let v = c * 2 + d;
        &u * &u + b * b * 5 + &v * &v * 2 + d * d * 10
    }
    pub fn is_zero(&self) -> bool {
        self.0.iter().all(|c| *c == Z::from(0))
    }

    pub fn add(&self, y: &Self) -> Self {
        Self(std::array::from_fn(|i| &self.0[i] + &y.0[i]))
    }

    pub fn sub(&self, y: &Self) -> Self {
        Self(std::array::from_fn(|i| &self.0[i] - &y.0[i]))
    }

    pub fn neg(&self) -> Self {
        Self(std::array::from_fn(|i| -&self.0[i]))
    }

    pub fn scale_big(&self, n: &Z) -> Self {
        Self(std::array::from_fn(|i| &self.0[i] * n))
    }

    /// 9-multiply nested Karatsuba (matches ring.rs exactly).
    pub fn mul(&self, y: &Self) -> Self {
        let [a, b, c, d] = &self.0;
        let [e, f, g, h] = &y.0;
        let zphi_mul = |u0: &Z, u1: &Z, v0: &Z, v1: &Z| -> (Z, Z) {
            let p0 = u0 * v0;
            let p1 = u1 * v1;
            let p2 = (u0 + u1) * (v0 + v1);
            (&p0 + &p1, p2 - p0)
        };
        let (m1_0, m1_1) = zphi_mul(a, b, e, f);
        let (m2_0, m2_1) = zphi_mul(c, d, g, h);
        let (m3_0, m3_1) = zphi_mul(&(a + c), &(b + d), &(e + g), &(f + h));
        Self([
            &m1_0 + (&m2_0 << 1),
            &m1_1 + (&m2_1 << 1),
            m3_0 - &m1_0 - &m2_0,
            m3_1 - &m1_1 - &m2_1,
        ])
    }

    /// sigma_phi: phi -> 1 - phi, sqrt(2) -> sqrt(2)
    pub fn sigma_phi(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a + b, -b, c + d, -d])
    }

    /// sigma_s2: phi -> phi, sqrt(2) -> -sqrt(2)
    pub fn sigma_s2(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a.clone(), b.clone(), -c, -d])
    }

    /// Full Klein-4 Galois involution sigma = sigma_phi o sigma_s2.
    pub fn sigma(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a + b, -b, -(c + d), d.clone()])
    }

    /// Full biquadratic field norm N_{K/Q}(x) in Z.
    pub fn norm_q(&self) -> Z {
        let x = self.mul(&self.sigma_s2());
        x.mul(&x.sigma_phi()).0[0].clone()
    }

    /// Klein-4 adjugate: adjGal(x) = sigma_s2(x) * sigma_phi(x * sigma_s2(x))
    /// Such that x * adjGal(x) = normQ(x) * 1_R.
    /// Exact rational inverse: returns (adj, denom) with self * adj = denom (in Z)
    pub fn exact_rational_inv(&self) -> (Self, Z) {
        (self.adj_gal(), self.norm_q())
    }

    pub fn adj_gal(&self) -> Self {
        let x_s2 = self.sigma_s2();
        let in_zphi = self.mul(&x_s2);
        let zphi_conj = in_zphi.sigma_phi();
        x_s2.mul(&zphi_conj)
    }

    /// Exact zero-float sign of (a + b*phi) in canonical real embedding.
    pub fn zphi_sign_exact(a: &Z, b: &Z) -> i8 {
        let z0 = Z::from(0);
        let p = a * 2 + b;
        let sp = if p > z0 { 1i8 } else if p < z0 { -1 } else { 0 };
        let sq = if *b > z0 { 1i8 } else if *b < z0 { -1 } else { 0 };
        if sp == 0 && sq == 0 { return 0; }
        if sp >= 0 && sq >= 0 { return 1; }
        if sp <= 0 && sq <= 0 { return -1; }
        let lhs = &p * &p;
        let rhs = b * b * 5;
        if sp > 0 {
            if lhs > rhs { 1 } else if lhs < rhs { -1 } else { 0 }
        } else {
            if rhs > lhs { 1 } else if rhs < lhs { -1 } else { 0 }
        }
    }

    /// Exact sign in canonical real embedding.
    pub fn sign_real_exact(&self) -> i8 {
        let [a, b, c, d] = &self.0;
        let sa = Self::zphi_sign_exact(a, b);
        let sb = Self::zphi_sign_exact(c, d);
        if sa == 0 && sb == 0 { return 0; }
        if sa >= 0 && sb >= 0 { return 1; }
        if sa <= 0 && sb <= 0 { return -1; }
        let diff0 = a * a + b * b - (c * c + d * d) * 2;
        let diff1 = a * b * 2 + b * b - (c * d * 2 + d * d) * 2;
        let cmp = Self::zphi_sign_exact(&diff0, &diff1);
        if sa > 0 { cmp } else { -cmp }
    }
}

/// Exact fraction in K = Q(phi, sqrt(2)).
/// Represents num / den where den > 0.
/// Not necessarily in lowest terms (we reduce on demand).
#[derive(Debug, Clone)]
pub struct ZFractional4 {
    pub num: R,
    pub den: Z,
}

fn bigint_abs(x: &Z) -> Z {
    if *x < Z::from(0) { -x } else { x.clone() }
}

fn bigint_gcd(a: &Z, b: &Z) -> Z {
    let mut x = bigint_abs(a);
    let mut y = bigint_abs(b);
    while y != Z::from(0) {
        let t = &x % &y;
        x = y;
        y = t;
    }
    x
}

impl ZFractional4 {
    pub fn from_ring(x: R) -> Self {
        Self { num: x, den: Z::from(1) }
    }

    pub fn zero() -> Self { Self::from_ring(R::zero()) }
    pub fn one() -> Self { Self::from_ring(R::one()) }

    pub fn is_zero(&self) -> bool { self.num.is_zero() }

    /// Reduce the fraction by dividing num and den by gcd of all coefficients and den.
    pub fn reduce(&self) -> Self {
        if self.num.is_zero() {
            return Self { num: R::zero(), den: Z::from(1) };
        }
        let mut g = bigint_abs(&self.den);
        for c in &self.num.0 {
            g = bigint_gcd(&g, c);
            if g == Z::from(1) { break; }
        }
        if g <= Z::from(1) {
            return self.clone();
        }
        let new_num = R(std::array::from_fn(|i| &self.num.0[i] / &g));
        let new_den = &self.den / &g;
        Self { num: new_num, den: new_den }
    }

    /// Addition: a/p + b/q = (a*q + b*p) / (p*q)
    pub fn add(&self, other: &Self) -> Self {
        let new_num = self.num.scale_big(&other.den).add(&other.num.scale_big(&self.den));
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    /// Subtraction: a/p - b/q = (a*q - b*p) / (p*q)
    pub fn sub(&self, other: &Self) -> Self {
        let new_num = self.num.scale_big(&other.den).sub(&other.num.scale_big(&self.den));
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    /// Multiplication: (a/p) * (b/q) = (a*b) / (p*q)
    pub fn mul(&self, other: &Self) -> Self {
        let new_num = self.num.mul(&other.num);
        let new_den = &self.den * &other.den;
        Self { num: new_num, den: new_den }.reduce()
    }

    /// Negation: -(a/p) = (-a)/p
    pub fn neg(&self) -> Self {
        Self { num: self.num.neg(), den: self.den.clone() }
    }

    /// Exact multiplicative inverse using Klein-4 adjugate:
    ///   (a/p)^-1 = adjGal(a) / (normQ(a) * p) if sign is positive
    ///              or -adjGal(a) / (-normQ(a) * p) if sign is negative
    /// Panics if self is zero.
    pub fn inv(&self) -> Self {
        assert!(!self.is_zero(), "ZFractional4::inv called on zero");
        let adj = self.num.adj_gal();
        let norm = self.num.norm_q();
        // normQ can be negative — we need den > 0
        let raw_den = &norm * &self.den;
        if raw_den > Z::from(0) {
            Self { num: adj, den: raw_den }.reduce()
        } else {
            Self { num: adj.neg(), den: -raw_den }.reduce()
        }
    }

    /// Division: self / other = self * other.inv()
    pub fn div(&self, other: &Self) -> Self {
        self.mul(&other.inv())
    }

    /// Verify x * x^-1 = 1 (returns true if identity holds exactly).
    pub fn verify_inv(&self) -> bool {
        if self.is_zero() { return false; }
        let prod = self.mul(&self.inv());
        // Check prod.num == prod.den * [1, 0, 0, 0]
        prod.num.0[0] == prod.den
            && prod.num.0[1] == Z::from(0)
            && prod.num.0[2] == Z::from(0)
            && prod.num.0[3] == Z::from(0)
    }

    /// Exact comparison in canonical real embedding.
    pub fn cmp_real(&self, other: &Self) -> std::cmp::Ordering {
        // Compare a/p vs b/q: compare a*q vs b*p (accounting for sign of denominators)
        let lhs = self.num.scale_big(&other.den);
        let rhs = other.num.scale_big(&self.den);
        let diff = lhs.sub(&rhs);
        match diff.sign_real_exact() {
            -1 => std::cmp::Ordering::Less,
            0 => std::cmp::Ordering::Equal,
            1 => std::cmp::Ordering::Greater,
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_basics() {
        let one = R::one();
        let phi = R::new(0, 1, 0, 0);
        let phi_sq = phi.mul(&phi);
        let phi_plus_one = phi.add(&one);
        assert_eq!(phi_sq, phi_plus_one, "phi^2 = phi + 1");

        let s2 = R::new(0, 0, 1, 0);
        let s2_sq = s2.mul(&s2);
        assert_eq!(s2_sq, R::new(2, 0, 0, 0), "sqrt(2)^2 = 2");
    }

    #[test]
    fn test_r_core_unimodular() {
        let r_core = R::new(13, 21, 0, 0);
        assert_eq!(r_core.norm_q(), Z::from(1), "N(phi^8) = 1");
    }

    #[test]
    fn test_klein4_adjugate() {
        let r_core = R::new(13, 21, 0, 0);
        let adj = r_core.adj_gal();
        let prod = r_core.mul(&adj);
        assert_eq!(prod, R::one(), "R_core * adjGal(R_core) = 1 (since N = 1)");
    }

    #[test]
    fn test_det_omega() {
        let r_core = R::new(13, 21, 0, 0);
        let r_core_inv = R::new(34, -21, 0, 0);
        let q_off = R::new(0, 0, -1, 1);
        // det(Omega) = R_core * R_core_inv - q_off^2
        //            = 1 - (phi-1)^2 * 2
        //            = 1 - (phi^2 - 2*phi + 1) * 2
        //            = 1 - (phi + 1 - 2*phi + 1) * 2
        //            = 1 - (2 - phi) * 2
        //            = 1 - 4 + 2*phi
        //            = -3 + 2*phi = phi^-3
        let det = r_core.mul(&r_core_inv).sub(&q_off.mul(&q_off));
        let phi = R::new(0, 1, 0, 0);
        let phi_cubed = phi.mul(&phi).mul(&phi);
        // phi^3 = phi^2 * phi = (phi+1)*phi = phi^2 + phi = 2*phi + 1
        assert_eq!(phi_cubed, R::new(1, 2, 0, 0));
        // det * phi^3 should = 1
        let check = det.mul(&phi_cubed);
        assert_eq!(check, R::one(), "det(Omega) * phi^3 = 1, so det = phi^-3");
    }

    #[test]
    fn test_zfractional4_inv() {
        // Test on phi (a simple algebraic number)
        let phi = ZFractional4::from_ring(R::new(0, 1, 0, 0));
        assert!(phi.verify_inv(), "phi * phi^-1 = 1");

        // Test on sqrt(2)
        let s2 = ZFractional4::from_ring(R::new(0, 0, 1, 0));
        assert!(s2.verify_inv(), "sqrt(2) * sqrt(2)^-1 = 1");

        // Test on phi + sqrt(2) (a generic element)
        let x = ZFractional4::from_ring(R::new(0, 1, 1, 0));
        assert!(x.verify_inv(), "(phi + sqrt(2)) * inv = 1");

        // Test on R_core = phi^8
        let rc = ZFractional4::from_ring(R::new(13, 21, 0, 0));
        assert!(rc.verify_inv(), "phi^8 * inv = 1");

        // Test on a fully general element
        let gen = ZFractional4::from_ring(R::new(3, -7, 2, 5));
        assert!(gen.verify_inv(), "generic (3 - 7*phi + 2*s2 + 5*phi*s2) * inv = 1");
    }

    #[test]
    fn test_zfractional4_arithmetic() {
        let a = ZFractional4::from_ring(R::new(0, 1, 0, 0)); // phi
        let b = ZFractional4::from_ring(R::one());              // 1
        let sum = a.add(&b);
        // phi + 1 = phi^2, so sum.num/sum.den should equal phi^2 = (1, 1, 0, 0)
        // After reduce: num = (1, 1, 0, 0), den = 1
        assert_eq!(sum.num.0[0], Z::from(1));
        assert_eq!(sum.num.0[1], Z::from(1));
        assert_eq!(sum.den, Z::from(1));

        // phi * phi = phi + 1 (phi^2 = phi + 1)
        let phi_sq = a.mul(&a);
        assert_eq!(phi_sq.num, R::new(1, 1, 0, 0));
        assert_eq!(phi_sq.den, Z::from(1));
    }

    #[test]
    fn test_zfractional4_division() {
        // (phi + sqrt(2)) / phi should give 1 + sqrt(2)/phi = 1 + sqrt(2)*(phi-1) = 1 + phi*sqrt(2) - sqrt(2)
        let numer = ZFractional4::from_ring(R::new(0, 1, 1, 0));
        let denom = ZFractional4::from_ring(R::new(0, 1, 0, 0));
        let result = numer.div(&denom);
        // Verify by multiplying back: result * phi should = phi + sqrt(2)
        let check = result.mul(&denom);
        // check.num / check.den should equal (0, 1, 1, 0) / 1
        let restored = check.sub(&numer);
        assert!(restored.is_zero(), "division round-trip failed");
    }

    #[test]
    fn test_trace_47phi3() {
        // Tr(Omega_AB^-1) = 47*phi^3 = 47*(2*phi + 1)
        let tr = R::new(47, 94, 0, 0); // 47 + 94*phi = 47*(1 + 2*phi) = 47*phi^3
        let phi_cubed = R::new(1, 2, 0, 0);
        let check = phi_cubed.scale_big(&Z::from(47));
        assert_eq!(tr, check, "47*phi^3 = 47 + 94*phi");
    }
}

impl std::ops::Add for R {
    type Output = R;
    fn add(self, rhs: R) -> R {
        R([
            &self.0[0] + &rhs.0[0],
            &self.0[1] + &rhs.0[1],
            &self.0[2] + &rhs.0[2],
            &self.0[3] + &rhs.0[3],
        ])
    }
}
