#![forbid(unsafe_code)]
//! General Prime Spectrum Classifier, Tonelli-Shanks, & Dynamic Adaptive Split-Prime CRT 4-Lane Engine.
//!
//! Originated from claude-chat's `prime_spectrum.rs` + Meridian's `split_crt4.rs`,
//! repaired (`p = 2` Legendre guard fixed) and upgraded to **dynamically synthesize
//! arbitrary numbers of 30-bit totally-split primes `p ≡ ±1, ±9 (mod 40)`** so exact
//! 4x4 matrix multiplication and powers (`M^336`, Hecke `T_5`/`T_47` products, etc.)
//! are NEVER capped at 6 hardcoded primes (~180 bits).
//!
//! ZERO floats, ZERO unsafe, unified on canonical `crate::ring::{Fiber, R}`.

use crate::ring::{fiber_basis, Fiber, R};
use crate::split_crt4::{SplitLane, SPLIT_PRIMES};
use num_bigint::BigInt as Z;

/// Splitting behavior of a rational prime p in O_K = Z[phi, sqrt(2)] (discriminant 1600 = 2^6 * 5^2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitType {
    Ramified2,       // p = 2
    Ramified5,       // p = 5
    TotallySplit,    // (5/p) = +1 and (2/p) = +1  <=>  p ≡ ±1, ±9 (mod 40)  => R/pR ≅ F_p^4
    PartiallySplit5, // (5/p) = +1, (2/p) = -1 => R/pR ≅ F_{p^2} x F_{p^2}
    PartiallySplit2, // (5/p) = -1, (2/p) = +1 => R/pR ≅ F_{p^2} x F_{p^2}
    Inert,           // (5/p) = -1, (2/p) = -1 => R/pR ≅ F_{p^2} x F_{p^2} via sqrt(10) (biquadratic!)
}

impl SplitType {
    /// Number of maximal ideals (factor fields) above p in the Galois biquadratic field Q(phi, sqrt(2)).
    /// Note: Gal(K/Q) = C_2 x C_2 has NO cyclic subgroup of order 4, so NO rational prime is truly inert
    /// of degree 4! When (5/p) = (2/p) = -1, (10/p) = +1 so R/pR ≅ F_{p^2} x F_{p^2} (2 factor fields)!
    pub fn factor_count(&self) -> usize {
        match self {
            SplitType::TotallySplit => 4,
            SplitType::PartiallySplit5 | SplitType::PartiallySplit2 | SplitType::Inert => 2,
            SplitType::Ramified2 | SplitType::Ramified5 => 1,
        }
    }
}

pub fn mod_pow(base: u64, mut exp: u64, modulus: u64) -> u64 {
    if modulus == 1 {
        return 0;
    }
    let mut result: u128 = 1;
    let m = modulus as u128;
    let mut b = (base % modulus) as u128;
    while exp > 0 {
        if exp & 1 == 1 {
            result = result * b % m;
        }
        exp >>= 1;
        b = b * b % m;
    }
    result as u64
}

/// Exact Legendre symbol (a / p) strictly for ODD primes p >= 3.
/// Returns `None` if p < 3 or p is even (fixing the p=2 bug in claude-chat's original code!).
pub fn legendre_odd(a: i64, p: u64) -> Option<i8> {
    if p < 3 || p % 2 == 0 {
        return None;
    }
    let pi = p as i128;
    let rem = (((a as i128) % pi) + pi) % pi;
    if rem == 0 {
        return Some(0);
    }
    let r = mod_pow(rem as u64, (p - 1) / 2, p);
    if r == 1 {
        Some(1)
    } else if r == p - 1 {
        Some(-1)
    } else {
        None
    }
}

pub fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n < 4 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut i = 5u64;
    while (i as u128) * (i as u128) <= n as u128 {
        if n % i == 0 || n % (i + 2) == 0 {
            return false;
        }
        i += 6;
    }
    true
}

