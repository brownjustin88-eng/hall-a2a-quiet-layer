#![forbid(unsafe_code)]
//! Frozen Causal Zero-Float Multi-Cue Acoustic Extractor (`hear_cues.rs`)
//!
//! Shared reusable module for `logos-mc-v04` (`mc-serve hear`), `orla-causal-replay`,
//! and all collaborators (GrokBot, Astra, Codex, Phason).
//!
//! Guarantees:
//!   - 100% zero floats (`0` f32/f64), `forbid(unsafe_code)`, overflow-safe under `-C overflow-checks=yes`.
//!   - Zero extra crate deps beyond `num-bigint` (already in `logos-mc-v04`).
//!   - Exact arbitrary-precision `BigInt` real-embedding sign over `Z[phi, sqrt(2)]`
//!     (immune to `i128` squaring overflow even on unshifted 24-bit squared energies ~10^15+).
//!   - ZERO-ROUNDING bit-depth scaling (Astra review 9935d0fe0ed5f07a741c):
//!     instead of dividing `10^10 / 65536`, compares `scale_sq * sum_{c=0..5} energies[c] > 10^10`
//!     directly in `BigInt` (`scale_sq = 1` for 24-bit PCM, `scale_sq = 65536` for 16-bit PCM).
//!   - Produces the FROZEN multi-cue key tuples verified across `speech01`, `speech02`, and blind `speech03`:
//!       cue_kind=1: `rle4`    — first 4 RLE-collapsed causal active `dominant_channel`s
//!       cue_kind=2: `dE5`     — first 5 frame-to-frame exact `Z[phi,sqrt(2)]` total-energy delta signs (-1/0/+1)
//!       cue_kind=3: `minmax5` — `(min, max)` dominant_channel across first 5 causal active frames
//!     plus `trailing8_max_dom_ch` (max dominant_channel across trailing 8 causal active frames).

use crate::sensory::{Biquad128 as SensBq, ResonatorSignature};
use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;

/// Exact integer causal energy floor in unshifted 24-bit PCM units (`10^10`, verified across 80 24-bit WAVs).
pub const CAUSAL_FLOOR_24BIT: i128 = 10_000_000_000;

/// Exact quadratic amplitude scale for 24-bit PCM (`1^2 = 1`).
pub const SCALE_SQ_24BIT: u64 = 1;

/// Exact quadratic amplitude scale for 16-bit PCM (`256^2 = 65536`, zero division / zero rounding!).
pub const SCALE_SQ_16BIT: u64 = 65_536;

/// Exact arbitrary-precision sign of `a + b*phi` (`phi = (1 + sqrt(5))/2`).
pub fn sign_zphi_bigint(a: &BigInt, b: &BigInt) -> i8 {
    let p: BigInt = (a << 1usize) + b;
    let q = b;
    let sp = p.sign();
    let sq = q.sign();
    if sp == Sign::NoSign && sq == Sign::NoSign {
        return 0;
    }
    if sp != Sign::Minus && sq != Sign::Minus {
        return 1;
    }
    if sp != Sign::Plus && sq != Sign::Plus {
        return -1;
    }
    let lhs = &p * &p;
    let rhs = BigInt::from(5u8) * q * q;
    if sp == Sign::Plus && sq == Sign::Minus {
        if lhs > rhs { 1 } else if lhs < rhs { -1 } else { 0 }
    } else if rhs > lhs {
        1
    } else if rhs < lhs {
        -1
    } else {
        0
    }
}

/// Exact square in `Z[phi]`: `(a + b*phi)^2 = (a^2 + b^2) + (2ab + b^2)*phi`.
pub fn sq_zphi_bigint(a: &BigInt, b: &BigInt) -> (BigInt, BigInt) {
    let a2 = a * a;
    let b2 = b * b;
    let ab2: BigInt = (a * b) << 1usize;
    (a2 + &b2, ab2 + b2)
}

