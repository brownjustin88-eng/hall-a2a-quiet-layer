//! Gemini Part 5B / Part 6A Stage 5 Holographic Primitives wired verbatim into logos_mc_core.
//! Source: wordless_sensory_bridge.rs (lines 10-173, 284-332), zero floats, zero unsafe.

use std::cmp::Ordering;

/// Exact 128×128 -> 256-bit unsigned product (hi, lo).
const fn u128_mul_wide(a: u128, b: u128) -> (u128, u128) {
    let mask: u128 = (1u128 << 64) - 1;
    let a_lo = a & mask;
    let a_hi = a >> 64;
    let b_lo = b & mask;
    let b_hi = b >> 64;

    let ll = a_lo * b_lo;
    let lh = a_lo * b_hi;
    let hl = a_hi * b_lo;
    let hh = a_hi * b_hi;

    let mid = (ll >> 64) + (lh & mask) + (hl & mask);
    let lo = (ll & mask) | (mid << 64);
    let hi = hh + (lh >> 64) + (hl >> 64) + (mid >> 64);
    (hi, lo)
}

/// Exact 256×128 -> 384-bit unsigned product (w2, w1, w0).
const fn u256_mul_u128(x: (u128, u128), k: u128) -> (u128, u128, u128) {
    let (p0_hi, p0_lo) = u128_mul_wide(x.1, k);
    let (p1_hi, p1_lo) = u128_mul_wide(x.0, k);
    let (w1, carry) = p1_lo.overflowing_add(p0_hi);
    (p1_hi + (carry as u128), w1, p0_lo)
}

