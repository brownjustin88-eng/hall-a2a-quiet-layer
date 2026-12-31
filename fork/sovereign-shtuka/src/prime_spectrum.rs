#![forbid(unsafe_code)]
//! Prime Spectrum Classifier and CRT Matrix Engine for R = Z[phi, sqrt(2)]
//!
//! Reference: "Exact 4×4 matrix multiplication in 47 multiplications over Z[φ,√2]"
//! (Justin's Google Search document, 20261228-2303)
//!
//! For every rational prime p, classifies the splitting behavior of
//! R/pR where R = Z[phi, sqrt(2)] = O_K for K = Q(sqrt(5), sqrt(2)):
//!
//!   Ramified (p=2):   F_4[eps]/(eps^2)       -- char 2 with nilpotents
//!   Ramified (p=5):   F_25[eps]/(eps^2)       -- char 5 with nilpotents  
//!   Totally Split:    F_p x F_p x F_p x F_p   -- p ≡ ±1, ±9 (mod 40)
//!   Partially Split:  F_{p^2} x F_{p^2}       -- one Legendre symbol +1, other -1
//!   Inert:            F_{p^4}                  -- both (5/p) = -1 and (2/p) = -1
//!
//! The totally-split primes give 4 independent scalar F_p lanes for CRT parallelism,
//! which is exactly what Meridian's split_crt4.rs (G35) uses with 6 hardcoded primes.
//! This module generalizes that to classify and use ANY prime.

/// Splitting type of a rational prime p in K = Q(sqrt(5), sqrt(2))
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitType {
    Ramified2,       // p = 2, discriminant factor
    Ramified5,       // p = 5, discriminant factor
    TotallySplit,    // R/pR = F_p^4, four scalar lanes
    PartiallySplit5, // (5/p)=1, (2/p)=-1: F_{p^2} x F_{p^2} via sqrt(5)
    PartiallySplit2, // (5/p)=-1, (2/p)=1: F_{p^2} x F_{p^2} via sqrt(2)
    Inert,           // R/pR = F_{p^4}, single degree-4 field
}

impl SplitType {
    pub fn num_lanes(&self) -> usize {
        match self {
            SplitType::TotallySplit => 4,
            SplitType::PartiallySplit5 | SplitType::PartiallySplit2 => 2,
            SplitType::Inert | SplitType::Ramified2 | SplitType::Ramified5 => 1,
        }
    }
}

/// Legendre symbol (a/p) for odd prime p.
/// Returns 1 if a is a QR mod p, -1 if NQR, 0 if p | a.
pub fn legendre(a: i64, p: u64) -> i64 {
    let p = p as i64;
    let a = ((a % p) + p) % p;
    if a == 0 { return 0; }
    // Euler criterion: a^((p-1)/2) mod p
    let exp = (p - 1) / 2;
    let result = mod_pow(a as u64, exp as u64, p as u64);
    if result == 1 { 1 }
    else if result == (p as u64) - 1 { -1 }
    else { 0 }
}

fn mod_pow(mut base: u64, mut exp: u64, modulus: u64) -> u64 {
    if modulus == 1 { return 0; }
    let mut result: u128 = 1;
    let m = modulus as u128;
    base %= modulus;
    let mut b = base as u128;
    while exp > 0 {
        if exp & 1 == 1 {
            result = result * b % m;
        }
        exp >>= 1;
        b = b * b % m;
    }
    result as u64
}

/// Classify a rational prime p in K = Q(sqrt(5), sqrt(2)).
/// Discriminant Delta_K = 2^8 * 5^2 = 6400.
pub fn classify_prime(p: u64) -> SplitType {
    if p == 2 { return SplitType::Ramified2; }
    if p == 5 { return SplitType::Ramified5; }

    let leg5 = legendre(5, p);
    let leg2 = legendre(2, p);

    match (leg5, leg2) {
        (1, 1) => SplitType::TotallySplit,    // both sqrt(5) and sqrt(2) exist mod p
        (1, -1) => SplitType::PartiallySplit5, // only sqrt(5) exists
        (-1, 1) => SplitType::PartiallySplit2, // only sqrt(2) exists
        (-1, -1) => SplitType::Inert,          // neither exists
        _ => unreachable!("Legendre symbol returned unexpected value"),
    }
}

