//! L0: Exact Zero-Float Biquadratic Ring R = Z[phi, sqrt(2)], FactoredR exponent guard,
//! Fiber4, Galois-averaged positive-definite trace inner product, and finite-field reductions.
//! ZERO f32/f64 anywhere in this crate.

use num_bigint::BigInt as Z;
use std::array::from_fn;

/// Exact element a + b*phi + c*sqrt(2) + d*phi*sqrt(2) in R = Z[phi, sqrt(2)].
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct R(pub [Z; 4]);

impl R {
    pub fn new(a: i64, b: i64, c: i64, d: i64) -> Self {
        Self([a, b, c, d].map(Z::from))
    }

    pub fn from_big(a: Z, b: Z, c: Z, d: Z) -> Self {
        Self([a, b, c, d])
    }

    pub fn k(i: i64) -> Self {
        Self::new(i, 0, 0, 0)
    }

    pub fn zero() -> Self {
        Self::k(0)
    }

    pub fn one() -> Self {
        Self::k(1)
    }

    pub fn phi_unit() -> Self {
        Self::new(0, 1, 0, 0)
    }

    pub fn sqrt2() -> Self {
        Self::new(0, 0, 1, 0)
    }

    pub fn sqrt5() -> Self {
        Self::new(-1, 2, 0, 0)
    }

    /// R_core = phi^8 = 13 + 21*phi (unimodular, Norm = +1).
    pub fn core() -> Self {
        Self::new(13, 21, 0, 0)
    }

    /// R_core^(-1) = phi^(-8) = 34 - 21*phi.
    pub fn core_inv() -> Self {
        Self::new(34, -21, 0, 0)
    }

    /// Off-diagonal forward shear entry q = (phi - 1)*sqrt(2) = -sqrt(2) + phi*sqrt(2).
    pub fn q_off() -> Self {
        Self::new(0, 0, -1, 1)
    }

    pub fn is_zero(&self) -> bool {
        let z0 = Z::from(0);
        self.0.iter().all(|c| *c == z0)
    }

    pub fn add(&self, y: &Self) -> Self {
        Self(from_fn(|i| &self.0[i] + &y.0[i]))
    }

    pub fn sub(&self, y: &Self) -> Self {
        Self(from_fn(|i| &self.0[i] - &y.0[i]))
    }

    pub fn neg(&self) -> Self {
        Self(from_fn(|i| -&self.0[i]))
    }

    pub fn scale(&self, n: i64) -> Self {
        Self(from_fn(|i| &self.0[i] * n))
    }

    pub fn scale_big(&self, n: &Z) -> Self {
        Self(from_fn(|i| &self.0[i] * n))
    }

