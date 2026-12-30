#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::BTreeMap;

// ============================================================================
// 1. Overflow-Proof 256/384-Bit Exact Sign Comparison & Biquad128 Core
// ============================================================================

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

// ============================================================================
// 2. Exact 6-Channel Z[φ, √2] Goertzel Resonator Bank (120-Sample Frame)
// ============================================================================

pub const FRAME_LEN: usize = 120; // lcm(3, 4, 5, 6, 8, 10) = 120 = |H_3|

pub const RESONATOR_COEFFS: [Biquad128; 6] = [
    Biquad128::PHI,                 // ch 0: period 10, c = φ
    Biquad128::SQRT2,               // ch 1: period 8,  c = √2
    Biquad128::ONE,                 // ch 2: period 6,  c = 1
    Biquad128::new(-1, 1, 0, 0),    // ch 3: period 5,  c = φ - 1
    Biquad128::ZERO,                // ch 4: period 4,  c = 0
    Biquad128::from_int(-1),        // ch 5: period 3,  c = -1
];

#[derive(Debug, Clone, Copy)]
pub struct ResonatorSignature {
    pub dominant_channel: usize,
    pub state_vec: Vec2Bq,          // (s[N-1], s[N-2]) on the dominant torus harmonic
    pub energies: [Biquad128; 6],   // exact Q_k = s1^2 + s2^2 - c_k s1 s2 in Z[φ, √2]
}

/// Runs all 6 exact Z[φ, √2] Goertzel resonators on a 120-sample integer stream.
pub fn analyze_integer_stream(samples: &[i32; FRAME_LEN]) -> ResonatorSignature {
    let mut energies = [Biquad128::ZERO; 6];
    let mut states = [Vec2Bq { x: Biquad128::ZERO, y: Biquad128::ZERO }; 6];

    for ch in 0..6 {
        let c = RESONATOR_COEFFS[ch];
        let mut s_prev2 = Biquad128::ZERO;
        let mut s_prev1 = Biquad128::ZERO;
        for &sample in samples.iter() {
            let s_cur = c.mul(s_prev1).sub(s_prev2).add(Biquad128::from_int(sample as i128));
            s_prev2 = s_prev1;
            s_prev1 = s_cur;
        }
        let q = s_prev1.mul(s_prev1)
            .add(s_prev2.mul(s_prev2))
            .sub(c.mul(s_prev1).mul(s_prev2));
        energies[ch] = q;
        states[ch] = Vec2Bq { x: s_prev1, y: s_prev2 };
    }

    let mut best_ch = 0usize;
    for ch in 1..6 {
        if energies[ch].cmp_real_exact(energies[best_ch]) == Ordering::Greater {
            best_ch = ch;
        }
    }
    ResonatorSignature { dominant_channel: best_ch, state_vec: states[best_ch], energies }
}

// ============================================================================
// 3. Neuromorphic Event + Goethe 4-Pigment Opponent-Contrast Visual Encoder (T_B)
// ============================================================================

#[derive(Debug, Clone, Copy)]
pub struct RetinalEvent {
    pub x: i16,
    pub y: i16,
    pub tick: usize,          // 0..FRAME_LEN
    pub polarity: i8,         // balanced ternary: -1, 0, +1
    pub pigment_rywk: [i16; 4], // Goethe 4-pigment integer intensities: [Red, Yellow, White, Black]
}

#[derive(Debug, Clone, Copy)]
pub struct VisualTorusState {
    pub cortex_node: usize,   // mapped into 0..378 active cortex mosaic
    pub signature: ResonatorSignature,
    pub pigment_state: Vec2Bq,// Goethe opponent-contrast (L + C1·φ, C2 + polarity·√2)
}