/// For a totally-split prime p, find the four scalar images of (1, phi, sqrt(2), phi*sqrt(2)).
/// Returns (s5, s2) where s5^2 ≡ 5 (mod p) and s2^2 ≡ 2 (mod p),
/// giving phi_mod_p = (1 + s5) * inv(2) mod p.
/// The 4 lanes correspond to the 4 sign choices (±s5, ±s2).
pub struct SplitLaneData {
    pub p: u64,
    pub sqrt5_mod_p: u64,
    pub sqrt2_mod_p: u64,
    pub phi_mod_p: u64,     // (1 + sqrt5) / 2 mod p
    pub phi_inv_mod_p: u64, // phi^-1 = phi - 1 mod p
}

/// Find a square root of n mod p (Tonelli-Shanks).
pub fn mod_sqrt(n: u64, p: u64) -> Option<u64> {
    if p == 2 { return Some(n % 2); }
    let n = n % p;
    if n == 0 { return Some(0); }
    if legendre(n as i64, p) != 1 { return None; }

    // Factor p-1 = Q * 2^S
    let mut q = p - 1;
    let mut s: u32 = 0;
    while q % 2 == 0 { q /= 2; s += 1; }

    if s == 1 {
        // p ≡ 3 (mod 4)
        return Some(mod_pow(n, (p + 1) / 4, p));
    }

    // Find a quadratic non-residue z
    let mut z = 2u64;
    while legendre(z as i64, p) != -1 { z += 1; }

    let mut m = s;
    let mut c = mod_pow(z, q, p);
    let mut t = mod_pow(n, q, p);
    let mut r = mod_pow(n, (q + 1) / 2, p);

    loop {
        if t == 1 { return Some(r); }
        // Find least i such that t^(2^i) = 1
        let mut i: u32 = 1;
        let mut tmp = (t as u128 * t as u128 % p as u128) as u64;
        while tmp != 1 { tmp = (tmp as u128 * tmp as u128 % p as u128) as u64; i += 1; }

        let b = mod_pow(c, 1u64 << (m - i - 1), p);
        m = i;
        c = (b as u128 * b as u128 % p as u128) as u64;
        t = (t as u128 * c as u128 % p as u128) as u64;
        r = (r as u128 * b as u128 % p as u128) as u64;
    }
}

fn mod_inv(a: u64, p: u64) -> u64 {
    // Extended Euclidean via Fermat's little theorem
    mod_pow(a, p - 2, p)
}

/// Compute the 4-lane split data for a totally-split prime.
/// Returns None if p is not totally split.
pub fn split_lane_data(p: u64) -> Option<SplitLaneData> {
    if classify_prime(p) != SplitType::TotallySplit { return None; }

    let s5 = mod_sqrt(5, p)?;
    let s2 = mod_sqrt(2, p)?;
    let inv2 = mod_inv(2, p);
    let phi = (1 + s5) % p * inv2 % p;
    let phi_inv = (phi + p - 1) % p; // phi - 1 mod p (since phi^-1 = phi - 1)

    Some(SplitLaneData {
        p,
        sqrt5_mod_p: s5,
        sqrt2_mod_p: s2,
        phi_mod_p: phi,
        phi_inv_mod_p: phi_inv,
    })
}