    /// Exact 9-multiply nested Karatsuba multiplication over R = Z[phi, sqrt(2)]
    /// (bit-for-bit identical to Lean 4 mulKaratsuba_eq_mul and Verilator biquad_karatsuba_alu.sv!).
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
            m3_0 - m1_0 - m2_0,
            m3_1 - m1_1 - m2_1,
        ])
    }

    /// Reference 16-multiply direct schoolbook formula (used to cross-verify 9-mul Karatsuba).
    pub fn mul_schoolbook(&self, y: &Self) -> Self {
        let [a, b, c, d] = &self.0;
        let [e, f, g, h] = &y.0;
        Self([
            a * e + b * f + (c * g + d * h) * 2,
            a * f + b * e + b * f + (c * h + d * g + d * h) * 2,
            a * g + c * e + b * h + d * f,
            a * h + d * e + b * g + c * f + b * h + d * f,
        ])
    }

    /// Exact zero-float sign of (a + b*phi) in the canonical real embedding phi = (1 + sqrt(5))/2.
    pub fn zphi_sign_exact(a: &Z, b: &Z) -> i8 {
        let z0 = Z::from(0);
        // a + b*phi = ((2a + b) + b*sqrt(5)) / 2
        let p = a * 2 + b;
        let sp = if p > z0 { 1 } else if p < z0 { -1 } else { 0 };
        let sq = if *b > z0 { 1 } else if *b < z0 { -1 } else { 0 };
        if sp == 0 && sq == 0 {
            return 0;
        }
        if sp >= 0 && sq >= 0 {
            return 1;
        }
        if sp <= 0 && sq <= 0 {
            return -1;
        }
        let lhs = &p * &p;
        let rhs = b * b * 5;
        if sp > 0 {
            if lhs > rhs { 1 } else if lhs < rhs { -1 } else { 0 }
        } else {
            if rhs > lhs { 1 } else if rhs < lhs { -1 } else { 0 }
        }
    }

    /// Exact zero-float sign of (a + b*phi + c*sqrt(2) + d*phi*sqrt(2)) in the canonical real embedding.
    pub fn sign_real_exact(&self) -> i8 {
        let [a, b, c, d] = &self.0;
        let sa = Self::zphi_sign_exact(a, b);
        let sb = Self::zphi_sign_exact(c, d);
        if sa == 0 && sb == 0 {
            return 0;
        }
        if sa >= 0 && sb >= 0 {
            return 1;
        }
        if sa <= 0 && sb <= 0 {
            return -1;
        }
        // Compare alpha^2 vs 2*beta^2 inside Z[phi]:
        let diff0 = a * a + b * b - (c * c + d * d) * 2;
        let diff1 = a * b * 2 + b * b - (c * d * 2 + d * d) * 2;
        let cmp = Self::zphi_sign_exact(&diff0, &diff1);
        if sa > 0 { cmp } else { -cmp }
    }

    pub fn cmp_real_exact(&self, other: &Self) -> std::cmp::Ordering {
        match self.sub(other).sign_real_exact() {
            -1 => std::cmp::Ordering::Less,
            0 => std::cmp::Ordering::Equal,
            1 => std::cmp::Ordering::Greater,
            _ => unreachable!(),
        }
    }

    /// Exact lossless 23-bit packing of R/47R (47^4 = 4,879,681 < 2^23).
    pub fn pack_mod47(&self) -> u32 {
        let m = self.mod_p(47);
        ((((m[0] as u32) * 47 + (m[1] as u32)) * 47 + (m[2] as u32)) * 47) + (m[3] as u32)
    }

    /// Galois conjugation sigma_phi: phi -> 1 - phi, sqrt(2) -> sqrt(2).
    pub fn sigma_phi(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a + b, -b, c + d, -d])
    }

    /// Galois conjugation sigma_s2: phi -> phi, sqrt(2) -> -sqrt(2).
    pub fn sigma_s2(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a.clone(), b.clone(), -c, -d])
    }

    /// Full Klein-four Galois involution sigma = sigma_phi o sigma_s2.
    /// Fixes logos_core.rs bug where only sigma_phi was called!
    pub fn sigma(&self) -> Self {
        let [a, b, c, d] = &self.0;
        Self([a + b, -b, -(c + d), d.clone()])
    }

    /// Full biquadratic field norm N_{Q(phi,sqrt(2))/Q}(x) in Z.
    pub fn norm_q(&self) -> Z {
        let x = self.mul(&self.sigma_s2());
        x.mul(&x.sigma_phi()).0[0].clone()
    }

    /// Positive-definite Galois-averaged trace quadratic form in Z_{>= 0}:
    ///   q(a,b,c,d) = (2a + b)^2 + 5 b^2 + 2(2c + d)^2 + 10 d^2 = sum_{g in Gal} g(x)^2 * 4?
    /// Exact: for x = a + b*phi + c*s2 + d*phi*s2,
    ///   sum_{4 conjugates} (2*g(x))^2 / 4 = (2a+b)^2 + 5b^2 + 2(2c+d)^2 + 10d^2.
    ///   q(1) = 4, q(R_core = 13+21*phi) = 47^2 + 5*21^2 = 4414.
    pub fn trace_form_q(&self) -> Z {
        let [a, b, c, d] = &self.0;
        let u = a * 2 + b;
        let v = c * 2 + d;
        &u * &u + b * b * 5 + &v * &v * 2 + d * d * 10
    }

    /// Exact algebraic inverse in Q(phi, sqrt(2)): returns (adj_x, det_z) with x * adj_x = det_z.
    /// Because x * sigma_s2(x) lies in Z[phi], multiplying by its sigma_phi conjugate gives Norm(x) in Z!
    pub fn exact_rational_inv(&self) -> (Self, Z) {
        let x_s2 = self.sigma_s2();
        let in_zphi = self.mul(&x_s2);
        let zphi_conj = in_zphi.sigma_phi();
        let adj = x_s2.mul(&zphi_conj);
        let denom = in_zphi.mul(&zphi_conj).0[0].clone();
        (adj, denom)
    }

    /// Canonical non-negative modulo p on each basis coordinate.
    pub fn mod_p(&self, p: i64) -> [i64; 4] {
        let zp = Z::from(p);
        from_fn(|i| {
            let mut r = &self.0[i] % &zp;
            if r < Z::from(0) {
                r += &zp;
            }
            let (_, digits) = r.to_u64_digits();
            if digits.is_empty() { 0 } else { digits[0] as i64 }
        })
    }

    /// Deterministic canonical byte serialization for SHA/FNV hashing and atomic checkpoints.
    pub fn write_bytes(&self, out: &mut Vec<u8>) {
        for z in &self.0 {
            let b = z.to_signed_bytes_le();
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            out.extend_from_slice(&b);
        }
    }

    pub fn read_bytes(slice: &mut &[u8]) -> Result<Self, String> {
        let mut arr: Vec<Z> = Vec::with_capacity(4);
        for _ in 0..4 {
            if slice.len() < 4 {
                return Err("truncated R length".into());
            }
            let len = u32::from_le_bytes(slice[..4].try_into().unwrap()) as usize;
            *slice = &slice[4..];
            if len == 0 || len > 8192 || slice.len() < len {
                return Err(format!("invalid R bigint length {}", len));
            }
            let z = Z::from_signed_bytes_le(&slice[..len]);
            *slice = &slice[len..];
            arr.push(z);
        }
        Ok(Self([
            arr[0].clone(),
            arr[1].clone(),
            arr[2].clone(),
            arr[3].clone(),
        ]))
    }
}

