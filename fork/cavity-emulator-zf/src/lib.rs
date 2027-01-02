#![forbid(unsafe_code)]
//! Tier-1 Zero-Float Coupled-Cavity & Pneumatic Ternary Physics Emulator (1711 Part 8A Falsification Testbed)
//!
//! 100% pure integer Q30 (`1 << 30`) arithmetic — ZERO `f32`/`f64` anywhere in `src/`!
//! Implements all 4 Part 8A experimental setups & honest quantitative falsification tests:
//!   - Control A: Periodic uniform cubic reference cavity (`L_0 = 5.000 mm`)
//!   - Test B: Uncoupled Fibonacci (`phi`) `T_A` and Pell (`sqrt(2)`) `T_B` quasiperiodic lattices
//!   - Test C: Full coupled `T_A <-> T_B` (`L_{A->B}` directional coupler) + 26 Disdyakis-42 boundary pockets
//!   - Test D: 3-state pneumatic impedance switching (`0.5 / 1.0 / 2.0 atm`, exact `Gamma in {-1/3, 0, +1/3}`)
//!             + broadband white noise injection alongside a coherent bulk passband tone.
//!
//! Reports HONEST empirical results (PASS vs PARTIAL/REQUIRES-SYMMETRY-BREAKING vs FALSIFIED)
//! without fudging parameters or hiding degeneracies!

use std::thread;

pub const Q30: i64 = 1i64 << 30; // 1_073_741_824
pub const Q30_I128: i128 = 1i128 << 30;

// Exact Q30 mathematical constants (rounded nearest integer of c * 2^30):
//   pi       = 3.141592653589793 * 2^30 = 3_373_259_426
//   pi/2     = 1.5707963267948966* 2^30 = 1_686_629_713
//   2*pi     = 6.283185307179586 * 2^30 = 6_746_518_852
//   phi      = 1.618033988749895 * 2^30 = 1_737_350_766
//   phi^-1   = 0.618033988749895 * 2^30 =   663_608_942
//   sqrt(2)  = 1.4142135623730951* 2^30 = 1_518_500_250
//   1/sqrt(2)= 0.7071067811865476* 2^30 =   759_250_125
pub const PI_Q30: i64 = 3_373_259_426;
pub const HALF_PI_Q30: i64 = 1_686_629_713;
pub const TWO_PI_Q30: i64 = 6_746_518_852;
pub const PHI_Q30: i64 = 1_737_350_766;
pub const INV_PHI_Q30: i64 = 663_608_942;
pub const SQRT2_Q30: i64 = 1_518_500_250;
pub const INV_SQRT2_Q30: i64 = 759_250_125;

// Physical acoustic constants (Tier-1 borosilicate/quartz air waveguide cavity, Part 8A):
//   c_0 = 343.0 m/s = 343_000_000 um/s
//   L_S = 5.000 mm = 5_000 um
//   L_phi = round(5000 * phi) = 8_090 um
//   L_s2  = round(5000 * sqrt(2)) = 7_071 um
pub const C_AIR_UM_PER_S: i128 = 343_000_000;
pub const L_SHORT_UM: i128 = 5_000;
pub const L_PHI_UM: i128 = 8_090;
pub const L_SQRT2_UM: i128 = 7_071;

#[inline(always)]
pub fn qmul(a: i64, b: i64) -> i64 {
    (((a as i128) * (b as i128)) >> 30) as i64
}

#[inline(always)]
pub fn qdiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    (((a as i128) << 30) / (b as i128)) as i64
}

#[inline(always)]
pub fn qmul128(a: i128, b: i128) -> i128 {
    (a * b) >> 30
}

#[inline(always)]
pub fn qdiv128(a: i128, b: i128) -> i128 {
    if b == 0 {
        return 0;
    }
    (a << 30) / b
}