/// Project a ring element (a, b, c, d) representing a + b*phi + c*sqrt(2) + d*phi*sqrt(2)
/// into a single F_p scalar using the lane's (s5, s2) sign choice.
/// Lane 0: (+s5, +s2), Lane 1: (+s5, -s2), Lane 2: (-s5, +s2), Lane 3: (-s5, -s2)
pub fn project_to_lane(a: i64, b: i64, c: i64, d: i64, data: &SplitLaneData, lane: usize) -> u64 {
    let p = data.p;
    let s5 = data.sqrt5_mod_p;
    let s2 = data.sqrt2_mod_p;
    let inv2 = mod_inv(2, p);

    // Choose signs for this lane
    let (sign5, sign2) = match lane {
        0 => (s5, s2),
        1 => (s5, p - s2),
        2 => (p - s5, s2),
        3 => (p - s5, p - s2),
        _ => panic!("lane must be 0..3"),
    };

    // phi_lane = (1 + sign5) * inv2 mod p
    let phi_lane = (1 + sign5) % p * inv2 % p;
    // sqrt2_lane = sign2
    let sqrt2_lane = sign2;

    // result = a + b*phi_lane + c*sqrt2_lane + d*phi_lane*sqrt2_lane (mod p)
    let pa = ((a % p as i64) + p as i64) as u128 % p as u128;
    let pb = ((b % p as i64) + p as i64) as u128 * phi_lane as u128 % p as u128;
    let pc = ((c % p as i64) + p as i64) as u128 * sqrt2_lane as u128 % p as u128;
    let pd = ((d % p as i64) + p as i64) as u128 * phi_lane as u128 % p as u128
        * sqrt2_lane as u128 % p as u128;

    ((pa + pb + pc + pd) % p as u128) as u64
}

/// A 4x4 matrix over F_p (single CRT lane).
#[derive(Debug, Clone)]
#[derive(PartialEq)]
pub struct Mat4Fp {
    pub entries: [[u64; 4]; 4],
    pub p: u64,
}

impl Mat4Fp {
    pub fn zero(p: u64) -> Self {
        Self { entries: [[0u64; 4]; 4], p }
    }

    pub fn identity(p: u64) -> Self {
        let mut m = Self::zero(p);
        for i in 0..4 { m.entries[i][i] = 1; }
        m
    }

    pub fn mul(&self, other: &Self) -> Self {
        assert_eq!(self.p, other.p);
        let p = self.p as u128;
        let mut result = Self::zero(self.p);
        for i in 0..4 {
            for j in 0..4 {
                let mut sum: u128 = 0;
                for k in 0..4 {
                    sum += self.entries[i][k] as u128 * other.entries[k][j] as u128;
                    sum %= p;
                }
                result.entries[i][j] = sum as u64;
            }
        }
        result
    }