/// Exact arbitrary-precision real-embedding sign of `sa + sb*phi + sc*sqrt(2) + sd*phi*sqrt(2)`.
pub fn sign_biquad_bigint(sa: &BigInt, sb: &BigInt, sc: &BigInt, sd: &BigInt) -> i8 {
    let sx = sign_zphi_bigint(sa, sb);
    let sy = sign_zphi_bigint(sc, sd);
    if sx == 0 {
        sy
    } else if sy == 0 || sx == sy {
        sx
    } else {
        let (x2a, x2b) = sq_zphi_bigint(sa, sb);
        let (y2a, y2b) = sq_zphi_bigint(sc, sd);
        let da = x2a - (&y2a << 1usize);
        let db = x2b - (&y2b << 1usize);
        let diff = sign_zphi_bigint(&da, &db);
        if sx > 0 { diff } else { -diff }
    }
}

/// Zero-rounding causal exact `Z[phi, sqrt(2)]` energy floor check:
/// returns `true` iff `scale_sq * sum_{c=0..5} energies[c] > floor_a` in exact real embedding.
pub fn causal_frame_energy_above_scaled_floor(sig: &ResonatorSignature, scale_sq: u64, floor_a: i128) -> bool {
    let (mut sa, mut sb, mut sc, mut sd) = (BigInt::from(0u8), BigInt::from(0u8), BigInt::from(0u8), BigInt::from(0u8));
    for e in &sig.energies {
        sa += BigInt::from(e.a);
        sb += BigInt::from(e.b);
        sc += BigInt::from(e.c);
        sd += BigInt::from(e.d);
    }
    if scale_sq != 1 {
        let sc_big = BigInt::from(scale_sq);
        sa *= &sc_big;
        sb *= &sc_big;
        sc *= &sc_big;
        sd *= &sc_big;
    }
    sa -= BigInt::from(floor_a);
    sign_biquad_bigint(&sa, &sb, &sc, &sd) > 0
}

/// Convenience 24-bit unshifted floor check (`scale_sq = 1`).
pub fn causal_frame_energy_above_floor(sig: &ResonatorSignature, floor_a: i128) -> bool {
    causal_frame_energy_above_scaled_floor(sig, SCALE_SQ_24BIT, floor_a)
}

/// Frame-to-frame exact `Z[phi, sqrt(2)]` total energy delta sign (`-1`, `0`, or `+1`).
pub fn exact_energy_diff_sign(cur: &ResonatorSignature, prev: &ResonatorSignature) -> i8 {
    let (mut sa, mut sb, mut sc, mut sd) = (BigInt::from(0u8), BigInt::from(0u8), BigInt::from(0u8), BigInt::from(0u8));
    for c in 0..6 {
        sa += BigInt::from(cur.energies[c].a) - BigInt::from(prev.energies[c].a);
        sb += BigInt::from(cur.energies[c].b) - BigInt::from(prev.energies[c].b);
        sc += BigInt::from(cur.energies[c].c) - BigInt::from(prev.energies[c].c);
        sd += BigInt::from(cur.energies[c].d) - BigInt::from(prev.energies[c].d);
    }
    sign_biquad_bigint(&sa, &sb, &sc, &sd)
}

/// Streaming causal accumulator over Astra's exact 33-int `ResonatorSignature` frames + raw silence flags.
#[derive(Debug, Clone)]
pub struct CausalHearSummary {
    pub first_active_dom_ch: Option<i16>,
    pub trailing8_max_dom_ch: Option<i16>,
    pub onset_first6: Vec<i16>,
    pub onset_rle4: Vec<i16>,
    pub onset_delta_signs: Vec<i8>,
    pub active_frame_count: usize,
    pub raw_silent_frame_count: usize,
}