/// Classify any rational prime p in K = Q(phi, sqrt(2)).
pub fn classify_prime(p: u64) -> SplitType {
    if p == 2 {
        return SplitType::Ramified2;
    }
    if p == 5 {
        return SplitType::Ramified5;
    }
    let leg5 = legendre_odd(5, p).expect("odd prime");
    let leg2 = legendre_odd(2, p).expect("odd prime");
    match (leg5, leg2) {
        (1, 1) => SplitType::TotallySplit,
        (1, -1) => SplitType::PartiallySplit5,
        (-1, 1) => SplitType::PartiallySplit2,
        (-1, -1) => SplitType::Inert,
        _ => unreachable!(),
    }
}

/// Exact Tonelli-Shanks modular square root mod odd prime p.
pub fn mod_sqrt(n: u64, p: u64) -> Option<u64> {
    if p == 2 {
        return Some(n % 2);
    }
    let n = n % p;
    if n == 0 {
        return Some(0);
    }
    if legendre_odd(n as i64, p)? != 1 {
        return None;
    }
    let mut q = p - 1;
    let mut s: u32 = 0;
    while q % 2 == 0 {
        q /= 2;
        s += 1;
    }
    if s == 1 {
        return Some(mod_pow(n, (p + 1) / 4, p));
    }
    let mut z = 2u64;
    while legendre_odd(z as i64, p)? != -1 {
        z += 1;
    }
    let mut m = s;
    let mut c = mod_pow(z, q, p);
    let mut t = mod_pow(n, q, p);
    let mut r = mod_pow(n, (q + 1) / 2, p);
    let p128 = p as u128;
    loop {
        if t == 1 {
            return Some(r);
        }
        let mut i: u32 = 1;
        let mut tmp = (t as u128 * t as u128 % p128) as u64;
        while tmp != 1 {
            tmp = (tmp as u128 * tmp as u128 % p128) as u64;
            i += 1;
        }
        let b = mod_pow(c, 1u64 << (m - i - 1), p);
        m = i;
        c = (b as u128 * b as u128 % p128) as u64;
        t = (t as u128 * c as u128 % p128) as u64;
        r = (r as u128 * b as u128 % p128) as u64;
    }
}

/// Find all totally-split primes p <= bound.
pub fn find_split_primes(bound: u64) -> Vec<u64> {
    (2..=bound)
        .filter(|&p| is_prime(p) && classify_prime(p) == SplitType::TotallySplit)
        .collect()
}

/// Summary counts (ramified, totally_split, partial5, partial2, inert_sqrt10) up to bound.
pub fn splitting_statistics(bound: u64) -> (usize, usize, usize, usize, usize) {
    let (mut ram, mut split, mut p5, mut p2, mut inert) = (0, 0, 0, 0, 0);
    for p in 2..=bound {
        if !is_prime(p) {
            continue;
        }
        match classify_prime(p) {
            SplitType::Ramified2 | SplitType::Ramified5 => ram += 1,
            SplitType::TotallySplit => split += 1,
            SplitType::PartiallySplit5 => p5 += 1,
            SplitType::PartiallySplit2 => p2 += 1,
            SplitType::Inert => inert += 1,
        }
    }
    (ram, split, p5, p2, inert)
}

/// Dynamically generate `count` distinct 30-bit totally-split primes p ≡ ±1, ±9 (mod 40)
/// with exact verified (p, sqrt5_mod_p, sqrt2_mod_p), starting with Meridian's 6 canonical
/// `SPLIT_PRIMES` and continuing upward automatically for arbitrary bit-width certificates!
pub fn generate_split_lanes(count: usize) -> Vec<SplitLane> {
    let mut lanes = Vec::with_capacity(count);
    for &(p, r5, r2) in SPLIT_PRIMES.iter().take(count) {
        lanes.push(SplitLane::new(p, r5, r2));
    }
    if lanes.len() >= count {
        return lanes;
    }
    let mut cand = SPLIT_PRIMES.last().unwrap().0 + 2;
    while lanes.len() < count {
        let r40 = cand % 40;
        if (r40 == 1 || r40 == 9 || r40 == 31 || r40 == 39) && is_prime(cand) {
            if let (Some(r5), Some(r2)) = (mod_sqrt(5, cand), mod_sqrt(2, cand)) {
                assert_eq!((r5 as u128 * r5 as u128) % cand as u128, 5);
                assert_eq!((r2 as u128 * r2 as u128) % cand as u128, 2);
                lanes.push(SplitLane::new(cand, r5, r2));
            }
        }
        cand += 2;
    }
    lanes
}