    pub fn pow(&self, mut exp: u64) -> Self {
        let mut result = Self::identity(self.p);
        let mut base = self.clone();
        while exp > 0 {
            if exp & 1 == 1 {
                result = result.mul(&base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    pub fn trace(&self) -> u64 {
        let mut t: u128 = 0;
        let p = self.p as u128;
        for i in 0..4 {
            t = (t + self.entries[i][i] as u128) % p;
        }
        t as u64
    }

    pub fn det(&self) -> u64 {
        // Leibniz formula for 4x4 determinant
        let p = self.p as u128;
        let a = &self.entries;
        let mut det: i128 = 0;

        // Expand along first row using cofactors
        for j in 0..4 {
            let sign: i128 = if j % 2 == 0 { 1 } else { -1 };
            let minor = self.minor_3x3(0, j);
            det += sign * a[0][j] as i128 * minor as i128;
        }
        ((det % p as i128 + p as i128) % p as i128) as u64
    }

    fn minor_3x3(&self, skip_row: usize, skip_col: usize) -> u64 {
        let p = self.p as u128;
        let mut rows = Vec::with_capacity(3);
        for i in 0..4 {
            if i == skip_row { continue; }
            let mut row = Vec::with_capacity(3);
            for j in 0..4 {
                if j == skip_col { continue; }
                row.push(self.entries[i][j]);
            }
            rows.push(row);
        }
        // 3x3 determinant
        let a = rows[0][0] as u128;
        let b = rows[0][1] as u128;
        let c = rows[0][2] as u128;
        let d = rows[1][0] as u128;
        let e = rows[1][1] as u128;
        let f = rows[1][2] as u128;
        let g = rows[2][0] as u128;
        let h = rows[2][1] as u128;
        let i = rows[2][2] as u128;

        let pos = (a * e % p * i % p + b * f % p * g % p + c * d % p * h % p) % p;
        let neg = (c * e % p * g % p + b * d % p * i % p + a * f % p * h % p) % p;
        ((pos + p - neg) % p) as u64
    }
}

/// Find ALL totally-split primes up to a bound.
/// These are the primes usable for CRT 4-lane parallel matrix multiplication.
pub fn find_split_primes(bound: u64) -> Vec<u64> {
    let mut primes = Vec::new();
    for p in 2..=bound {
        if !is_prime(p) { continue; }
        if classify_prime(p) == SplitType::TotallySplit {
            primes.push(p);
        }
    }
    primes
}

fn is_prime(n: u64) -> bool {
    if n < 2 { return false; }
    if n < 4 { return true; }
    if n % 2 == 0 || n % 3 == 0 { return false; }
    let mut i = 5;
    while i * i <= n {
        if n % i == 0 || n % (i + 2) == 0 { return false; }
        i += 6;
    }
    true
}

/// Classify all primes up to bound and return a summary of splitting statistics.
pub fn splitting_statistics(bound: u64) -> (usize, usize, usize, usize, usize) {
    let mut ramified = 0;
    let mut split = 0;
    let mut partial5 = 0;
    let mut partial2 = 0;
    let mut inert = 0;
    for p in 2..=bound {
        if !is_prime(p) { continue; }
        match classify_prime(p) {
            SplitType::Ramified2 | SplitType::Ramified5 => ramified += 1,
            SplitType::TotallySplit => split += 1,
            SplitType::PartiallySplit5 => partial5 += 1,
            SplitType::PartiallySplit2 => partial2 += 1,
            SplitType::Inert => inert += 1,
        }
    }
    (ramified, split, partial5, partial2, inert)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legendre_symbols() {
        // (5/p) for small primes
        assert_eq!(legendre(5, 2), 1); // 5 ≡ 1 (mod 2)
        assert_eq!(legendre(5, 3), -1); // 5 is NQR mod 3
        assert_eq!(legendre(5, 7), -1);
        assert_eq!(legendre(5, 11), 1); // 5 ≡ 4 ≡ 2^2... actually 5 mod 11, 5^5 mod 11
        assert_eq!(legendre(5, 31), 1); // 31 ≡ -9 ≡ 31 mod 40
    }

    #[test]
    fn test_classify_ramified() {
        assert_eq!(classify_prime(2), SplitType::Ramified2);
        assert_eq!(classify_prime(5), SplitType::Ramified5);
    }

    #[test]
    fn test_classify_totally_split() {
        // p ≡ ±1, ±9 (mod 40) should be totally split
        // p=31: 31 mod 40 = 31 ≡ -9 (mod 40) → totally split
        assert_eq!(classify_prime(31), SplitType::TotallySplit);
        // p=41: 41 mod 40 = 1 → totally split
        assert_eq!(classify_prime(41), SplitType::TotallySplit);
        // p=89: 89 mod 40 = 9 → totally split
        assert_eq!(classify_prime(89), SplitType::TotallySplit);
        // p=79: 79 mod 40 = 39 ≡ -1 → totally split
        assert_eq!(classify_prime(79), SplitType::TotallySplit);
    }

    #[test]
    fn test_classify_inert() {
        // Need (5/p) = -1 AND (2/p) = -1
        // p=3: (5/3) = (2/3) = -1? 5 mod 3 = 2, 2^1 mod 3 = 2 ≠ 1 → (5/3) = -1
        //   (2/3): 2^1 mod 3 = 2 ≠ 1 → -1. Both -1 → inert
        assert_eq!(classify_prime(3), SplitType::Inert);
        // p=13: (5/13)? 5^6 mod 13 = 15625 mod 13... let's compute
        // 5^2=25≡12, 5^3≡60≡8, 5^6≡64≡12≡-1 → (5/13)=-1
        // (2/13)? 2^6=64≡12≡-1 → (2/13)=-1 → inert
        assert_eq!(classify_prime(13), SplitType::Inert);
    }

    #[test]
    fn test_mod_sqrt() {
        // sqrt(5) mod 31: 31 is totally split
        let s5 = mod_sqrt(5, 31).unwrap();
        assert_eq!((s5 as u128 * s5 as u128 % 31) as u64, 5);

        let s2 = mod_sqrt(2, 31).unwrap();
        assert_eq!((s2 as u128 * s2 as u128 % 31) as u64, 2);
    }

    #[test]
    fn test_split_lane_data() {
        let data = split_lane_data(31).unwrap();
        assert_eq!(data.p, 31);
        assert_eq!(data.sqrt5_mod_p * data.sqrt5_mod_p % 31, 5);
        assert_eq!(data.sqrt2_mod_p * data.sqrt2_mod_p % 31, 2);
        // phi * phi_inv ≡ 1 (mod 31)? No, phi^-1 = phi - 1
        // phi * (phi - 1) = phi^2 - phi = (phi + 1) - phi = 1
        let check = data.phi_mod_p as u128 * data.phi_inv_mod_p as u128 % 31;
        assert_eq!(check as u64, 1, "phi * phi^-1 should be 1 mod 31");
    }

    #[test]
    fn test_mat4_identity() {
        let id = Mat4Fp::identity(31);
        let id2 = id.mul(&id);
        for i in 0..4 {
            for j in 0..4 {
                assert_eq!(id2.entries[i][j], if i == j { 1 } else { 0 });
            }
        }
    }

    #[test]
    fn test_splitting_statistics_chebotarev() {
        // Chebotarev density: among primes to 1000,
        // totally split ~ 1/4, partially split ~ 1/2, inert ~ 1/4
        let (ram, split, p5, p2, inert) = splitting_statistics(1000);
        let total = ram + split + p5 + p2 + inert;
        assert_eq!(ram, 2); // exactly p=2 and p=5
        // Rough density checks (not strict, just sanity)
        assert!(split > 20, "Expected >20 totally split primes below 1000, got {}", split);
        assert!(inert > 20, "Expected >20 inert primes below 1000, got {}", inert);
        let partial = p5 + p2;
        assert!(partial > 40, "Expected >40 partially split primes below 1000, got {}", partial);
        // Total should be number of primes below 1000
        assert_eq!(total, 168, "There are 168 primes below 1000");
    }

    #[test]
    fn test_find_split_primes() {
        let splits = find_split_primes(200);
        // Verify p ≡ ±1, ±9 (mod 40) for all
        for &p in &splits {
            let r = p % 40;
            assert!(
                r == 1 || r == 9 || r == 31 || r == 39,
                "Split prime {} has residue {} mod 40, expected ±1 or ±9",
                p, r
            );
        }
        // First few should be 31, 41, 71, 79, 89...
        assert!(splits.contains(&31));
        assert!(splits.contains(&41));
        assert!(splits.contains(&79));
        assert!(splits.contains(&89));
    }

    #[test]
    fn test_crt_projection_roundtrip() {
        // For a totally-split prime, projecting (1, 0, 0, 0) should give 1 in all lanes
        let data = split_lane_data(41).unwrap();
        for lane in 0..4 {
            assert_eq!(project_to_lane(1, 0, 0, 0, &data, lane), 1);
        }
        // Projecting (0, 1, 0, 0) = phi should give phi_lane in each lane
        let phi_0 = project_to_lane(0, 1, 0, 0, &data, 0);
        let phi_1 = project_to_lane(0, 1, 0, 0, &data, 1);
        // phi^2 = phi + 1, so phi_lane^2 ≡ phi_lane + 1 (mod 41)
        assert_eq!(phi_0 * phi_0 % 41, (phi_0 + 1) % 41, "phi^2 = phi + 1 in lane 0");
        assert_eq!(phi_1 * phi_1 % 41, (phi_1 + 1) % 41, "phi^2 = phi + 1 in lane 1");
    }
}