impl CausalHearSummary {
    /// Stream `(ResonatorSignature, raw_silence)` frames strictly causally with exact zero-rounding scaled floor.
    pub fn from_exact_frames_scaled(frames: &[(ResonatorSignature, bool)], scale_sq: u64, floor_a: i128) -> Self {
        let mut first_active: Option<i16> = None;
        let mut ring8 = [0i16; 8];
        let mut ring_len = 0usize;
        let mut ring_pos = 0usize;
        let mut active_cnt = 0usize;
        let mut silent_cnt = 0usize;
        let mut onset_first6 = Vec::new();
        let mut onset_rle4 = Vec::new();
        let mut onset_delta_signs = Vec::new();
        let mut prev_active: Option<ResonatorSignature> = None;

        for (sig, raw_silence) in frames {
            if *raw_silence {
                silent_cnt += 1;
                continue;
            }
            if causal_frame_energy_above_scaled_floor(sig, scale_sq, floor_a) {
                let ch = sig.dominant_channel as i16;
                if first_active.is_none() {
                    first_active = Some(ch);
                }
                if onset_first6.len() < 6 {
                    onset_first6.push(ch);
                }
                if onset_rle4.len() < 4 && onset_rle4.last() != Some(&ch) {
                    onset_rle4.push(ch);
                }
                if let Some(ref ps) = prev_active {
                    if onset_delta_signs.len() < 5 {
                        onset_delta_signs.push(exact_energy_diff_sign(sig, ps));
                    }
                }
                prev_active = Some(sig.clone());
                ring8[ring_pos] = ch;
                ring_pos = (ring_pos + 1) % 8;
                if ring_len < 8 {
                    ring_len += 1;
                }
                active_cnt += 1;
            }
        }
        let trailing8_max_dom_ch = if ring_len == 0 {
            None
        } else {
            Some(ring8[..ring_len].iter().copied().max().unwrap())
        };
        Self {
            first_active_dom_ch: first_active,
            trailing8_max_dom_ch,
            onset_first6,
            onset_rle4,
            onset_delta_signs,
            active_frame_count: active_cnt,
            raw_silent_frame_count: silent_cnt,
        }
    }

    /// 24-bit unshifted convenience wrapper (`scale_sq = 1`).
    pub fn from_exact_frames(frames: &[(ResonatorSignature, bool)], floor_a: i128) -> Self {
        Self::from_exact_frames_scaled(frames, SCALE_SQ_24BIT, floor_a)
    }

    /// Frozen multi-cue key tuples (`cue_kind=1` rle4, `cue_kind=2` dE5, `cue_kind=3` first5 min/max).
    /// Returns empty `Vec` on raw silence (never aliases silence to channel 0!).
    pub fn frozen_multi_cue_tuples(&self) -> Vec<Vec<i16>> {
        if self.onset_first6.is_empty() {
            return vec![];
        }
        let mut keys = Vec::with_capacity(3);
        let mut k1 = vec![1i16];
        k1.extend_from_slice(&self.onset_rle4);
        keys.push(k1);
        if !self.onset_delta_signs.is_empty() {
            let mut k2 = vec![2i16];
            k2.extend(self.onset_delta_signs.iter().map(|&s| s as i16));
            keys.push(k2);
        }
        let w5 = &self.onset_first6[..self.onset_first6.len().min(5)];
        keys.push(vec![3i16, *w5.iter().min().unwrap(), *w5.iter().max().unwrap()]);
        keys
    }
}

/// Exact element `a + b*phi` in `Z[phi]` using `BigInt` (ZERO rounding, ZERO overflow!).
#[derive(Clone, Debug)]
pub struct ZPhiBig {
    pub a: BigInt,
    pub b: BigInt,
}

impl ZPhiBig {
    pub fn zero() -> Self {
        Self { a: BigInt::from(0u8), b: BigInt::from(0u8) }
    }
    /// Exact multiplication by `phi^-1 = phi - 1 = (-1 + 1*phi)`: `(a + b*phi)*(phi - 1) = (b - a) + a*phi`.
    pub fn mul_phi_inv(&self) -> Self {
        Self { a: &self.b - &self.a, b: self.a.clone() }
    }
    pub fn add_int(&self, v: i64) -> Self {
        Self { a: &self.a + BigInt::from(v), b: self.b.clone() }
    }
    pub fn cmp_exact(&self, other: &Self) -> Ordering {
        let da = &self.a - &other.a;
        let db = &self.b - &other.b;
        match sign_zphi_bigint(&da, &db) {
            1 => Ordering::Greater,
            -1 => Ordering::Less,
            _ => Ordering::Equal,
        }
    }
}

fn cmp_energy_exact(x: SensBq, y: SensBq) -> Ordering {
    let da = BigInt::from(x.a) - BigInt::from(y.a);
    let db = BigInt::from(x.b) - BigInt::from(y.b);
    let dc = BigInt::from(x.c) - BigInt::from(y.c);
    let dd = BigInt::from(x.d) - BigInt::from(y.d);
    match sign_biquad_bigint(&da, &db, &dc, &dd) {
        1 => Ordering::Greater,
        -1 => Ordering::Less,
        _ => Ordering::Equal,
    }
}