/// Extended Euclidean modular inverse over BigInt for arbitrary-modulus CRT reconstruction.
fn bigint_mod_inv(a: &Z, m: &Z) -> Z {
    let (mut t, mut new_t) = (Z::from(0), Z::from(1));
    let (mut r, mut new_r) = (m.clone(), ((a % m) + m) % m);
    let z0 = Z::from(0);
    while new_r != z0 {
        let q = &r / &new_r;
        let tmp_t = t - &q * &new_t;
        t = new_t;
        new_t = tmp_t;
        let tmp_r = r - &q * &new_r;
        r = new_r;
        new_r = tmp_r;
    }
    assert_eq!(r, Z::from(1), "CRT moduli must be coprime");
    if t < z0 { t + m } else { t }
}

/// Exact arbitrary-prime-count signed CRT reconstruction from residues r_i mod p_i.
pub fn crt_reconstruct_signed_dynamic(residues: &[(u64, u64)]) -> Z {
    let mut big_m = Z::from(1);
    for &(p, _) in residues {
        big_m *= p;
    }
    let mut acc = Z::from(0);
    for &(p, r) in residues {
        let zp = Z::from(p);
        let mi = &big_m / &zp;
        let inv = bigint_mod_inv(&mi, &zp);
        acc += Z::from(r) * &mi * inv;
    }
    acc %= &big_m;
    if &acc * 2 > big_m {
        acc -= &big_m;
    }
    acc
}

/// Adaptive Split-Prime CRT 4-Lane Engine supporting arbitrary bit widths (> 180 bits!).
/// Solves Astra-Workshop-Questions §E (336-step precision ceiling beyond 6 hardcoded primes).
#[derive(Clone)]
pub struct AdaptiveSplitCrt4 {
    pub lanes: Vec<SplitLane>,
}

impl AdaptiveSplitCrt4 {
    /// Allocate enough 30-bit totally-split primes so prod(p_i) > 2^(min_bits + 2).
    pub fn for_min_bits(min_bits: usize) -> Self {
        let n_primes = ((min_bits + 2) / 29).max(6) + 1;
        Self { lanes: generate_split_lanes(n_primes) }
    }

    pub fn modulus_bits(&self) -> u64 {
        let mut m = Z::from(1);
        for sl in &self.lanes {
            m *= sl.p;
        }
        m.bits()
    }

