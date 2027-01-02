#![forbid(unsafe_code)]

/// Exact element of Z[φ, √2] with bounded i64 lanes (fits 4x64b = 256b AVX2/FPGA bus).
#[cfg_attr(not(hax), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Biquad64 {
    pub a: i64, // 1
    pub b: i64, // φ
    pub c: i64, // √2
    pub d: i64, // φ√2
}

/// Safe input envelope (|lane| <= 2^28) guaranteeing zero i64 overflow in 9-mul Karatsuba
/// and zero overflow in multiplier-free R_core = 13 + 21φ scaling.
pub const SAFE_LANE_BOUND: i64 = 1i64 << 28;

#[inline]
pub const fn within_bound(x: Biquad64, limit: i64) -> bool {
    x.a >= -limit && x.a <= limit
        && x.b >= -limit && x.b <= limit
        && x.c >= -limit && x.c <= limit
        && x.d >= -limit && x.d <= limit
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(within_bound(x, SAFE_LANE_BOUND) && within_bound(y, SAFE_LANE_BOUND)))]
pub const fn biquad_mul_karatsuba(x: Biquad64, y: Biquad64) -> Biquad64 {
    const fn zphi(u0: i64, u1: i64, v0: i64, v1: i64) -> (i64, i64) {
        let p0 = u0 * v0;
        let p1 = u1 * v1;
        let p2 = (u0 + u1) * (v0 + v1);
        (p0 + p1, p2 - p0)
    }
    let (m1_0, m1_1) = zphi(x.a, x.b, y.a, y.b);
    let (m2_0, m2_1) = zphi(x.c, x.d, y.c, y.d);
    let (m3_0, m3_1) = zphi(x.a + x.c, x.b + x.d, y.a + y.c, y.b + y.d);
    Biquad64 {
        a: m1_0 + (m2_0 << 1),
        b: m1_1 + (m2_1 << 1),
        c: m3_0 - m1_0 - m2_0,
        d: m3_1 - m1_1 - m2_1,
    }
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(within_bound(x, SAFE_LANE_BOUND)))]
pub const fn scale_r_core(x: Biquad64) -> Biquad64 {
    // Exact multiplication by R_core = 13 + 21φ (matches phi8_galois_unit.sv)
    Biquad64 {
        a: 13 * x.a + 21 * x.b,
        b: 21 * x.a + 34 * x.b,
        c: 13 * x.c + 21 * x.d,
        d: 21 * x.c + 34 * x.d,
    }
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(within_bound(x, SAFE_LANE_BOUND * 64)))]
pub const fn scale_r_core_inv(x: Biquad64) -> Biquad64 {
    // Exact multiplication by R_core^-1 = 34 - 21φ
    Biquad64 {
        a: 34 * x.a - 21 * x.b,
        b: -21 * x.a + 13 * x.b,
        c: 34 * x.c - 21 * x.d,
        d: -21 * x.c + 13 * x.d,
    }
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(within_bound(x, SAFE_LANE_BOUND)))]
#[cfg_attr(feature = "hax-proof", hax_lib::ensures(|res| res == x))]
pub const fn r_core_round_trip(x: Biquad64) -> Biquad64 {
    scale_r_core_inv(scale_r_core(x))
}

#[cfg_attr(feature = "hax-proof", hax_lib::ensures(|code| code < 4_879_681u32))]
pub const fn pack_mod47(x: Biquad64) -> u32 {
    let a = x.a.rem_euclid(47) as u32;
    let b = x.b.rem_euclid(47) as u32;
    let c = x.c.rem_euclid(47) as u32;
    let d = x.d.rem_euclid(47) as u32;
    (((a * 47 + b) * 47 + c) * 47) + d
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(code < 4_879_681u32))]
#[cfg_attr(feature = "hax-proof", hax_lib::ensures(|lanes| lanes[0] < 47 && lanes[1] < 47 && lanes[2] < 47 && lanes[3] < 47))]
pub const fn unpack_mod47(code: u32) -> [u8; 4] {
    let d = (code % 47) as u8;
    let t1 = code / 47;
    let c = (t1 % 47) as u8;
    let t2 = t1 / 47;
    let b = (t2 % 47) as u8;
    let a = (t2 / 47) as u8;
    [a, b, c, d]
}

#[cfg_attr(feature = "hax-proof", hax_lib::requires(
    psl7 < 168 && psl13 < 1092 && mod47 < 4_879_681 && torsion42 < 42
))]
pub const fn pack_stage5_word(
    psl7: u8,
    psl13: u16,
    mod47: u32,
    torsion42: u8,
    meta: u16,
) -> u64 {
    ((psl7 as u64) << 56)
        | ((psl13 as u64) << 45)
        | ((mod47 as u64) << 22)
        | ((torsion42 as u64) << 16)
        | (meta as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_karatsuba_and_unimodular_round_trip() {
        let r_core = Biquad64 { a: 13, b: 21, c: 0, d: 0 };
        let r_inv = Biquad64 { a: 34, b: -21, c: 0, d: 0 };
        assert_eq!(
            biquad_mul_karatsuba(r_core, r_inv),
            Biquad64 { a: 1, b: 0, c: 0, d: 0 }
        );
        let sample = Biquad64 { a: -713, b: 421, c: 99, d: -55 };
        assert_eq!(r_core_round_trip(sample), sample);
    }

    #[test]
    fn verify_mod47_and_stage5_packing() {
        let sample = Biquad64 { a: 13, b: 21, c: -6, d: 9 };
        let code = pack_mod47(sample);
        assert_eq!(unpack_mod47(code), [13, 21, 41, 9]);
        let word = pack_stage5_word(167, 1091, code, 41, 0x3A60);
        assert_eq!((word >> 56) as u8, 167);
        assert_eq!(((word >> 45) & 0x7FF) as u16, 1091);
        assert_eq!(((word >> 22) & 0x7F_FFFF) as u32, code);
        assert_eq!(((word >> 16) & 0x3F) as u8, 41);
    }
}
