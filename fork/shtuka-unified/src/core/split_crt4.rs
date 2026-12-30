#![forbid(unsafe_code)]
//! G35: Totally-Split Prime CRT 4-Lane Exact 4x4 Matrix Engine over R = Z[phi, sqrt(2)]
//!
//! For every totally split prime p == +/-1, +/-9 (mod 40), BOTH sqrt(5) and sqrt(2) exist in F_p,
//! so R / pR ~= F_p x F_p x F_p x F_p shatters into FOUR completely independent scalar lanes!
//! Each Z[phi, sqrt(2)] ring multiply collapses to 4 scalar integer multiplies mod p (zero cross-lane
//! carries, zero bit-width growth inside each lane), and exact BigInt CRT recovers the exact signed
//! Z[phi, sqrt(2)] result whenever prod(p_i) > 2 * max_abs_coeff!
//!
//! Zero floats, zero unsafe, verified under -C overflow-checks=yes.

use crate::graph::GraphG3;
use crate::phason_g30::{compute_holonomy, enumerate_triangles};
use crate::ring::{fiber_basis, Fiber, R};
use num_bigint::BigInt;
use num_bigint::BigInt as Z;

/// Six verified 30-bit totally-split primes p == +/-1, +/-9 (mod 40) with exact (p, sqrt(5), sqrt(2)) mod p.
/// Combined modulus M = prod p_i > 10^54 (~180 bits) — handles exact signed coefficients up to +/- 5*10^53!
pub const SPLIT_PRIMES: [(u64, u64, u64); 6] = [
    (1_000_000_009, 616_991_993, 708_912_313), // mod 40 = 9
    (1_000_000_241, 179_466_219, 858_059_835), // mod 40 = 1
    (1_000_000_271, 838_613_109, 677_183_386), // mod 40 = 31 (-9)
    (1_000_000_289, 193_303_613, 492_518_683), // mod 40 = 9
    (1_000_000_321, 387_152_957, 893_887_350), // mod 40 = 1
    (1_000_000_409, 569_468_609, 914_587_149), // mod 40 = 9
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
    pub phi_p: u64,   // (1 + r5) / 2 mod p
    pub phi_m: u64,   // (1 - r5) / 2 mod p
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
    fn add(&self, x: u64, y: u64) -> u64 {
        let s = x + y;
        if s >= self.p { s - self.p } else { s }
    }

    #[inline]
    fn sub(&self, x: u64, y: u64) -> u64 {
        if x >= y { x - y } else { x + self.p - y }
    }

    #[inline]
    fn mul(&self, x: u64, y: u64) -> u64 {
        (((x as u128) * (y as u128)) % (self.p as u128)) as u64
    }

    /// Ring isomorphism R / pR -> F_p^4:
    ///   lane 0: (+r5, +r2), lane 1: (+r5, -r2), lane 2: (-r5, +r2), lane 3: (-r5, -r2)
    pub fn to_lanes(&self, x: &R) -> [u64; 4] {
        let a = z_mod_u64(&x.0[0], self.p);
        let b = z_mod_u64(&x.0[1], self.p);
        let c = z_mod_u64(&x.0[2], self.p);
        let d = z_mod_u64(&x.0[3], self.p);
        let u_p = self.add(a, self.mul(b, self.phi_p));
        let u_m = self.add(a, self.mul(b, self.phi_m));
        let v_p = self.add(c, self.mul(d, self.phi_p));
        let v_m = self.add(c, self.mul(d, self.phi_m));
        let vr_p = self.mul(v_p, self.r2);
        let vr_m = self.mul(v_m, self.r2);
        [
            self.add(u_p, vr_p),
            self.sub(u_p, vr_p),
            self.add(u_m, vr_m),
            self.sub(u_m, vr_m),
        ]
    }

    /// Exact inverse isomorphism F_p^4 -> R / pR (returns [a, b, c, d] mod p).
    pub fn from_lanes(&self, l: [u64; 4]) -> [u64; 4] {
        // u_p = (l0 + l1)/2,  v_p = (l0 - l1)/(2*r2)
        // u_m = (l2 + l3)/2,  v_m = (l2 - l3)/(2*r2)
        let u_p = self.mul(self.add(l[0], l[1]), self.inv2);
        let u_m = self.mul(self.add(l[2], l[3]), self.inv2);
        let inv2r2 = self.mul(self.inv2, self.inv_r2);
        let v_p = self.mul(self.sub(l[0], l[1]), inv2r2);
        let v_m = self.mul(self.sub(l[2], l[3]), inv2r2);
        // u_p - u_m = b * (phi_p - phi_m) = b * r5  =>  b = (u_p - u_m) * inv_r5
        // a = u_p - b * phi_p
        let b = self.mul(self.sub(u_p, u_m), self.inv_r5);
        let a = self.sub(u_p, self.mul(b, self.phi_p));
        let d = self.mul(self.sub(v_p, v_m), self.inv_r5);
        let c = self.sub(v_p, self.mul(d, self.phi_p));
        [a, b, c, d]
    }

    /// Multiply two 4x4 matrices over R/pR using FOUR independent scalar 4x4 multiplies!
    /// Columns convention matches phason_g30 (`a[col][row]`).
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

/// Exact BigInt signed CRT reconstruction from residues `(r_i mod p_i)` over pairwise-coprime primes.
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

/// Multiply two 4x4 matrices over exact R = Z[phi, sqrt(2)] via 6 totally-split prime CRT 4-lane channels.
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

/// Raise a 4x4 matrix over R to power `exp` strictly inside the 4-lane CRT prime channels (ZERO BigInt growth during squaring!)
/// and reconstruct exact signed R via CRT ONLY once at the end!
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

fn mat4_mul_schoolbook(a: &[Fiber; 4], b: &[Fiber; 4]) -> [Fiber; 4] {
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

pub fn run_gate_g35(g: &GraphG3) {
    let tris = enumerate_triangles(g);
    let m0 = compute_holonomy(g, &tris[0]).hol;
    let m1 = compute_holonomy(g, &tris[10]).hol;

    // 1. Direct 4x4 product: CRT 4-lane vs exact schoolbook over R
    let prod_crt = mat4_mul_split_crt(&m0, &m1);
    let prod_ref = mat4_mul_schoolbook(&m0, &m1);
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(prod_crt[c][r], prod_ref[c][r], "G35 CRT 4-lane product mismatch at ({},{})", c, r);
        }
    }

    // 2. Multi-step exact power M^8 strictly inside fixed-width 64-bit CRT lanes vs repeated schoolbook
    let pow_crt = mat4_pow_split_crt(&m0, 8);
    let mut pow_ref = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for _ in 0..8 {
        pow_ref = mat4_mul_schoolbook(&pow_ref, &m0);
    }
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(pow_crt[c][r], pow_ref[c][r], "G35 CRT M^8 mismatch at ({},{})", c, r);
        }
    }
    println!(
        "[PASS] G35 (Totally-Split Prime CRT 4-Lane Exact 4x4): 6 primes p==+-1,+-9 mod 40 (~180b modulus) | 4 scalar muls/elem | holonomy A*B & M^8 matched exact R schoolbook 32/32 entries (0 residual!)"
    );
}
