#![forbid(unsafe_code)]
//! G35: Totally-Split Prime CRT 4-Lane Exact 4x4 Matrix Engine over R = Z[phi, sqrt(2)]
//!
//! Standalone adaptation from Meridian's sovereign-shtuka. For every totally split prime
//! p == +/-1, +/-9 (mod 40), R / pR ~= F_p x F_p x F_p x F_p shatters into FOUR
//! completely independent scalar lanes. Zero floats, zero unsafe.

use crate::ring::{fiber_basis, Fiber, R};
use num_bigint::BigInt;
use num_bigint::BigInt as Z;

/// Six verified 30-bit totally-split primes with exact (p, sqrt(5), sqrt(2)) mod p.
/// Combined modulus M = prod p_i > 10^54 (~180 bits).
pub const SPLIT_PRIMES: [(u64, u64, u64); 6] = [
    (1_000_000_009, 616_991_993, 708_912_313),
    (1_000_000_241, 179_466_219, 858_059_835),
    (1_000_000_271, 838_613_109, 677_183_386),
    (1_000_000_289, 193_303_613, 492_518_683),
    (1_000_000_321, 387_152_957, 893_887_350),
    (1_000_000_409, 569_468_609, 914_587_149),
];

fn mod_pow(mut base: u128, mut exp: u64, m: u128) -> u64 {
    let mut acc: u128 = 1;
    base %= m;
    while exp > 0 {
        if (exp & 1) == 1 {
            acc = (acc * base) % m;
        }
        base = (base * base) % m;
        exp >>= 1;
    }
    acc as u64
}

fn mod_inv(a: u64, p: u64) -> u64 {
    mod_pow(a as u128, p - 2, p as u128)
}

fn z_mod_u64(x: &Z, p: u64) -> u64 {
    let pm = BigInt::from(p);
    let mut r = x % &pm;
    if r < BigInt::from(0u8) {
        r += &pm;
    }
    let (_, digits) = r.to_u64_digits();
    digits.first().copied().unwrap_or(0)
}

#[derive(Clone, Copy)]
pub struct SplitLane {
    pub p: u64,
    pub r5: u64,
    pub r2: u64,
    pub phi_p: u64,
    pub phi_m: u64,
    pub inv2: u64,
    pub inv_r5: u64,
    pub inv_r2: u64,
}

impl SplitLane {
    pub fn new(p: u64, r5: u64, r2: u64) -> Self {
        let pm = p as u128;
        let rem40 = p % 40;
        assert!(rem40 == 1 || rem40 == 9 || rem40 == 31 || rem40 == 39, "prime {} not totally split mod 40", p);
        assert_eq!(((r5 as u128) * (r5 as u128)) % pm, 5, "r5^2 != 5 mod {}", p);
        assert_eq!(((r2 as u128) * (r2 as u128)) % pm, 2, "r2^2 != 2 mod {}", p);
        let inv2 = (p + 1) / 2;
        let phi_p = (((1 + r5 as u128) % pm) * (inv2 as u128) % pm) as u64;
        let phi_m = (((1 + p as u128 - r5 as u128) % pm) * (inv2 as u128) % pm) as u64;
        let inv_r5 = mod_inv(r5, p);
        let inv_r2 = mod_inv(r2, p);
        Self { p, r5, r2, phi_p, phi_m, inv2, inv_r5, inv_r2 }
    }

    #[inline]
    pub fn add(&self, x: u64, y: u64) -> u64 {
        let s = x + y;
        if s >= self.p { s - self.p } else { s }
    }

    #[inline]
    pub fn sub(&self, x: u64, y: u64) -> u64 {
        if x >= y { x - y } else { x + self.p - y }
    }

    #[inline]
    pub fn mul_scalar(&self, x: u64, y: u64) -> u64 {
        (((x as u128) * (y as u128)) % (self.p as u128)) as u64
    }

    /// Ring isomorphism R / pR -> F_p^4
    pub fn to_lanes(&self, x: &R) -> [u64; 4] {
        let a = z_mod_u64(&x.0[0], self.p);
        let b = z_mod_u64(&x.0[1], self.p);
        let c = z_mod_u64(&x.0[2], self.p);
        let d = z_mod_u64(&x.0[3], self.p);
        let u_p = self.add(a, self.mul_scalar(b, self.phi_p));
        let u_m = self.add(a, self.mul_scalar(b, self.phi_m));
        let v_p = self.add(c, self.mul_scalar(d, self.phi_p));
        let v_m = self.add(c, self.mul_scalar(d, self.phi_m));
        let vr_p = self.mul_scalar(v_p, self.r2);
        let vr_m = self.mul_scalar(v_m, self.r2);
        [
            self.add(u_p, vr_p),
            self.sub(u_p, vr_p),
            self.add(u_m, vr_m),
            self.sub(u_m, vr_m),
        ]
    }

    /// Exact inverse isomorphism F_p^4 -> R / pR
    pub fn from_lanes(&self, l: [u64; 4]) -> [u64; 4] {
        let u_p = self.mul_scalar(self.add(l[0], l[1]), self.inv2);
        let u_m = self.mul_scalar(self.add(l[2], l[3]), self.inv2);
        let inv2r2 = self.mul_scalar(self.inv2, self.inv_r2);
        let v_p = self.mul_scalar(self.sub(l[0], l[1]), inv2r2);
        let v_m = self.mul_scalar(self.sub(l[2], l[3]), inv2r2);
        let b = self.mul_scalar(self.sub(u_p, u_m), self.inv_r5);
        let a = self.sub(u_p, self.mul_scalar(b, self.phi_p));
        let d = self.mul_scalar(self.sub(v_p, v_m), self.inv_r5);
        let c = self.sub(v_p, self.mul_scalar(d, self.phi_p));
        [a, b, c, d]
    }