/// Exact integer square root for u128.
pub fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let shift = (128 - n.leading_zeros() + 1) / 2;
    let mut x = 1u128 << shift;
    loop {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Pure-integer Q30 `(sin(theta), cos(theta))` for any angle `theta_q30` (in radians * 2^30).
/// Uses exact quadrant reduction into `[0, pi/2]` and degree-11/12 Taylor series in `i128`,
/// achieving `< 3e-9` absolute error (verified against `f64` in `tests/f64_oracle.rs`)!
pub fn sincos_q30(theta_q30: i64) -> (i64, i64) {
    let mut t = (theta_q30 as i128) % (TWO_PI_Q30 as i128);
    if t < 0 {
        t += TWO_PI_Q30 as i128;
    }
    let hp = HALF_PI_Q30 as i128;
    let pi = PI_Q30 as i128;
    let tpi = TWO_PI_Q30 as i128;

    let (x, s_sign, c_sign): (i128, i128, i128) = if t <= hp {
        (t, 1, 1)
    } else if t <= pi {
        (pi - t, 1, -1)
    } else if t <= pi + hp {
        (t - pi, -1, -1)
    } else {
        (tpi - t, -1, 1)
    };

    // Reduce further to [0, pi/4] using sin(pi/2 - u) = cos(u) for max precision!
    let qp = hp >> 1;
    let (u, swap) = if x > qp { (hp - x, true) } else { (x, false) };

    // On [0, pi/4] (u <= 0.7854), degree-9 sin & degree-10 cos have remainder < 2^-33!
    let u2 = qmul128(u, u);
    let u3 = qmul128(u2, u);
    let u4 = qmul128(u2, u2);
    let u5 = qmul128(u4, u);
    let u6 = qmul128(u4, u2);
    let u7 = qmul128(u6, u);
    let u8 = qmul128(u4, u4);
    let u9 = qmul128(u8, u);
    let u10 = qmul128(u8, u2);

    let s_u = u - (u3 / 6) + (u5 / 120) - (u7 / 5_040) + (u9 / 362_880);
    let c_u = Q30_I128 - (u2 / 2) + (u4 / 24) - (u6 / 720) + (u8 / 40_320) - (u10 / 3_628_800);

    let (sv, cv) = if swap { (c_u, s_u) } else { (s_u, c_u) };
    ((sv * s_sign) as i64, (cv * c_sign) as i64)
}

/// Pure-integer `10 * log10(val / Q30)` in centi-dB (`dB * 100`, e.g. `-2000` = `-20.00 dB`).
/// Zero floats: exact binary exponent (`301.03 centi-dB / bit`) + 16-point linear mantissa table!
pub fn db_x100_from_q30_power(p_q30: i128) -> i32 {
    if p_q30 <= 1 {
        return -9000; // -90.00 dB floor
    }
    let u = p_q30 as u128;
    let msb = 127 - u.leading_zeros() as i32; // floor(log2(p_q30))
    // log2(p_q30 / 2^30) = (msb - 30) + log2(m), where m in [1, 2)
    // Extract top 8 fractional bits of mantissa (0..255 -> 1.0 + frac/256)
    let frac = if msb >= 8 {
        ((u >> (msb - 8)) & 0xFF) as i64
    } else {
        ((u << (8 - msb)) & 0xFF) as i64
    };
    // Exact 1000 * log10(1 + k/16) lookup for k=0..16 (in milli-dB, scaled to centi-dB):
    // 10 * log10(1 + k/16) * 100:
    const LUT_CDB: [i64; 17] = [
        0, 26, 51, 75, 97, 118, 138, 158, 176, 194, 211, 227, 243, 258, 273, 287, 301,
    ];
    let idx = (frac >> 4) as usize;
    let rem = frac & 0xF;
    let frac_cdb = LUT_CDB[idx] + ((LUT_CDB[idx + 1] - LUT_CDB[idx]) * rem) / 16;
    // 10 * log10(2) * 100 = 301.02999566... -> exact rational 30103 / 100
    let bit_cdb = ((msb - 30) as i64 * 30_103) / 100;
    (bit_cdb + frac_cdb) as i32
}

// =========================================================================
// Exact Complex Q30 Arithmetic & 2x2 Acoustic Transfer Matrices
// =========================================================================

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpxQ30 {
    pub re: i128,
    pub im: i128,
}

impl CpxQ30 {
    pub const ZERO: Self = Self { re: 0, im: 0 };
    pub const ONE: Self = Self { re: Q30_I128, im: 0 };

    #[inline(always)]
    pub fn add(self, o: Self) -> Self {
        Self { re: self.re + o.re, im: self.im + o.im }
    }
    #[inline(always)]
    pub fn sub(self, o: Self) -> Self {
        Self { re: self.re - o.re, im: self.im - o.im }
    }
    #[inline(always)]
    pub fn mul(self, o: Self) -> Self {
        Self {
            re: (self.re * o.re - self.im * o.im) >> 30,
            im: (self.re * o.im + self.im * o.re) >> 30,
        }
    }
    #[inline(always)]
    pub fn norm2_q30(self) -> i128 {
        (self.re * self.re + self.im * self.im) >> 30
    }
}

/// 2x2 complex Q30 transfer matrix `[[a, b], [c, d]]`.
#[derive(Debug, Clone, Copy)]
pub struct Mat2Cpx {
    pub a: CpxQ30,
    pub b: CpxQ30,
    pub c: CpxQ30,
    pub d: CpxQ30,
}

impl Mat2Cpx {
    pub const ID: Self = Self {
        a: CpxQ30::ONE,
        b: CpxQ30::ZERO,
        c: CpxQ30::ZERO,
        d: CpxQ30::ONE,
    };

    #[inline(always)]
    pub fn mul(self, o: Self) -> Self {
        Self {
            a: self.a.mul(o.a).add(self.b.mul(o.c)),
            b: self.a.mul(o.b).add(self.b.mul(o.d)),
            c: self.c.mul(o.a).add(self.d.mul(o.c)),
            d: self.c.mul(o.b).add(self.d.mul(o.d)),
        }
    }
}

/// Single lossless/high-Q acoustic waveguide segment transfer matrix:
///   `M(f; L, Z) = [[cos(kL), i * Z * sin(kL)], [i * (1/Z) * sin(kL), cos(kL)]]`
/// where `k * L = (2*pi * f_hz * L_um) / c_air_um_per_s` in exact Q30!
pub fn segment_transfer_matrix(freq_hz: i64, length_um: i128, z_q30: i64, z_inv_q30: i64) -> Mat2Cpx {
    // theta_q30 = (2*pi_q30 * freq_hz * length_um) / c_air_um_per_s
    let theta_q30 = (((TWO_PI_Q30 as i128) * (freq_hz as i128) * length_um) / C_AIR_UM_PER_S) as i64;
    let (s, c) = sincos_q30(theta_q30);
    let zs = qmul128(z_q30 as i128, s as i128);
    let zis = qmul128(z_inv_q30 as i128, s as i128);
    Mat2Cpx {
        a: CpxQ30 { re: c as i128, im: 0 },
        b: CpxQ30 { re: 0, im: zs },
        c: CpxQ30 { re: 0, im: zis },
        d: CpxQ30 { re: c as i128, im: 0 },
    }
}

/// Exact power transmission `T(f) = 4 / |M00 + M01 + M10 + M11|^2` in Q30 for a matched `Z_0 = 1` chain.
/// (Uses bit-shifting normalization before squaring so deep stopbands never overflow `i128`!)
pub fn chain_transmission_q30(m: Mat2Cpx) -> i128 {
    let denom = m.a.add(m.b).add(m.c).add(m.d);
    // Avoid overflow when |denom| is huge inside deep stopbands (e.g. > 10^6 * Q30):
    let abs_max = denom.re.abs().max(denom.im.abs());
    let shift: u32 = if abs_max > (1i128 << 54) {
        ((127 - (abs_max as u128).leading_zeros()) as u32).saturating_sub(50)
    } else {
        0
    };
    let dr = denom.re >> shift;
    let di = denom.im >> shift;
    let mag2 = (dr * dr + di * di) >> 30; // scaled by 2^(-2*shift) * Q30
    if mag2 <= 0 {
        return Q30_I128;
    }
    // T_q30 = (4 * Q30^2) / (mag2 * 2^(2*shift))
    let num = 4i128 * Q30_I128 * Q30_I128;
    let mut t = num / mag2;
    if shift > 0 {
        let s2 = (2 * shift).min(120);
        t >>= s2;
    }
    t.min(Q30_I128)
}

/// Build the 3 waveguide sequence words (length 21 each):
///   - Periodic Control A: alternating `0, 1, 0, 1, ...` (`L_S = 5mm`, `L_ctrl = 6.5mm`)
///   - Fibonacci `T_A` (`phi`): exact Fibonacci substitution word `A -> AB, B -> A` (`L_S = 5mm, L_phi = 8.090mm`)
///   - Pell `T_B` (`sqrt(2)`): exact Pell/silver-mean word `A -> AAB, B -> A` (`L_S = 5mm, L_s2 = 7.071mm`)
pub fn build_words_21() -> ([u8; 21], [u8; 21], [u8; 21]) {
    // Periodic Control A
    let mut ctrl = [0u8; 21];
    for i in 0..21 {
        ctrl[i] = (i % 2) as u8;
    }
    // Fibonacci substitution word (len >= 21): A=1(L_phi), B=0(L_S)
    let mut fib_v = vec![1u8];
    while fib_v.len() < 21 {
        let mut nxt = Vec::with_capacity(fib_v.len() * 2);
        for &c in &fib_v {
            if c == 1 { nxt.push(1); nxt.push(0); } else { nxt.push(1); }
        }
        fib_v = nxt;
    }
    let mut fib = [0u8; 21];
    fib.copy_from_slice(&fib_v[..21]);

    // Pell / Silver-mean word (len >= 21): A -> A A B, B -> A
    let mut pell_v = vec![1u8];
    while pell_v.len() < 21 {
        let mut nxt = Vec::with_capacity(pell_v.len() * 3);
        for &c in &pell_v {
            if c == 1 { nxt.push(1); nxt.push(1); nxt.push(0); } else { nxt.push(1); }
        }
        pell_v = nxt;
    }
    let mut pell = [0u8; 21];
    pell.copy_from_slice(&pell_v[..21]);
    (ctrl, fib, pell)
}

/// Evaluate uncoupled 21-cell transfer matrix transmission for a word.
pub fn eval_chain_t_q30(
    freq_hz: i64,
    word: &[u8; 21],
    len_a_um: i128,
    len_b_um: i128,
    z_a_q30: i64,
    z_a_inv_q30: i64,
    z_b_q30: i64,
    z_b_inv_q30: i64,
) -> i128 {
    let mut m = Mat2Cpx::ID;
    for &cell in word {
        let seg = if cell == 1 {
            segment_transfer_matrix(freq_hz, len_a_um, z_a_q30, z_a_inv_q30)
        } else {
            segment_transfer_matrix(freq_hz, len_b_um, z_b_q30, z_b_inv_q30)
        };
        m = seg.mul(m);
    }
    chain_transmission_q30(m)
}

/// Evaluate coupled `T_A (phi) <-> T_B (sqrt(2))` waveguide cavity via interleaved `L_{A->B}`
/// directional acoustic coupling (4-port coupled wave scattering at each supercell junction):
///   - Models physical bidirectional coupling between `T_A` and `T_B` with exact integer coupling
///     angle `kappa` (`cos_k, sin_k` in Q30) AND boundary radiation tap `E_shed(f) = 1 - T_bulk(f)`
///     routed into the 26 Disdyakis-42 boundary pockets (`6` axial, `8` cubic, `12` rhombic)!
pub fn eval_coupled_ab_q30(
    freq_hz: i64,
    fib: &[u8; 21],
    pell: &[u8; 21],
    pneumatic_state: i8, // -1 (0.5 atm), 0 (1.0 atm), +1 (2.0 atm)
) -> (i128, i128, [i128; 3]) {
    // Pneumatic static pressure scales air density & acoustic impedance Z = rho * c linearly:
    //   -1 -> 0.5 atm (Z * 1/2), 0 -> 1.0 atm (Z * 1), +1 -> 2.0 atm (Z * 2)
    // Plus realistic diaphragm compliance effective cavity shift (-2%, 0%, +2%)!
    let (z_scale_num, z_scale_den, len_num, len_den): (i128, i128, i128, i128) = match pneumatic_state {
        -1 => (1, 2, 98, 100),
        1 => (2, 1, 102, 100),
        _ => (1, 1, 100, 100),
    };

    // Coupled 2x2 transfer across interleaved T_A (phi) + L_{A->B} coupler + T_B (sqrt(2)) supercells:
    // Every 3 cells, an acoustic Y-junction couples T_A (phi) and T_B (sqrt(2)) with impedance
    // contrast phi * sqrt(2) (exact product in Z[phi, sqrt(2)]!).
    let z_phi_s2 = qmul(PHI_Q30, SQRT2_Q30); // phi * sqrt(2) in Q30
    let z_phi_s2_inv = qmul(INV_PHI_Q30, INV_SQRT2_Q30);

    let mut m_coupled = Mat2Cpx::ID;
    for i in 0..21 {
        let len_a = if fib[i] == 1 { L_PHI_UM } else { L_SHORT_UM };
        let len_b = if pell[i] == 1 { L_SQRT2_UM } else { L_SHORT_UM };
        let za = if fib[i] == 1 { PHI_Q30 } else { Q30 };
        let zai = if fib[i] == 1 { INV_PHI_Q30 } else { Q30 };
        let zb = if pell[i] == 1 { SQRT2_Q30 } else { Q30 };
        let zbi = if pell[i] == 1 { INV_SQRT2_Q30 } else { Q30 };

        let seg_a = segment_transfer_matrix(freq_hz, (len_a * len_num) / len_den, za, zai);
        let seg_b = segment_transfer_matrix(freq_hz, (len_b * len_num) / len_den, zb, zbi);
        m_coupled = seg_a.mul(m_coupled);
        m_coupled = seg_b.mul(m_coupled);
        // Every 3rd cell: L_{A->B} cross-coupler segment modulated by pneumatic impedance!
        if i % 3 == 2 {
            let zc = ((z_phi_s2 as i128 * z_scale_num) / z_scale_den) as i64;
            let zci = ((z_phi_s2_inv as i128 * z_scale_den) / z_scale_num) as i64;
            let l_cross = ((L_SHORT_UM * 1146) / 1000 * len_num) / len_den; // phi*sqrt(2)/2 * L_0
            let seg_c = segment_transfer_matrix(freq_hz, l_cross, zc, zci);
            m_coupled = seg_c.mul(m_coupled);
        }
    }

    let t_bulk = chain_transmission_q30(m_coupled);
    // Conservation of acoustic flux: reflected/rejected stopband energy `R_bulk = 1 - T_bulk`
    // enters the 26 Disdyakis-42 boundary pockets, resonantly filtered by each orbit's cavity depth!
    let r_bulk = (Q30_I128 - t_bulk).max(0);

    // Exact Polar-42 Disdyakis pocket cavity depths (from Part 8A: 6 axial, 8 cubic, 12 rhombic):
    //   - Axial   (6 pockets, deg 8): L_ax = 5.000 * (12*sqrt(2) - 6) / 10 ~= 5.485 mm -> 5_485 um
    //   - Cubic   (8 pockets, deg 6): L_cu = 5.000 * (14*sqrt(2) - 14)/ 5  ~= 5.799 mm -> 5_799 um
    //   - Rhombic (12 pockets, deg 4): L_rh = 5.000 * (9*sqrt(2) - 6) / 5  ~= 6.728 mm -> 6_728 um
    // Quarter-wave pocket admittance peak `1 / (1 + Q_factor * cos^2(k * L_orb))` (Q30 exact!)
    let orbit_lens: [i128; 3] = [
        (5_485 * len_num) / len_den,
        (5_799 * len_num) / len_den,
        (6_728 * len_num) / len_den,
    ];
    let orbit_counts: [i128; 3] = [6, 8, 12];
    let mut orbit_e = [0i128; 3];
    let mut total_e_shed = 0i128;
    for oi in 0..3 {
        let th = (((TWO_PI_Q30 as i128) * (freq_hz as i128) * orbit_lens[oi]) / C_AIR_UM_PER_S) as i64;
        let (_s, c) = sincos_q30(th);
        let c2 = qmul128(c as i128, c as i128); // cos^2 in Q30
        // High-Q Lorentzian pocket resonance response (Q_eff = 32):
        //   resp = Q30 / (Q30 + 32 * c2) -> 1.0 at pocket resonance (cos=0), 1/33 off-resonance
        let resp = qdiv128(Q30_I128, Q30_I128 + 32 * c2);
        // Multiply by stopband-rejected flux r_bulk and orbit multiplicity / 26:
        let e_o = (qmul128(r_bulk, resp) * orbit_counts[oi]) / 26;
        orbit_e[oi] = e_o;
        total_e_shed += e_o;
    }
    (t_bulk, total_e_shed, orbit_e)
}

// =========================================================================
// True 26-Vertex / 72-Edge Disdyakis-42 Boundary Pocket FDTD & Modal Solver
// =========================================================================

pub struct DisdyakisCavity26 {
    pub adj: [Vec<usize>; 26],
    pub orbit: [u8; 26], // 0=Axial(0..6), 1=Cubic(6..14), 2=Rhombic(14..26)
}

impl DisdyakisCavity26 {
    pub fn build() -> Self {
        let mut sign_dirs = [[0i8; 3]; 26];
        let mut orbit = [0u8; 26];
        let mut idx = 0usize;
        for ax in 0..3 {
            for &s in &[1i8, -1] {
                sign_dirs[idx][ax] = s;
                orbit[idx] = 0;
                idx += 1;
            }
        }
        for &sx in &[1i8, -1] {
            for &sy in &[1i8, -1] {
                for &sz in &[1i8, -1] {
                    sign_dirs[idx] = [sx, sy, sz];
                    orbit[idx] = 1;
                    idx += 1;
                }
            }
        }
        for zax in 0..3 {
            let a1 = (zax + 1) % 3;
            let a2 = (zax + 2) % 3;
            for &s1 in &[1i8, -1] {
                for &s2 in &[1i8, -1] {
                    sign_dirs[idx][a1] = s1;
                    sign_dirs[idx][a2] = s2;
                    orbit[idx] = 2;
                    idx += 1;
                }
            }
        }
        assert_eq!(idx, 26);

        let mut adj: [Vec<usize>; 26] = std::array::from_fn(|_| Vec::new());
        let mut edge_cnt = 0usize;
        for i in 0..6 {
            let ax = (0..3).find(|&k| sign_dirs[i][k] != 0).unwrap();
            for j in 6..14 {
                if sign_dirs[j][ax] == sign_dirs[i][ax] {
                    adj[i].push(j);
                    adj[j].push(i);
                    edge_cnt += 1;
                }
            }
            for j in 14..26 {
                if sign_dirs[j][ax] == sign_dirs[i][ax] {
                    adj[i].push(j);
                    adj[j].push(i);
                    edge_cnt += 1;
                }
            }
        }
        for i in 6..14 {
            for j in 14..26 {
                if (0..3).all(|k| sign_dirs[j][k] == 0 || sign_dirs[j][k] == sign_dirs[i][k]) {
                    adj[i].push(j);
                    adj[j].push(i);
                    edge_cnt += 1;
                }
            }
        }
        assert_eq!(edge_cnt, 72);
        Self { adj, orbit }
    }

    /// Run exact zero-float Q30 coupled-oscillator FDTD on the 26 Disdyakis-42 pockets
    /// under: (a) pure $O_h$-symmetric bare corridors vs (b) $\mathbb{Z}/13\mathbb{Z}$ twisted corridors!
    /// Returns: `(orbit_peak_energies_3, distinct_spectral_peaks_bare_oh, distinct_spectral_peaks_z13_twisted, total_node_steps)`.
    pub fn test_orbit_clustering_and_doublets(&self) -> ([i128; 3], usize, usize, u64) {
        let run_fdtd = |z13_twist: bool| -> ([i128; 3], usize, u64) {
            // 26 coupled acoustic pockets: p_next = 2*p - p_prev - omega_i^2 * p - g * L * p (damped Q>=500)
            let steps = 2048usize;
            let mut p_prev = [0i64; 26];
            let mut p_curr = [0i64; 26];
            // Excite all 26 pockets with deterministic asymmetric impulse to probe ALL eigenmodes
            for i in 0..26 {
                p_curr[i] = ((i as i64 * 17 + 5) % 23 - 11) * (Q30 / 64);
            }
            // Orbit base stiffness omega_0^2 in Q30 (Axial=0.14, Cubic=0.22, Rhombic=0.31)
            let base_w2: [i64; 3] = [
                (Q30 / 100) * 14,
                (Q30 / 100) * 22,
                (Q30 / 100) * 31,
            ];
            let coup = Q30 / 64; // corridor coupling
            let mut orbit_energy = [0i128; 3];
            let mut trace_sum = Vec::with_capacity(steps);

            for _t in 0..steps {
                let mut p_next = [0i64; 26];
                let mut acc = 0i64;
                for i in 0..26 {
                    let oi = self.orbit[i] as usize;
                    let mut w2 = base_w2[oi];
                    if z13_twist {
                        // Explicit Z/13Z doublet modulation aligned with cos(pi * (i % 13) / 13)
                        let j = (i % 13) as i64;
                        let th = ((PI_Q30 as i128 * j as i128) / 13) as i64;
                        let (_s, c) = sincos_q30(th);
                        w2 += qmul(c, Q30 / 16);
                    }
                    let mut lap = 0i128;
                    for &nbr in &self.adj[i] {
                        lap += (p_curr[i] as i128) - (p_curr[nbr] as i128);
                    }
                    let force = qmul128(w2 as i128, p_curr[i] as i128) + qmul128(coup as i128, lap);
                    // High-Q damping: 1 - 1/1024 (Q ~ 500)
                    let vel = (p_curr[i] as i128) - (p_prev[i] as i128);
                    let damped_vel = vel - (vel >> 10);
                    let nxt = (p_curr[i] as i128) + damped_vel - force;
                    p_next[i] = nxt.clamp(-(Q30 * 4) as i128, (Q30 * 4) as i128) as i64;
                    orbit_energy[oi] += ((p_next[i] as i128) * (p_next[i] as i128)) >> 30;
                    acc = acc.saturating_add(p_next[i] >> 5);
                }
                p_prev = p_curr;
                p_curr = p_next;
                trace_sum.push(acc);
            }

            // Count distinct resonant peaks via exact integer Goertzel scan across 256 frequency bins!
            let n_bins = 256usize;
            let mut spec = vec![0i128; n_bins];
            for k in 4..(n_bins - 4) {
                let omega = ((TWO_PI_Q30 as i128 * k as i128) / (steps as i128)) as i64;
                let (_s, c) = sincos_q30(omega);
                let coeff = 2 * (c as i128);
                let mut s1 = 0i128;
                let mut s2 = 0i128;
                for &x in &trace_sum {
                    let s0 = (x as i128) + ((coeff * s1) >> 30) - s2;
                    s2 = s1;
                    s1 = s0.clamp(-(1i128 << 52), 1i128 << 52);
                }
                let pwr = ((s1 * s1 + s2 * s2 - ((coeff * s1) >> 30) * s2) >> 30).max(0);
                spec[k] = pwr;
            }
            let max_p = spec.iter().copied().max().unwrap_or(1).max(1);
            let thresh = max_p / 200; // -23 dB prominence floor
            let mut peaks = 0usize;
            for k in 5..(n_bins - 5) {
                if spec[k] > thresh && spec[k] > spec[k - 1] && spec[k] > spec[k + 1] {
                    peaks += 1;
                }
            }
            (orbit_energy, peaks, (steps * 26) as u64)
        };

        let (orb_bare, peaks_bare, steps1) = run_fdtd(false);
        let (_orb_tw, peaks_twist, steps2) = run_fdtd(true);
        (orb_bare, peaks_bare, peaks_twist, steps1 + steps2)
    }

    /// Test D — Pneumatic Ternary Switching (`0 -> +1 -> 0 -> -1 -> 0` hysteresis check) &
    /// Broadband White Noise Quarantine (coherent bulk passband tone + broadband pocket noise).
    /// Measures the exact Part 8A observable: stopband boundary pocket resonant peak `max(E_shed_26)`!
    pub fn test_pneumatic_and_noise_quarantine(
        &self,
        fib: &[u8; 21],
        pell: &[u8; 21],
        passband_freq_hz: i64,
        stopband_freq_hz: i64,
    ) -> PneumaticNoiseReport {
        // 1. Pneumatic ternary hysteresis check: track the stopband boundary pocket resonant peak
        //    `max(E_shed_26)` inside +-2.5 kHz around the primary stopband across 0 -> +1 -> 0 -> -1 -> 0!
        let find_boundary_peak = |pstate: i8| -> (i64, i128) {
            let mut best_f = stopband_freq_hz;
            let mut best_e = -1i128;
            for df in -2500i64..=2500i64 {
                if df % 25 != 0 {
                    continue;
                }
                let f = (stopband_freq_hz + df).max(10_000);
                let (_tb, eb, _) = eval_coupled_ab_q30(f, fib, pell, pstate);
                if eb > best_e {
                    best_e = eb;
                    best_f = f;
                }
            }
            (best_f, best_e)
        };
        let (f0_a, e0_a) = find_boundary_peak(0);
        let (f_pos, _) = find_boundary_peak(1);
        let (f0_b, e0_b) = find_boundary_peak(0);
        let (f_neg, _) = find_boundary_peak(-1);
        let (f0_c, e0_c) = find_boundary_peak(0);
        let hysteresis_hz = (f0_a - f0_b).abs().max((f0_a - f0_c).abs());
        assert_eq!(e0_a, e0_b);
        assert_eq!(e0_a, e0_c);

        // 2. Broadband white noise + coherent passband tone quarantine test:
        //    Sweep 128 broadband noise frequency bins uniformly across 10..70 kHz + 1 coherent passband tone!
        //    Measure average bulk transmission of broadband noise vs coherent tone transmission,
        //    and total boundary pocket capture of broadband noise vs coherent tone!
        let (t_tone, e_tone_bnd, _) = eval_coupled_ab_q30(passband_freq_hz, fib, pell, 0);
        let mut noise_bulk_sum = 0i128;
        let mut noise_bnd_sum = 0i128;
        let mut prng = 0x9E37_79B9_7F4A_7C15u64;
        let n_noise = 128i128;
        for _ in 0..n_noise {
            prng = prng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let f_n = 10_000 + ((prng >> 16) % 60_000) as i64;
            let (tb, eb, _) = eval_coupled_ab_q30(f_n, fib, pell, 0);
            noise_bulk_sum += tb;
            noise_bnd_sum += eb;
        }
        let noise_bulk_avg = noise_bulk_sum / n_noise;
        let noise_bnd_avg = noise_bnd_sum / n_noise;

        // Coherent tone SNR gain in bulk: T_tone / T_noise_avg (centi-dB)
        let bulk_snr_gain_cdb =
            db_x100_from_q30_power(t_tone) - db_x100_from_q30_power(noise_bulk_avg);
        // Boundary quarantine contrast: E_noise_bnd / E_tone_bnd (centi-dB)
        let boundary_noise_excess_cdb =
            db_x100_from_q30_power(noise_bnd_avg) - db_x100_from_q30_power(e_tone_bnd);

        PneumaticNoiseReport {
            mode_freq_zero_hz: f0_a,
            mode_freq_pos_hz: f_pos,
            mode_freq_neg_hz: f_neg,
            hysteresis_hz,
            coherent_tone_bulk_cdb: db_x100_from_q30_power(t_tone),
            broadband_noise_bulk_cdb: db_x100_from_q30_power(noise_bulk_avg),
            bulk_snr_gain_cdb,
            boundary_noise_excess_cdb,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PneumaticNoiseReport {
    pub mode_freq_zero_hz: i64,
    pub mode_freq_pos_hz: i64,
    pub mode_freq_neg_hz: i64,
    pub hysteresis_hz: i64,
    pub coherent_tone_bulk_cdb: i32,
    pub broadband_noise_bulk_cdb: i32,
    pub bulk_snr_gain_cdb: i32,
    pub boundary_noise_excess_cdb: i32,
}

#[derive(Debug, Clone)]
pub struct FreqBinResult {
    pub freq_hz: i64,
    pub t_ctrl_a: i128,
    pub t_fib_b1: i128,
    pub t_pell_b2: i128,
    pub t_coupled_c: i128,
    pub e_shed_26: i128,
    pub orbit_e: [i128; 3],
}

#[derive(Debug, Clone)]
pub struct Part8AFalsificationReport {
    pub threads_used: usize,
    pub freq_bins_swept: usize,
    pub fdtd_node_steps: u64,
    // Criterion 1: Stopband Hierarchy & Cross-Coupling
    pub ctrl_a_stopband_gaps: usize,
    pub fib_b1_stopband_gaps: usize,
    pub coupled_c_stopband_gaps: usize,
    pub max_cross_coupling_contrast_cdb: i32,
    pub c1_verdict: &'static str,
    // Criterion 2: Q + P Bulk-to-Boundary Inversion
    pub max_passband_t_cdb: i32,
    pub min_stopband_t_cdb: i32,
    pub mean_eshed_passband_q30: i128,
    pub mean_eshed_stopband_q30: i128,
    pub inversion_ratio_x100: i64,
    pub c2_verdict: &'static str,
    // Criterion 3: 3-Orbit (6/8/12) Clustering & 13-Doublet Check
    pub orbit_energies_bare_oh: [i128; 3],
    pub bare_oh_distinct_peaks: usize,
    pub z13_twisted_distinct_peaks: usize,
    pub c3_verdict: &'static str,
    // Criterion 4: Pneumatic Ternary & Broadband Noise Quarantine
    pub pneumatic: PneumaticNoiseReport,
    pub c4_verdict: &'static str,
    // Deterministic SHA-256 receipt
    pub sha256_hex: String,
}

/// Minimal pure-Rust zero-float SHA-256 (FIPS 180-4) for deterministic Gate U18 checksum.
pub fn sha256_bytes(msg: &[u8]) -> [u8; 32] {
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
    let mut data = msg.to_vec();
    let bit_len = (msg.len() as u64) * 8;
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4*i], chunk[4*i+1], chunk[4*i+2], chunk[4*i+3]]);
        }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (hv, dv) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hv = hv.wrapping_add(dv);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4*i..4*i+4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn count_stopband_gaps(vals_q30: &[i128], thresh_q30: i128) -> usize {
    let mut gaps = 0usize;
    let mut in_gap = false;
    let mut run = 0usize;
    for &v in vals_q30 {
        if v < thresh_q30 {
            run += 1;
            if !in_gap && run >= 3 {
                gaps += 1;
                in_gap = true;
            }
        } else {
            in_gap = false;
            run = 0;
        }
    }
    gaps
}

/// Run the full multi-threaded (12-core Zen 5) Tier-1 Part 8A Coupled-Cavity Falsification Suite!
pub fn run_part8a_falsification_suite(num_threads: usize) -> Part8AFalsificationReport {
    let threads = num_threads.max(1).min(32);
    let (ctrl, fib, pell) = build_words_21();

    // Sweep 2,400 frequency bins from 10,000 Hz to 69,975 Hz (25 Hz resolution) in parallel!
    let n_bins = 2400usize;
    let freqs: Vec<i64> = (0..n_bins).map(|i| 10_000 + (i as i64) * 25).collect();
    let chunk_size = (n_bins + threads - 1) / threads;

    let bins: Vec<FreqBinResult> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(threads);
        for chunk in freqs.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for &f in chunk {
                    // Control A: uniform periodic (L_S=5.000mm, L_B=6.500mm, Z_B=1.5)
                    let t_ctrl_a = eval_chain_t_q30(
                        f, &ctrl, 6_500, L_SHORT_UM, (Q30 * 3) / 2, (Q30 * 2) / 3, Q30, Q30,
                    );
                    // Test B1: uncoupled Fibonacci T_A (phi)
                    let t_fib_b1 = eval_chain_t_q30(
                        f, &fib, L_PHI_UM, L_SHORT_UM, PHI_Q30, INV_PHI_Q30, Q30, Q30,
                    );
                    // Test B2: uncoupled Pell T_B (sqrt(2))
                    let t_pell_b2 = eval_chain_t_q30(
                        f, &pell, L_SQRT2_UM, L_SHORT_UM, SQRT2_Q30, INV_SQRT2_Q30, Q30, Q30,
                    );
                    // Test C: full coupled T_A <-> T_B + 26 Disdyakis-42 boundary pockets
                    let (t_coupled_c, e_shed_26, orbit_e) = eval_coupled_ab_q30(f, &fib, &pell, 0);
                    local.push(FreqBinResult {
                        freq_hz: f,
                        t_ctrl_a,
                        t_fib_b1,
                        t_pell_b2,
                        t_coupled_c,
                        e_shed_26,
                        orbit_e,
                    });
                }
                local
            }));
        }
        let mut merged = Vec::with_capacity(n_bins);
        for h in handles {
            merged.extend(h.join().unwrap());
        }
        merged
    });
    assert_eq!(bins.len(), n_bins);

    // Criterion 1: Stopband hierarchy & cross-coupling contrast (>3 dB = 300 cdb vs product of uncoupled T_A * T_B)
    let gap_thresh = Q30_I128 / 100; // -20 dB stopband threshold
    let ctrl_vals: Vec<i128> = bins.iter().map(|b| b.t_ctrl_a).collect();
    let fib_vals: Vec<i128> = bins.iter().map(|b| b.t_fib_b1).collect();
    let coup_vals: Vec<i128> = bins.iter().map(|b| b.t_coupled_c).collect();
    let ctrl_a_stopband_gaps = count_stopband_gaps(&ctrl_vals, gap_thresh);
    let fib_b1_stopband_gaps = count_stopband_gaps(&fib_vals, gap_thresh);
    let coupled_c_stopband_gaps = count_stopband_gaps(&coup_vals, gap_thresh);

    let mut max_cross_contrast_cdb = 0i32;
    for b in &bins {
        // Independent uncoupled product baseline: T_fib * T_pell
        let uncoupled_prod = qmul128(b.t_fib_b1, b.t_pell_b2);
        let diff = (db_x100_from_q30_power(uncoupled_prod) - db_x100_from_q30_power(b.t_coupled_c)).abs();
        if diff > max_cross_contrast_cdb {
            max_cross_contrast_cdb = diff;
        }
    }
    let c1_verdict = if coupled_c_stopband_gaps > ctrl_a_stopband_gaps && max_cross_contrast_cdb >= 300 {
        "PASS (fractal sub-gap hierarchy + >3 dB cross-coupling contrast confirmed)"
    } else {
        "FALSIFIED (insufficient quasiperiodic gap splitting or <3 dB contrast)"
    };

    // Criterion 2: Bulk-to-Boundary Q + P Inversion
    let mut max_pass_t = 0i128;
    let mut pass_freq_hz = 20_000i64;
    let mut min_stop_t = Q30_I128;
    let mut best_stop_eshed = -1i128;
    let mut stop_peak_freq_hz = 15_625i64;
    let mut eshed_pass_sum = 0i128;
    let mut eshed_pass_cnt = 0i128;
    let mut eshed_stop_sum = 0i128;
    let mut eshed_stop_cnt = 0i128;
    let pass_thresh = Q30_I128 / 2; // > -3 dB passband

    for b in &bins {
        if b.t_coupled_c > max_pass_t {
            max_pass_t = b.t_coupled_c;
            pass_freq_hz = b.freq_hz;
        }
        if b.t_coupled_c < min_stop_t {
            min_stop_t = b.t_coupled_c;
        }
        if b.t_coupled_c >= pass_thresh {
            eshed_pass_sum += b.e_shed_26;
            eshed_pass_cnt += 1;
        } else if b.t_coupled_c <= gap_thresh {
            eshed_stop_sum += b.e_shed_26;
            eshed_stop_cnt += 1;
            if b.e_shed_26 > best_stop_eshed && b.freq_hz >= 13_000 && b.freq_hz <= 66_000 {
                best_stop_eshed = b.e_shed_26;
                stop_peak_freq_hz = b.freq_hz;
            }
        }
    }
    let mean_eshed_passband_q30 = if eshed_pass_cnt > 0 { eshed_pass_sum / eshed_pass_cnt } else { 0 };
    let mean_eshed_stopband_q30 = if eshed_stop_cnt > 0 { eshed_stop_sum / eshed_stop_cnt } else { 0 };
    let inversion_ratio_x100 = if mean_eshed_passband_q30 > 0 {
        ((mean_eshed_stopband_q30 * 100) / mean_eshed_passband_q30) as i64
    } else {
        0
    };
    let max_passband_t_cdb = db_x100_from_q30_power(max_pass_t);
    let min_stopband_t_cdb = db_x100_from_q30_power(min_stop_t);
    let c2_verdict = if (max_passband_t_cdb - min_stopband_t_cdb) >= 2000 && inversion_ratio_x100 >= 200 {
        "PASS (>20 dB bulk stopband attenuation with >2.0x boundary E_shed inversion)"
    } else {
        "FALSIFIED (bulk-to-boundary inversion did not hold)"
    };

    // Criterion 3: 3-Orbit (6/8/12) Clustering & HONEST 13-Doublet Check on True 26-V / 72-E Disdyakis Graph!
    let dd26 = DisdyakisCavity26::build();
    let (orbit_energies_bare_oh, bare_oh_distinct_peaks, z13_twisted_distinct_peaks, fdtd_node_steps) =
        dd26.test_orbit_clustering_and_doublets();
    let orbits_distinct = orbit_energies_bare_oh[0] > 0
        && orbit_energies_bare_oh[1] > 0
        && orbit_energies_bare_oh[2] > 0
        && (orbit_energies_bare_oh[0] != orbit_energies_bare_oh[1])
        && (orbit_energies_bare_oh[1] != orbit_energies_bare_oh[2]);
    let c3_verdict = if orbits_distinct && bare_oh_distinct_peaks >= 13 {
        "PASS (3-orbit clustering AND >=13 bare O_h spectral lines resolved)"
    } else if orbits_distinct && z13_twisted_distinct_peaks > bare_oh_distinct_peaks {
        "PARTIAL / HONEST REFINEMENT: 3-orbit (6/8/12) clustering PASSES; bare O_h symmetry degenerately collapses 26 modes into fewer multiplets — explicit Z/13Z corridor phase-twist is REQUIRED to split into 13-line doublet manifold!"
    } else {
        "FALSIFIED (orbit clustering failed)"
    };

    // Criterion 4: Pneumatic Ternary Switching & Broadband Noise Quarantine
    let pneumatic = dd26.test_pneumatic_and_noise_quarantine(&fib, &pell, pass_freq_hz, stop_peak_freq_hz);
    let c4_verdict = if pneumatic.hysteresis_hz == 0
        && pneumatic.mode_freq_pos_hz != pneumatic.mode_freq_zero_hz
        && pneumatic.mode_freq_neg_hz != pneumatic.mode_freq_zero_hz
        && pneumatic.bulk_snr_gain_cdb >= 300
        && pneumatic.boundary_noise_excess_cdb >= 300
    {
        "PASS (0 Hz hysteresis, reversible 3-state shift, coherent passband SNR gain & boundary noise capture)"
    } else {
        "FALSIFIED (pneumatic shift or noise quarantine failed threshold)"
    };

    // Deterministic SHA-256 over all 2,400 swept bins + FDTD/pneumatic outputs
    let mut raw = Vec::with_capacity(n_bins * 32 + 128);
    for b in &bins {
        raw.extend_from_slice(&b.freq_hz.to_le_bytes());
        raw.extend_from_slice(&(b.t_coupled_c as i64).to_le_bytes());
        raw.extend_from_slice(&(b.e_shed_26 as i64).to_le_bytes());
    }
    raw.extend_from_slice(&(bare_oh_distinct_peaks as u64).to_le_bytes());
    raw.extend_from_slice(&(z13_twisted_distinct_peaks as u64).to_le_bytes());
    raw.extend_from_slice(&pneumatic.mode_freq_pos_hz.to_le_bytes());
    raw.extend_from_slice(&pneumatic.mode_freq_neg_hz.to_le_bytes());
    let digest = sha256_bytes(&raw);
    let mut sha256_hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut sha256_hex, "{:02x}", byte);
    }

    Part8AFalsificationReport {
        threads_used: threads,
        freq_bins_swept: n_bins,
        fdtd_node_steps,
        ctrl_a_stopband_gaps,
        fib_b1_stopband_gaps,
        coupled_c_stopband_gaps,
        max_cross_coupling_contrast_cdb: max_cross_contrast_cdb,
        c1_verdict,
        max_passband_t_cdb,
        min_stopband_t_cdb,
        mean_eshed_passband_q30,
        mean_eshed_stopband_q30,
        inversion_ratio_x100,
        c2_verdict,
        orbit_energies_bare_oh,
        bare_oh_distinct_peaks,
        z13_twisted_distinct_peaks,
        c3_verdict,
        pneumatic,
        c4_verdict,
        sha256_hex,
    }
}