/// Projects asynchronous neuromorphic events onto the 378-node golden-spiral mosaic and
/// extracts both the temporal harmonic cadence and Goethe 4-pigment opponent state on T_B.
pub fn encode_retinal_events(events: &[RetinalEvent]) -> VisualTorusState {
    let mut polarity_timeline = [0i32; FRAME_LEN];
    let mut lum_sum: i128 = 0;      // White - Black
    let mut warm_dark_sum: i128 = 0;// (Red + Yellow) - (White + Black)
    let mut ry_diff_sum: i128 = 0;  // Red - Yellow
    let mut pol_sum: i128 = 0;
    let mut spatial_acc: i128 = 0;

    for ev in events {
        let p = ev.polarity.clamp(-1, 1) as i32;
        polarity_timeline[ev.tick % FRAME_LEN] += p * 16;

        let [r, y, w, k] = ev.pigment_rywk.map(|v| v as i128);
        lum_sum += w - k;
        warm_dark_sum += (r + y) - (w + k);
        ry_diff_sum += r - y;
        pol_sum += p as i128;

        // Exact golden-Fibonacci spiral hash (F_8 = 21, F_9 = 34) into 378 active cortex nodes
        spatial_acc += (ev.x as i128) * 21 + (ev.y as i128) * 34;
    }

    let sig = analyze_integer_stream(&polarity_timeline);
    let cortex_node = spatial_acc.rem_euclid(378) as usize;
    let pigment_state = Vec2Bq {
        x: Biquad128::new(lum_sum, warm_dark_sum, 0, 0),
        y: Biquad128::new(ry_diff_sum, 0, pol_sum, 0),
    };
    VisualTorusState { cortex_node, signature: sig, pigment_state }
}

// ============================================================================
// 4. ShortLex Coxeter Canonicalizer & Cross-Modal Stage 5 Memory (Zero Text)
// ============================================================================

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

#[derive(Debug, Clone)]
pub struct BoundConcept {
    pub stage5_key: u64,
    pub shortlex_word: Vec<u8>,
    pub coupled_a: Vec2Bq,  // ψ_A + Ω_AB · ψ_B
    pub visual_b: Vec2Bq,   // ψ_B
}

#[derive(Default)]
pub struct CrossModalEngine {
    pub memory: BTreeMap<Vec<u8>, BoundConcept>,
    pub e_shed_rejections: u64,
}

impl CrossModalEngine {
    /// Attempts to bind acoustic torus T_A and visual torus T_B via L_{A → B}.
    /// Coincident dominant harmonics (Δθ ≡ 0 mod 42) lock into ShortLex Stage 5 memory;
    /// mismatched harmonics trigger monopole quarantine (E_shed) without polluting memory.
    pub fn ingest_multimodal(
        &mut self,
        audio: &ResonatorSignature,
        vision: &VisualTorusState,
    ) -> Result<u64, u8> {
        // Phase clash Δθ ∈ Z/42Z derived directly from torus harmonic channel mismatch
        let delta_theta = ((audio.dominant_channel as i32 - vision.signature.dominant_channel as i32) * 7)
            .rem_euclid(42) as u8;

        if delta_theta != 0 {
            self.e_shed_rejections += 1;
            return Err(delta_theta);
        }

        // Build raw Coxeter word from shared channel + cortex orbit and reduce to ShortLex normal form
        let ch = audio.dominant_channel as u8;
        let orbit_gen = (vision.cortex_node % 8) as u8;
        let raw_word = [ch, orbit_gen, (ch + 3) % 8, (ch + 3) % 8, (ch + 2) % 8];
        let canonical = shortlex_reduce(&raw_word);

        let psi_a = audio.state_vec;
        let psi_b = vision.pigment_state;
        let (coupled_a, kept_b) = link_a_to_b(psi_a, psi_b);
        let key = pack_stage5_key(&canonical, coupled_a, 0, 0x0);

        self.memory.insert(
            canonical.clone(),
            BoundConcept {
                stage5_key: key,
                shortlex_word: canonical,
                coupled_a,
                visual_b: kept_b,
            },
        );
        Ok(key)
    }

    /// Exact bidirectional symplectic recall: given a ShortLex concept key, invert L_{A → B}
    /// to recover the exact original acoustic torus vector ψ_A bit-for-bit.
    pub fn recall_audio_from_concept(&self, shortlex_word: &[u8]) -> Option<(Vec2Bq, Vec2Bq)> {
        self.memory.get(shortlex_word).map(|c| {
            let recovered_a = unlink_a_to_b(c.coupled_a, c.visual_b);
            (recovered_a, c.visual_b)
        })
    }
}