    /// Multiply two 4x4 matrices over R/pR using FOUR independent scalar 4x4 multiplies
    pub fn mat4_mul_4lane(&self, a: &[[[u64; 4]; 4]; 4], b: &[[[u64; 4]; 4]; 4]) -> [[[u64; 4]; 4]; 4] {
        let mut out = [[[0u64; 4]; 4]; 4];
        for lane in 0..4 {
            for j in 0..4 {
                for i in 0..4 {
                    let mut acc: u128 = 0;
                    for k in 0..4 {
                        acc += (a[k][i][lane] as u128) * (b[j][k][lane] as u128);
                    }
                    out[j][i][lane] = (acc % (self.p as u128)) as u64;
                }
            }
        }
        out
    }
}

/// Exact BigInt signed CRT reconstruction
fn crt_reconstruct_signed(residues: &[(u64, u64)]) -> Z {
    let mut cur_val = BigInt::from(residues[0].0);
    let mut cur_mod = BigInt::from(residues[0].1);
    for &(r, p) in &residues[1..] {
        let p_big = BigInt::from(p);
        let cur_mod_p = z_mod_u64(&cur_mod, p);
        let inv = mod_inv(cur_mod_p, p);
        let cur_val_p = z_mod_u64(&cur_val, p);
        let diff = if r >= cur_val_p { r - cur_val_p } else { r + p - cur_val_p };
        let t = (((diff as u128) * (inv as u128)) % (p as u128)) as u64;
        cur_val += &cur_mod * BigInt::from(t);
        cur_mod *= p_big;
    }
    let half = &cur_mod >> 1usize;
    if cur_val > half {
        cur_val - cur_mod
    } else {
        cur_val
    }
}

/// Multiply two 4x4 matrices over exact R via 6 totally-split prime CRT 4-lane channels.
pub fn mat4_mul_split_crt(a: &[Fiber; 4], b: &[Fiber; 4]) -> [Fiber; 4] {
    let lanes: Vec<SplitLane> = SPLIT_PRIMES.iter().map(|&(p, r5, r2)| SplitLane::new(p, r5, r2)).collect();
    let mut per_prime_res: Vec<[[[u64; 4]; 4]; 4]> = Vec::with_capacity(lanes.len());
    for sl in &lanes {
        let mut al = [[[0u64; 4]; 4]; 4];
        let mut bl = [[[0u64; 4]; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                al[c][r] = sl.to_lanes(&a[c][r]);
                bl[c][r] = sl.to_lanes(&b[c][r]);
            }
        }
        let cl = sl.mat4_mul_4lane(&al, &bl);
        let mut coeffs = [[[0u64; 4]; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                coeffs[c][r] = sl.from_lanes(cl[c][r]);
            }
        }
        per_prime_res.push(coeffs);
    }
    let mut out = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for c in 0..4 {
        for r in 0..4 {
            let coords: [Z; 4] = std::array::from_fn(|k| {
                let pairs: Vec<(u64, u64)> = lanes
                    .iter()
                    .enumerate()
                    .map(|(pi, sl)| (per_prime_res[pi][c][r][k], sl.p))
                    .collect();
                crt_reconstruct_signed(&pairs)
            });
            out[c][r] = R(coords);
        }
    }
    out
}

/// Matrix power ENTIRELY in fixed-width 64-bit lanes, CRT only at end.
pub fn mat4_pow_split_crt(m: &[Fiber; 4], exp: u32) -> [Fiber; 4] {
    let lanes: Vec<SplitLane> = SPLIT_PRIMES.iter().map(|&(p, r5, r2)| SplitLane::new(p, r5, r2)).collect();
    let mut per_prime_res: Vec<[[[u64; 4]; 4]; 4]> = Vec::with_capacity(lanes.len());
    for sl in &lanes {
        let mut base = [[[0u64; 4]; 4]; 4];
        let mut acc = [[[0u64; 4]; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                base[c][r] = sl.to_lanes(&m[c][r]);
                if c == r {
                    acc[c][r] = [1, 1, 1, 1];
                }
            }
        }
        let mut e = exp;
        while e > 0 {
            if (e & 1) == 1 {
                acc = sl.mat4_mul_4lane(&acc, &base);
            }
            e >>= 1;
            if e > 0 {
                base = sl.mat4_mul_4lane(&base, &base);
            }
        }
        let mut coeffs = [[[0u64; 4]; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                coeffs[c][r] = sl.from_lanes(acc[c][r]);
            }
        }
        per_prime_res.push(coeffs);
    }
    let mut out = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for c in 0..4 {
        for r in 0..4 {
            let coords: [Z; 4] = std::array::from_fn(|k| {
                let pairs: Vec<(u64, u64)> = lanes
                    .iter()
                    .enumerate()
                    .map(|(pi, sl)| (per_prime_res[pi][c][r][k], sl.p))
                    .collect();
                crt_reconstruct_signed(&pairs)
            });
            out[c][r] = R(coords);
        }
    }
    out
}

/// Schoolbook 4x4 matrix multiply over R (reference for verification).
pub fn mat4_mul_schoolbook(a: &[Fiber; 4], b: &[Fiber; 4]) -> [Fiber; 4] {
    let mut out = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for j in 0..4 {
        for i in 0..4 {
            let mut s = R::zero();
            for k in 0..4 {
                s = s.add(&a[k][i].mul(&b[j][k]));
            }
            out[j][i] = s;
        }
    }
    out
}