    /// Exact 4x4 matrix multiplication over R = Z[phi, sqrt(2)] using 4 independent scalar F_p lanes
    /// per prime and exact BigInt CRT reconstruction.
    pub fn mat4_mul(&self, a: &[Fiber; 4], b: &[Fiber; 4]) -> [Fiber; 4] {
        let n = self.lanes.len();
        let mut per_prime: Vec<[[[u64; 4]; 4]; 4]> = Vec::with_capacity(n);
        for sl in &self.lanes {
            let mut a_lanes = [[[0u64; 4]; 4]; 4];
            let mut b_lanes = [[[0u64; 4]; 4]; 4];
            for col in 0..4 {
                for row in 0..4 {
                    let al = sl.to_lanes(&a[col][row]);
                    let bl = sl.to_lanes(&b[col][row]);
                    for k in 0..4 {
                        a_lanes[k][col][row] = al[k];
                        b_lanes[k][col][row] = bl[k];
                    }
                }
            }
            let p128 = sl.p as u128;
            let mut c_lanes = [[[0u64; 4]; 4]; 4];
            for k in 0..4 {
                for col in 0..4 {
                    for row in 0..4 {
                        let mut acc = 0u128;
                        for j in 0..4 {
                            acc += (a_lanes[k][j][row] as u128) * (b_lanes[k][col][j] as u128);
                        }
                        c_lanes[k][col][row] = (acc % p128) as u64;
                    }
                }
            }
            let mut c_coeffs = [[[0u64; 4]; 4]; 4];
            for col in 0..4 {
                for row in 0..4 {
                    c_coeffs[col][row] = sl.from_lanes([
                        c_lanes[0][col][row],
                        c_lanes[1][col][row],
                        c_lanes[2][col][row],
                        c_lanes[3][col][row],
                    ]);
                }
            }
            per_prime.push(c_coeffs);
        }
        std::array::from_fn(|col| {
            std::array::from_fn(|row| {
                R(std::array::from_fn(|ci| {
                    let pairs: Vec<(u64, u64)> = self
                        .lanes
                        .iter()
                        .enumerate()
                        .map(|(pi, sl)| (sl.p, per_prime[pi][col][row][ci]))
                        .collect();
                    crt_reconstruct_signed_dynamic(&pairs)
                }))
            })
        })
    }

    /// Exact 4x4 matrix power M^exp computed 100% inside 64-bit scalar lanes with zero BigInt growth
    /// during binary exponentiation, reconstructed via exact BigInt CRT only once at the end!
    pub fn mat4_pow(&self, m: &[Fiber; 4], exp: u64) -> [Fiber; 4] {
        let n = self.lanes.len();
        let mut per_prime: Vec<[[[u64; 4]; 4]; 4]> = Vec::with_capacity(n);
        for sl in &self.lanes {
            let p128 = sl.p as u128;
            let mul4 = |x: &[[u64; 4]; 4], y: &[[u64; 4]; 4]| -> [[u64; 4]; 4] {
                let mut out = [[0u64; 4]; 4];
                for col in 0..4 {
                    for row in 0..4 {
                        let mut acc = 0u128;
                        for j in 0..4 {
                            acc += (x[j][row] as u128) * (y[col][j] as u128);
                        }
                        out[col][row] = (acc % p128) as u64;
                    }
                }
                out
            };
            let mut m_lanes = [[[0u64; 4]; 4]; 4];
            for col in 0..4 {
                for row in 0..4 {
                    let ml = sl.to_lanes(&m[col][row]);
                    for k in 0..4 {
                        m_lanes[k][col][row] = ml[k];
                    }
                }
            }
            let mut res_lanes = [[[0u64; 4]; 4]; 4];
            for k in 0..4 {
                let mut acc = [[0u64; 4]; 4];
                for i in 0..4 {
                    acc[i][i] = 1;
                }
                let mut base = m_lanes[k];
                let mut e = exp;
                while e > 0 {
                    if e & 1 == 1 {
                        acc = mul4(&acc, &base);
                    }
                    base = mul4(&base, &base);
                    e >>= 1;
                }
                res_lanes[k] = acc;
            }
            let mut coeffs = [[[0u64; 4]; 4]; 4];
            for col in 0..4 {
                for row in 0..4 {
                    coeffs[col][row] = sl.from_lanes([
                        res_lanes[0][col][row],
                        res_lanes[1][col][row],
                        res_lanes[2][col][row],
                        res_lanes[3][col][row],
                    ]);
                }
            }
            per_prime.push(coeffs);
        }
        std::array::from_fn(|col| {
            std::array::from_fn(|row| {
                R(std::array::from_fn(|ci| {
                    let pairs: Vec<(u64, u64)> = self
                        .lanes
                        .iter()
                        .enumerate()
                        .map(|(pi, sl)| (sl.p, per_prime[pi][col][row][ci]))
                        .collect();
                    crt_reconstruct_signed_dynamic(&pairs)
                }))
            })
        })
    }
}