/// Factored unimodular element: mantissa * (R_core ^ exp_core).
/// Prevents bit-width blowup across long chains of pure cortex hops (Q41 / A02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredR {
    pub mantissa: R,
    pub exp_core: i32,
}

impl FactoredR {
    pub fn new(mantissa: R, exp_core: i32) -> Self {
        Self { mantissa, exp_core }
    }

    pub fn mul_core_pow(&self, delta_exp: i32) -> Self {
        Self {
            mantissa: self.mantissa.clone(),
            exp_core: self.exp_core + delta_exp,
        }
    }

    pub fn materialize(&self) -> R {
        let mut acc = self.mantissa.clone();
        let step = if self.exp_core >= 0 { R::core() } else { R::core_inv() };
        for _ in 0..self.exp_core.unsigned_abs() {
            acc = acc.mul(&step);
        }
        acc
    }
}

/// A02: Reproduces ring_probe.rs exponent-6 i64 overflow and proves exact BigInt + FactoredR recovery.
pub fn verify_a02_exp6_overflow_recovery() -> (usize, R) {
    // Compute R_core^k in checked i64 arithmetic until overflow
    let (mut a, mut b): (i64, i64) = (1, 0);
    let mut overflow_exp = 0usize;
    for k in 1..=20 {
        let na = a.checked_mul(13).and_then(|x| b.checked_mul(21).and_then(|y| x.checked_add(y)));
        let nb = a.checked_mul(21)
            .and_then(|x| b.checked_mul(13).and_then(|y| x.checked_add(y)))
            .and_then(|z| b.checked_mul(21).and_then(|w| z.checked_add(w)));
        match (na, nb) {
            (Some(va), Some(vb)) => {
                // Also test norm a^2 + ab - b^2 in i64 (where exp 6 overflows!)
                let norm_ok = va.checked_mul(va)
                    .and_then(|t1| va.checked_mul(vb).and_then(|t2| t1.checked_add(t2)))
                    .and_then(|t12| vb.checked_mul(vb).and_then(|t3| t12.checked_sub(t3)));
                if norm_ok.is_none() {
                    overflow_exp = k;
                    break;
                }
                a = va;
                b = vb;
            }
            _ => {
                overflow_exp = k;
                break;
            }
        }
    }
    // Exact recovery in BigInt & FactoredR at exp = 6 and exp = 12
    let f6 = FactoredR::new(R::one(), 6);
    let exact6 = f6.materialize();
    assert_eq!(exact6.norm_q(), Z::from(1));
    assert_eq!(exact6.mul(&FactoredR::new(R::one(), -6).materialize()), R::one());
    (overflow_exp, exact6)
}

pub type Fiber = [R; 4];

pub fn fiber_zero() -> Fiber {
    from_fn(|_| R::zero())
}

pub fn fiber_basis(idx: usize) -> Fiber {
    from_fn(|i| if i == idx { R::one() } else { R::zero() })
}

pub fn fiber_add(x: &Fiber, y: &Fiber) -> Fiber {
    from_fn(|i| x[i].add(&y[i]))
}

pub fn fiber_sub(x: &Fiber, y: &Fiber) -> Fiber {
    from_fn(|i| x[i].sub(&y[i]))
}

pub fn fiber_sigma(x: &Fiber) -> Fiber {
    from_fn(|i| x[i].sigma())
}

pub fn fiber_energy_q(x: &Fiber) -> Z {
    x.iter().fold(Z::from(0), |acc, r| acc + r.trace_form_q())
}

pub fn fiber_write_bytes(x: &Fiber, out: &mut Vec<u8>) {
    for r in x {
        r.write_bytes(out);
    }
}

pub fn fiber_read_bytes(slice: &mut &[u8]) -> Result<Fiber, String> {
    let r0 = R::read_bytes(slice)?;
    let r1 = R::read_bytes(slice)?;
    let r2 = R::read_bytes(slice)?;
    let r3 = R::read_bytes(slice)?;
    Ok([r0, r1, r2, r3])
}

/// Deterministic 256-bit zero-dependency SHA-256 (exact FIPS 180-4) for checkpoints,
/// graph digests, and causal route signatures.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

pub fn hex32(h: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in h {
        use std::fmt::Write;
        let _ = write!(&mut s, "{:02x}", b);
    }
    s
}