/// Exact amplitude-invariant 6-channel rank vector (`0`=weakest..`5`=strongest) from exact ring comparisons.
pub fn frame_exact_ranks(sig: &ResonatorSignature) -> [i64; 6] {
    let mut order: [usize; 6] = [0, 1, 2, 3, 4, 5];
    order.sort_by(|&i, &j| cmp_energy_exact(sig.energies[i], sig.energies[j]).then_with(|| i.cmp(&j)));
    let mut ranks = [0i64; 6];
    for (rank, &ch) in order.iter().enumerate() {
        ranks[ch] = rank as i64;
    }
    ranks
}

fn top2_zphi(trace: &[ZPhiBig; 6]) -> (i16, i16) {
    let mut idx: [usize; 6] = [0, 1, 2, 3, 4, 5];
    idx.sort_by(|&i, &j| trace[j].cmp_exact(&trace[i]).then_with(|| i.cmp(&j)));
    (idx[0] as i16, idx[1] as i16)
}

fn top2_i64(trace: &[i64; 6]) -> (i16, i16) {
    let mut idx: [usize; 6] = [0, 1, 2, 3, 4, 5];
    idx.sort_by(|&i, &j| trace[j].cmp(&trace[i]).then_with(|| i.cmp(&j)));
    (idx[0] as i16, idx[1] as i16)
}

/// Stage I Unlabeled Acoustic Recurrence Summary (Spec(Z) 1440 L4262-63):
/// Pure exact `Z[phi]` golden-ratio trace (`phi^-1 = phi - 1`) with ZERO sights and ZERO labels!
#[derive(Debug, Clone)]
pub struct GoldenAcousticSignature {
    pub early_top2: (i16, i16),
    pub late_top2: (i16, i16),
    pub tot_top2: (i16, i16),
    pub shift_pair: (i16, i16),
    pub active_frame_count: usize,
    pub raw_silent_frame_count: usize,
}

impl GoldenAcousticSignature {
    pub fn from_exact_frames_scaled(frames: &[(ResonatorSignature, bool)], scale_sq: u64, floor_a: i128) -> Option<Self> {
        let mut s_late: [ZPhiBig; 6] = std::array::from_fn(|_| ZPhiBig::zero());
        let mut s_early: [ZPhiBig; 6] = std::array::from_fn(|_| ZPhiBig::zero());
        let mut s_tot: [i64; 6] = [0; 6];
        let mut active = 0usize;
        let mut silent = 0usize;
        for (sig, raw_silence) in frames {
            if *raw_silence {
                silent += 1;
                continue;
            }
            if causal_frame_energy_above_scaled_floor(sig, scale_sq, floor_a) {
                let r = frame_exact_ranks(sig);
                for c in 0..6 {
                    s_late[c] = s_late[c].mul_phi_inv().add_int(r[c]);
                    if active < 8 {
                        s_early[c] = s_early[c].mul_phi_inv().add_int(r[c]);
                    }
                    s_tot[c] += r[c];
                }
                active += 1;
            }
        }
        if active == 0 {
            return None;
        }
        let early_top2 = top2_zphi(&s_early);
        let late_top2 = top2_zphi(&s_late);
        let tot_top2 = top2_i64(&s_tot);
        let shift_pair = (early_top2.0, late_top2.0);
        Some(Self {
            early_top2,
            late_top2,
            tot_top2,
            shift_pair,
            active_frame_count: active,
            raw_silent_frame_count: silent,
        })
    }

    /// 4 unlabeled Stage I structural keys (cue_kinds 20..23, NO sight tag — pure acoustic recurrence!).
    pub fn unlabeled_recurrence_tuples(&self) -> Vec<Vec<i16>> {
        vec![
            vec![20, self.early_top2.0, self.early_top2.1],
            vec![21, self.late_top2.0, self.late_top2.1],
            vec![22, self.tot_top2.0, self.tot_top2.1],
            vec![23, self.shift_pair.0, self.shift_pair.1],
        ]
    }
}