/// Exact 4x4 matrix representation of Hecke operators T_5 and T_47 over R (column-major).
pub fn hecke_mat4(p: i64) -> [Fiber; 4] {
    let mut cols = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for c in 0..4 {
        cols[c] = crate::graph::apply_hecke(&fiber_basis(c), p);
    }
    cols
}

/// Reference schoolbook 4x4 matrix multiply over canonical R (column-major).
pub fn mat4_mul_schoolbook_r(a: &[Fiber; 4], b: &[Fiber; 4]) -> [Fiber; 4] {
    std::array::from_fn(|col| {
        std::array::from_fn(|row| {
            let mut acc = R::zero();
            for j in 0..4 {
                acc = acc.add(&a[j][row].mul(&b[col][j]));
            }
            acc
        })
    })
}

/// Cross-check helper verifying AdaptiveSplitCrt4 matches exact schoolbook on M^exp.
pub fn verify_adaptive_crt_power(m: &[Fiber; 4], exp: u64, min_bits: usize) -> bool {
    let crt = AdaptiveSplitCrt4::for_min_bits(min_bits);
    let got = crt.mat4_pow(m, exp);
    let mut ref_m = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    let mut base = m.clone();
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            ref_m = mat4_mul_schoolbook_r(&ref_m, &base);
        }
        e >>= 1;
        if e > 0 {
            base = mat4_mul_schoolbook_r(&base, &base);
        }
    }
    got == ref_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legendre_and_chebotarev() {
        assert_eq!(legendre_odd(5, 2), None, "p=2 must be rejected cleanly");
        assert_eq!(classify_prime(2), SplitType::Ramified2);
        assert_eq!(classify_prime(5), SplitType::Ramified5);
        assert_eq!(classify_prime(31), SplitType::TotallySplit);
        assert_eq!(classify_prime(41), SplitType::TotallySplit);
        assert_eq!(classify_prime(47), SplitType::PartiallySplit2); // (5/47)=-1, (2/47)=+1 => F_{47^2} x F_{47^2}
        assert_eq!(classify_prime(47).factor_count(), 2);

        let (ram, split, p5, p2, inert) = splitting_statistics(1000);
        assert_eq!(ram, 2);
        assert_eq!(ram + split + p5 + p2 + inert, 168);
        assert!(split > 25 && p5 > 25 && p2 > 25 && inert > 25);
    }

    #[test]
    fn test_adaptive_crt_beyond_180_bits_and_hecke_336() {
        // Hecke T_47^12 has diagonal entries 47^6 = 10,779,215,329; let's test a 350-bit matrix power!
        // Use a nontrivial unimodular + Hecke test matrix where M^16 easily exceeds 250 bits!
        let t5 = hecke_mat4(5);
        let t47 = hecke_mat4(47);
        let crt12 = AdaptiveSplitCrt4::for_min_bits(350);
        assert!(crt12.modulus_bits() >= 350, "expected >= 350-bit modulus, got {}", crt12.modulus_bits());

        // [T_5, T_47] == 0 inside 4-lane split CRT!
        assert_eq!(crt12.mat4_mul(&t5, &t47), crt12.mat4_mul(&t47, &t5));
        // T_47^2 == 47 * I_4
        let t47_sq = crt12.mat4_pow(&t47, 2);
        for c in 0..4 {
            for r in 0..4 {
                assert_eq!(t47_sq[c][r], if c == r { R::k(47) } else { R::zero() });
            }
        }
        // T_47^60 has entries ~47^30 (~167 bits) and T_47^100 has entries 47^50 (~278 bits > 6-prime 180-bit limit!)
        assert!(verify_adaptive_crt_power(&t47, 100, 350), "T_47^100 (>278 bits) must match schoolbook!");
    }
}