pub(crate) fn make_period10_pcm() -> [i32; FRAME_LEN] {
    // Exact integer quantization of 64 * cos(2πn/10) — zero floats
    const PAT10: [i32; 10] = [64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
    let mut buf = [0i32; FRAME_LEN];
    for i in 0..FRAME_LEN { buf[i] = PAT10[i % 10]; }
    buf
}

pub(crate) fn make_period6_exact_pcm() -> [i32; FRAME_LEN] {
    // Exact algebraic integer period-6 cosine: s[n] = 1*s[n-1] - s[n-2]
    const PAT6: [i32; 6] = [60, 30, -30, -60, -30, 30];
    let mut buf = [0i32; FRAME_LEN];
    for i in 0..FRAME_LEN { buf[i] = PAT6[i % 6]; }
    buf
}

pub(crate) fn make_visual_events_for_period(period: usize) -> Vec<RetinalEvent> {
    let mut events = Vec::new();
    for tick in 0..FRAME_LEN {
        let phase = tick % period;
        let polarity = if phase < period / 3 {
            1
        } else if phase >= period / 2 && phase < (period / 2 + period / 3) {
            -1
        } else {
            0
        };
        if polarity != 0 {
            events.push(RetinalEvent {
                x: 13,
                y: 21,
                tick,
                polarity,
                pigment_rywk: [220, 180, 160, 40], // Warm Goethe Red-Yellow foreground
            });
        }
    }
    events
}

fn main() {
    println!("=== 1. Zero-Float Exact Orthogonality Test (Period-6 Integer PCM) ===");
    let pcm6 = make_period6_exact_pcm();
    let sig6 = analyze_integer_stream(&pcm6);
    assert_eq!(sig6.dominant_channel, 2); // ch 2: c = 1 (period 6)
    // Exact zero leakage on quadrature channel 4 (c = 0, period 4) and channel 5 (c = -1, period 3)
    assert_eq!(sig6.energies[4], Biquad128::ZERO);
    assert_eq!(sig6.energies[5], Biquad128::ZERO);
    println!("Period-6 PCM -> dominant ch={} | exact leakage on ch4={:?}, ch5={:?}",
             sig6.dominant_channel, sig6.energies[4], sig6.energies[5]);

    println!("\n=== 2. Wordless Cross-Modal Phase Locking (T_A Audio <-> T_B Vision) ===");
    let pcm10 = make_period10_pcm();
    let audio_sig = analyze_integer_stream(&pcm10);
    assert_eq!(audio_sig.dominant_channel, 0); // ch 0: c = φ (period 10)

    let vis_events_sync = make_visual_events_for_period(10);
    let vis_sync = encode_retinal_events(&vis_events_sync);
    assert_eq!(vis_sync.signature.dominant_channel, 0);

    let mut engine = CrossModalEngine::default();
    let bound_key = engine.ingest_multimodal(&audio_sig, &vis_sync)
        .expect("In-phase audio/visual pair must lock");
    let canonical_word = shortlex_reduce(&[0, (vis_sync.cortex_node % 8) as u8, 3, 3, 2]);
    println!("In-phase lock achieved -> ShortLex word = {:?} | Stage5Word = 0x{:016X}",
             canonical_word, bound_key);

    println!("\n=== 3. Bidirectional Symplectic Recall (L_AB⁻¹ Bit-Exact Recovery) ===");
    let (recalled_a, recalled_b) = engine.recall_audio_from_concept(&canonical_word)
        .expect("Concept must exist in ShortLex memory");
    assert_eq!(recalled_a, audio_sig.state_vec);
    assert_eq!(recalled_b, vis_sync.pigment_state);
    println!("L_AB⁻¹ exact recall verified: recovered T_A audio spinor matches original bit-for-bit.");

    println!("\n=== 4. Out-of-Phase Mismatch -> Monopole Quarantine (E_shed) ===");
    let vis_events_clash = make_visual_events_for_period(3); // period 3 vs period 10 audio
    let vis_clash = encode_retinal_events(&vis_events_clash);
    assert_eq!(vis_clash.signature.dominant_channel, 5);
    let clash_res = engine.ingest_multimodal(&audio_sig, &vis_clash);
    assert!(clash_res.is_err());
    assert_eq!(engine.e_shed_rejections, 1);
    assert_eq!(engine.memory.len(), 1); // Memory stayed uncorrupted
    println!("Mismatch quarantined: Δθ = {} (mod 42), E_shed count = {}, memory entries unchanged ({}).",
             clash_res.unwrap_err(), engine.e_shed_rejections, engine.memory.len());

    println!("\nALL PART 6A WORDLESS SENSORY & SYMPLECTIC RECALL CHECKS PASSED.");
}