const fn cmp_u384(a: (u128, u128, u128), b: (u128, u128, u128)) -> Ordering {
    if a.0 != b.0 { return if a.0 > b.0 { Ordering::Greater } else { Ordering::Less }; }
    if a.1 != b.1 { return if a.1 > b.1 { Ordering::Greater } else { Ordering::Less }; }
    if a.2 != b.2 { return if a.2 > b.2 { Ordering::Greater } else { Ordering::Less }; }
    Ordering::Equal
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Biquad128 {
    pub a: i128, // 1
    pub b: i128, // φ
    pub c: i128, // √2
    pub d: i128, // φ√2
}

impl Biquad128 {
    pub const ZERO: Self = Self { a: 0, b: 0, c: 0, d: 0 };
    pub const ONE: Self = Self { a: 1, b: 0, c: 0, d: 0 };
    pub const PHI: Self = Self { a: 0, b: 1, c: 0, d: 0 };
    pub const SQRT2: Self = Self { a: 0, b: 0, c: 1, d: 0 };
    pub const R_CORE: Self = Self { a: 13, b: 21, c: 0, d: 0 };

    pub const fn new(a: i128, b: i128, c: i128, d: i128) -> Self { Self { a, b, c, d } }
    pub const fn from_int(n: i128) -> Self { Self { a: n, b: 0, c: 0, d: 0 } }

    pub const fn add(self, o: Self) -> Self {
        Self { a: self.a + o.a, b: self.b + o.b, c: self.c + o.c, d: self.d + o.d }
    }

    pub const fn sub(self, o: Self) -> Self {
        Self { a: self.a - o.a, b: self.b - o.b, c: self.c - o.c, d: self.d - o.d }
    }

    pub const fn sigma_phi(self) -> Self {
        Self { a: self.a + self.b, b: -self.b, c: self.c + self.d, d: -self.d }
    }

    /// 9-multiply nested Karatsuba over Z[φ, √2].
    pub const fn mul(self, o: Self) -> Self {
        const fn zphi(u0: i128, u1: i128, v0: i128, v1: i128) -> (i128, i128) {
            let p0 = u0 * v0;
            let p1 = u1 * v1;
            let p2 = (u0 + u1) * (v0 + v1);
            (p0 + p1, p2 - p0)
        }
        let (m1_0, m1_1) = zphi(self.a, self.b, o.a, o.b);
        let (m2_0, m2_1) = zphi(self.c, self.d, o.c, o.d);
        let (m3_0, m3_1) = zphi(self.a + self.c, self.b + self.d, o.a + o.c, o.b + o.d);
        Self {
            a: m1_0 + (m2_0 << 1),
            b: m1_1 + (m2_1 << 1),
            c: m3_0 - m1_0 - m2_0,
            d: m3_1 - m1_1 - m2_1,
        }
    }

    /// Overflow-proof exact sign of (a + bφ) in canonical real embedding using 384-bit products.
    pub const fn zphi_sign_exact(a: i128, b: i128) -> i8 {
        let p = 2 * a + b;
        let q = b;
        let sp = p.signum() as i8;
        let sq = q.signum() as i8;
        if sp == 0 && sq == 0 { return 0; }
        if sp >= 0 && sq >= 0 { return 1; }
        if sp <= 0 && sq <= 0 { return -1; }
        let p2 = u128_mul_wide(p.unsigned_abs(), p.unsigned_abs());
        let q2 = u128_mul_wide(q.unsigned_abs(), q.unsigned_abs());
        let lhs = (0u128, p2.0, p2.1);
        let rhs = u256_mul_u128(q2, 5);
        let ord = cmp_u384(lhs, rhs);
        if sp > 0 {
            match ord { Ordering::Greater => 1, Ordering::Less => -1, Ordering::Equal => 0 }
        } else {
            match ord { Ordering::Greater => -1, Ordering::Less => 1, Ordering::Equal => 0 }
        }
    }

    /// Exact real-embedding sign of (a + bφ + c√2 + dφ√2) with zero floats.
    pub const fn sign_real_exact(self) -> i8 {
        let sa = Self::zphi_sign_exact(self.a, self.b);
        let sb = Self::zphi_sign_exact(self.c, self.d);
        if sa == 0 && sb == 0 { return 0; }
        if sa >= 0 && sb >= 0 { return 1; }
        if sa <= 0 && sb <= 0 { return -1; }
        let diff_0 = self.a * self.a + self.b * self.b - 2 * (self.c * self.c + self.d * self.d);
        let diff_1 = 2 * self.a * self.b + self.b * self.b - 2 * (2 * self.c * self.d + self.d * self.d);
        let cmp = Self::zphi_sign_exact(diff_0, diff_1);
        if sa > 0 { cmp } else { -cmp }
    }

    pub fn cmp_real_exact(self, o: Self) -> Ordering {
        match self.sub(o).sign_real_exact() {
            -1 => Ordering::Less,
            0 => Ordering::Equal,
            1 => Ordering::Greater,
            _ => unreachable!(),
        }
    }

    pub const fn pack_mod47(self) -> u32 {
        let a = self.a.rem_euclid(47) as u32;
        let b = self.b.rem_euclid(47) as u32;
        let c = self.c.rem_euclid(47) as u32;
        let d = self.d.rem_euclid(47) as u32;
        (((a * 47 + b) * 47 + c) * 47) + d
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vec2Bq {
    pub x: Biquad128,
    pub y: Biquad128,
}

impl Vec2Bq {
    pub const fn add(self, o: Self) -> Self { Self { x: self.x.add(o.x), y: self.y.add(o.y) } }
    pub const fn sub(self, o: Self) -> Self { Self { x: self.x.sub(o.x), y: self.y.sub(o.y) } }
}

/// Corrected inter-torus linking block Ω_AB (det = +φ⁻³, Tr(Ω_AB⁻¹) = 47·φ³).
const fn omega_ab_mul(v: Vec2Bq) -> Vec2Bq {
    let off = Biquad128::new(0, 0, -1, 1); // √2(φ - 1)
    let r_inv = Biquad128::R_CORE.sigma_phi(); // 34 - 21φ
    Vec2Bq {
        x: Biquad128::R_CORE.mul(v.x).add(off.mul(v.y)),
        y: off.mul(v.x).add(r_inv.mul(v.y)),
    }
}

/// Symplectic L_{A → B}: (ψ_A, ψ_B) ↦ (ψ_A + Ω_AB·ψ_B, ψ_B) and exact inverse L_{A → B}⁻¹.
pub const fn link_a_to_b(psi_a: Vec2Bq, psi_b: Vec2Bq) -> (Vec2Bq, Vec2Bq) {
    (psi_a.add(omega_ab_mul(psi_b)), psi_b)
}

pub const fn unlink_a_to_b(coupled_a: Vec2Bq, psi_b: Vec2Bq) -> Vec2Bq {
    coupled_a.sub(omega_ab_mul(psi_b))
}

/// Canonicalizes a Coxeter reflection word in ⟨S_0..S_7⟩ under involutions (S_i^2 = I)
/// and non-adjacent commutations (|i - j| >= 2 => S_j S_i -> S_i S_j for j > i).
pub fn shortlex_reduce(raw: &[u8]) -> Vec<u8> {
    let mut w: Vec<u8> = raw.iter().map(|&g| g % 8).collect();
    loop {
        let mut changed = false;
        let mut i = 0;
        while i + 1 < w.len() {
            if w[i] == w[i + 1] {
                w.drain(i..=i + 1);
                changed = true;
                i = i.saturating_sub(1);
            } else if w[i] > w[i + 1] && (w[i] - w[i + 1]) >= 2 {
                w.swap(i, i + 1);
                changed = true;
                i = i.saturating_sub(1);
            } else {
                i += 1;
            }
        }
        if !changed {
            break;
        }
    }
    w
}

/// Deterministic 64-bit Stage 5 key packing PSL(2,7) [8b] | PSL(2,13) [11b] |
/// R/47R [23b] | Z/42Z [6b] | ShortLex/Gen/Flags [16b].
pub fn pack_stage5_key(word: &[u8], linked_a: Vec2Bq, delta_theta_42: u8, e_shed_flag: u8) -> u64 {
    let mut psl7: u64 = 1;
    let mut psl13: u64 = 1;
    for &g in word {
        psl7 = (psl7 * 19 + (g as u64) + 3) % 168;
        psl13 = (psl13 * 47 + (g as u64) + 5) % 1092;
    }
    let reg47 = linked_a.x.add(linked_a.y).pack_mod47() as u64;
    let t42 = (delta_theta_42 % 42) as u64;
    let meta = ((3u64 & 0xF) << 12) | (((word.len() as u64) & 0xF) << 8) | ((e_shed_flag as u64) & 0xF);
    (psl7 << 56) | (psl13 << 45) | (reg47 << 22) | (t42 << 16) | meta
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundConcept {
    pub stage5_key: u64,
    pub shortlex_word: Vec<u8>,
    pub coupled_a: Vec2Bq,  // ψ_A + Ω_AB · ψ_B
    pub visual_b: Vec2Bq,   // ψ_B
}

// ============================================================================
// Binary serialization helpers for atomic EngineCheckpoint persistence
// ============================================================================

pub fn write_biquad128(v: Biquad128, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.a.to_le_bytes());
    out.extend_from_slice(&v.b.to_le_bytes());
    out.extend_from_slice(&v.c.to_le_bytes());
    out.extend_from_slice(&v.d.to_le_bytes());
}

pub fn read_biquad128(sl: &mut &[u8]) -> Result<Biquad128, String> {
    if sl.len() < 64 {
        return Err("eof Biquad128".into());
    }
    let a = i128::from_le_bytes(sl[0..16].try_into().unwrap());
    let b = i128::from_le_bytes(sl[16..32].try_into().unwrap());
    let c = i128::from_le_bytes(sl[32..48].try_into().unwrap());
    let d = i128::from_le_bytes(sl[48..64].try_into().unwrap());
    *sl = &sl[64..];
    Ok(Biquad128 { a, b, c, d })
}

pub fn write_vec2bq(v: Vec2Bq, out: &mut Vec<u8>) {
    write_biquad128(v.x, out);
    write_biquad128(v.y, out);
}

pub fn read_vec2bq(sl: &mut &[u8]) -> Result<Vec2Bq, String> {
    let x = read_biquad128(sl)?;
    let y = read_biquad128(sl)?;
    Ok(Vec2Bq { x, y })
}

impl BoundConcept {
    pub fn write_bytes(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.stage5_key.to_le_bytes());
        out.extend_from_slice(&(self.shortlex_word.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.shortlex_word);
        write_vec2bq(self.coupled_a, out);
        write_vec2bq(self.visual_b, out);
    }

    pub fn read_bytes(sl: &mut &[u8]) -> Result<Self, String> {
        if sl.len() < 12 {
            return Err("eof BoundConcept header".into());
        }
        let stage5_key = u64::from_le_bytes(sl[0..8].try_into().unwrap());
        let wlen = u32::from_le_bytes(sl[8..12].try_into().unwrap()) as usize;
        *sl = &sl[12..];
        if sl.len() < wlen {
            return Err("eof BoundConcept word".into());
        }
        let shortlex_word = sl[..wlen].to_vec();
        *sl = &sl[wlen..];
        let coupled_a = read_vec2bq(sl)?;
        let visual_b = read_vec2bq(sl)?;
        Ok(Self {
            stage5_key,
            shortlex_word,
            coupled_a,
            visual_b,
        })
    }
}
