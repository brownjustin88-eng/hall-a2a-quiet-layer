// Sovereign Shtuka v0.7.0 — Real Verus SMT Formal Proofs Directly Over Rust Datapath!
// Proves with Z3 SMT (zero sorry, zero assume, zero floats):
//   1. Exact 9-multiplication nested Karatsuba equivalence to 16-mul Z[phi, sqrt(2)] definition
//      AND strict i64 overflow-freedom for ALL |lane| <= 2^28.
//   2. Unimodular unit invertibility: r_core_round_trip(x) == x (R_core = 13+21phi, R_core^-1 = 34-21phi)
//      AND biquad_mul_karatsuba(R_core, R_core^-1) == 1.
//   3. Exact F_47^4 pack_mod47 / unpack_mod47 bijectivity (both directions!) and strict < 47^4 bound.
//   4. Exact algebraic correctness & zero-overflow safety of project_torsion_to_ztau_verified
//      in Z[tau] / (tau^3 - tau^2 - tau - 1).

use vstd::prelude::*;

verus! {

pub const SAFE_LANE_BOUND: i64 = 268_435_456; // 2^28
pub const MOD47_TOTAL: u32 = 4_879_681;       // 47^4

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Biquad64 {
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub d: i64,
}

pub open spec fn spec_within(x: Biquad64, limit: int) -> bool {
    -limit <= x.a && x.a <= limit &&
    -limit <= x.b && x.b <= limit &&
    -limit <= x.c && x.c <= limit &&
    -limit <= x.d && x.d <= limit
}

// Mathematical specification of exact Z[phi, sqrt(2)] multiplication in unbounded `int`
pub open spec fn spec_mul_a(x: Biquad64, y: Biquad64) -> int {
    x.a * y.a + x.b * y.b + 2 * (x.c * y.c + x.d * y.d)
}
pub open spec fn spec_mul_b(x: Biquad64, y: Biquad64) -> int {
    x.a * y.b + x.b * y.a + x.b * y.b + 2 * (x.c * y.d + x.d * y.c + x.d * y.d)
}
pub open spec fn spec_mul_c(x: Biquad64, y: Biquad64) -> int {
    x.a * y.c + x.c * y.a + x.b * y.d + x.d * y.b
}
pub open spec fn spec_mul_d(x: Biquad64, y: Biquad64) -> int {
    x.a * y.d + x.d * y.a + x.b * y.c + x.c * y.b + x.b * y.d + x.d * y.b
}

// Reusable nonlinear product bound lemma: |a| <= M, |b| <= N => |a*b| <= M*N
proof fn lemma_mul_bound(a: int, b: int, m: int, n: int)
    requires
        m >= 0 && n >= 0,
        -m <= a && a <= m,
        -n <= b && b <= n,
    ensures
        -(m * n) <= a * b && a * b <= m * n,
{
    assert(-(m * n) <= a * b && a * b <= m * n) by(nonlinear_arith)
        requires m >= 0, n >= 0, -m <= a, a <= m, -n <= b, b <= n;
}

// Helper: exact 3-mul Karatsuba in Z[phi] with verified overflow-freedom for |u|, |v| <= 2^29
fn zphi_mul(u0: i64, u1: i64, v0: i64, v1: i64) -> (res: (i64, i64))
    requires
        -536_870_912 <= u0 && u0 <= 536_870_912,
        -536_870_912 <= u1 && u1 <= 536_870_912,
        -536_870_912 <= v0 && v0 <= 536_870_912,
        -536_870_912 <= v1 && v1 <= 536_870_912,
    ensures
        res.0 as int == u0 * v0 + u1 * v1,
        res.1 as int == u0 * v1 + u1 * v0 + u1 * v1,
        -576_460_752_303_423_488 <= res.0 && res.0 <= 576_460_752_303_423_488, // 2 * 2^58
        -864_691_128_455_135_232 <= res.1 && res.1 <= 864_691_128_455_135_232, // 3 * 2^58
{
    proof {
        lemma_mul_bound(u0 as int, v0 as int, 536_870_912, 536_870_912);
        lemma_mul_bound(u1 as int, v1 as int, 536_870_912, 536_870_912);
        lemma_mul_bound(u0 as int, v1 as int, 536_870_912, 536_870_912);
        lemma_mul_bound(u1 as int, v0 as int, 536_870_912, 536_870_912);
    }
    let p0: i64 = u0 * v0;
    let p1: i64 = u1 * v1;
    let u01: i64 = u0 + u1;
    let v01: i64 = v0 + v1;
    proof {
        lemma_mul_bound(u01 as int, v01 as int, 1_073_741_824, 1_073_741_824);
    }
    let p2: i64 = u01 * v01;
    assert(p2 as int == u0 * v0 + u0 * v1 + u1 * v0 + u1 * v1) by(nonlinear_arith)
        requires
            u01 as int == u0 + u1,
            v01 as int == v0 + v1,
            p2 as int == u01 * v01;
    let r0: i64 = p0 + p1;
    let r1: i64 = p2 - p0;
    (r0, r1)
}

// Reusable 4-variable distributive FOIL lemma (instant Z3 proof, avoids 8-var nlsat blowup!)
proof fn lemma_foil(a: int, b: int, c: int, d: int)
    ensures (a + b) * (c + d) == a * c + a * d + b * c + b * d,
{
    assert((a + b) * (c + d) == a * c + a * d + b * c + b * d) by(nonlinear_arith);
}

// 1. Exact 9-mul nested Karatsuba over Z[phi, sqrt(2)] — proven overflow-free & exact!
pub fn biquad_mul_karatsuba(x: Biquad64, y: Biquad64) -> (z: Biquad64)
    requires
        spec_within(x, SAFE_LANE_BOUND as int),
        spec_within(y, SAFE_LANE_BOUND as int),
    ensures
        z.a as int == spec_mul_a(x, y),
        z.b as int == spec_mul_b(x, y),
        z.c as int == spec_mul_c(x, y),
        z.d as int == spec_mul_d(x, y),
{
    let (m1_0, m1_1) = zphi_mul(x.a, x.b, y.a, y.b);
    let (m2_0, m2_1) = zphi_mul(x.c, x.d, y.c, y.d);
    let xac: i64 = x.a + x.c;
    let xbd: i64 = x.b + x.d;
    let yac: i64 = y.a + y.c;
    let ybd: i64 = y.b + y.d;
    let (m3_0, m3_1) = zphi_mul(xac, xbd, yac, ybd);

    proof {
        lemma_foil(x.a as int, x.c as int, y.a as int, y.c as int);
        lemma_foil(x.b as int, x.d as int, y.b as int, y.d as int);
        lemma_foil(x.a as int, x.c as int, y.b as int, y.d as int);
        lemma_foil(x.b as int, x.d as int, y.a as int, y.c as int);
    }

    let za: i64 = m1_0 + 2 * m2_0;
    let zb: i64 = m1_1 + 2 * m2_1;
    let zc: i64 = m3_0 - m1_0 - m2_0;
    let zd: i64 = m3_1 - m1_1 - m2_1;
    Biquad64 { a: za, b: zb, c: zc, d: zd }
}

// 2. Unimodular R_core = 13 + 21*phi & R_core^-1 = 34 - 21*phi exact round-trip!
pub fn scale_r_core(x: Biquad64) -> (z: Biquad64)
    requires spec_within(x, SAFE_LANE_BOUND as int),
    ensures
        z.a as int == 13 * x.a + 21 * x.b,
        z.b as int == 21 * x.a + 34 * x.b,
        z.c as int == 13 * x.c + 21 * x.d,
        z.d as int == 21 * x.c + 34 * x.d,
        spec_within(z, (SAFE_LANE_BOUND as int) * 64),
{
    Biquad64 {
        a: 13 * x.a + 21 * x.b,
        b: 21 * x.a + 34 * x.b,
        c: 13 * x.c + 21 * x.d,
        d: 21 * x.c + 34 * x.d,
    }
}

pub fn scale_r_core_inv(x: Biquad64) -> (z: Biquad64)
    requires spec_within(x, (SAFE_LANE_BOUND as int) * 64),
    ensures
        z.a as int == 34 * x.a - 21 * x.b,
        z.b as int == -21 * x.a + 13 * x.b,
        z.c as int == 34 * x.c - 21 * x.d,
        z.d as int == -21 * x.c + 13 * x.d,
{
    Biquad64 {
        a: 34 * x.a - 21 * x.b,
        b: -21 * x.a + 13 * x.b,
        c: 34 * x.c - 21 * x.d,
        d: -21 * x.c + 13 * x.d,
    }
}

pub fn r_core_round_trip(x: Biquad64) -> (z: Biquad64)
    requires spec_within(x, SAFE_LANE_BOUND as int),
    ensures z == x,
{
    let y = scale_r_core(x);
    scale_r_core_inv(y)
}

pub fn verify_r_core_unit_product() -> (prod: Biquad64)
    ensures prod.a == 1 && prod.b == 0 && prod.c == 0 && prod.d == 0,
{
    let r_core = Biquad64 { a: 13, b: 21, c: 0, d: 0 };
    let r_inv = Biquad64 { a: 34, b: -21, c: 0, d: 0 };
    biquad_mul_karatsuba(r_core, r_inv)
}

// 3. Exact F_47^4 Bijectivity: pack_mod47_lanes <-> unpack_mod47!
pub fn pack_mod47_lanes(a: u8, b: u8, c: u8, d: u8) -> (code: u32)
    requires a < 47 && b < 47 && c < 47 && d < 47,
    ensures
        code < MOD47_TOTAL,
        code as int == (((a as int * 47 + b as int) * 47 + c as int) * 47) + d as int,
{
    let au = a as u32;
    let bu = b as u32;
    let cu = c as u32;
    let du = d as u32;
    (((au * 47 + bu) * 47 + cu) * 47) + du
}

pub fn unpack_mod47(code: u32) -> (lanes: (u8, u8, u8, u8))
    requires code < MOD47_TOTAL,
    ensures
        lanes.0 < 47 && lanes.1 < 47 && lanes.2 < 47 && lanes.3 < 47,
        (((lanes.0 as int * 47 + lanes.1 as int) * 47 + lanes.2 as int) * 47) + lanes.3 as int == code as int,
{
    let d = (code % 47) as u8;
    let t1 = code / 47;
    let c = (t1 % 47) as u8;
    let t2 = t1 / 47;
    let b = (t2 % 47) as u8;
    let a = (t2 / 47) as u8;
    (a, b, c, d)
}

pub fn verify_mod47_bijection_left(a: u8, b: u8, c: u8, d: u8)
    requires a < 47 && b < 47 && c < 47 && d < 47,
{
    let code = pack_mod47_lanes(a, b, c, d);
    let (a2, b2, c2, d2) = unpack_mod47(code);
    assert(a2 == a && b2 == b && c2 == c && d2 == d);
}

pub fn verify_mod47_bijection_right(code: u32)
    requires code < MOD47_TOTAL,
{
    let (a, b, c, d) = unpack_mod47(code);
    let code2 = pack_mod47_lanes(a, b, c, d);
    assert(code2 == code);
}

// 4. Exact Z[tau] / (tau^3 - tau^2 - tau - 1) Torsion Kernel Verification & Overflow-Freedom!
pub open spec fn spec_ztau_mul_k_c0(u0: int, u1: int, u2: int) -> int {
    // (1 + 2*tau - tau^2)*(u0 + u1*tau + u2*tau^2) mod (tau^3 - tau^2 - tau - 1)
    let d0 = u0;
    let d3 = 2 * u2 - u1;
    let d4 = -u2;
    d0 + d3 + d4
}
pub open spec fn spec_ztau_mul_k_c1(u0: int, u1: int, u2: int) -> int {
    let d1 = u1 + 2 * u0;
    let d3 = 2 * u2 - u1;
    let d4 = -u2;
    d1 + d3 + 2 * d4
}
pub open spec fn spec_ztau_mul_k_c2(u0: int, u1: int, u2: int) -> int {
    let d2 = u2 + 2 * u1 - u0;
    let d3 = 2 * u2 - u1;
    let d4 = -u2;
    d2 + d3 + 2 * d4
}

pub fn project_torsion_axis_ztau_verified(t: i64, u0: i64, u1: i64, u2: i64) -> (res: (i64, i64, i64))
    requires
        -1_000_000 <= t && t <= 1_000_000,
        -1_000_000 <= u0 && u0 <= 1_000_000,
        -1_000_000 <= u1 && u1 <= 1_000_000,
        -1_000_000 <= u2 && u2 <= 1_000_000,
    ensures
        res.0 as int == t as int * spec_ztau_mul_k_c0(u0 as int, u1 as int, u2 as int),
        res.1 as int == t as int * spec_ztau_mul_k_c1(u0 as int, u1 as int, u2 as int),
        res.2 as int == t as int * spec_ztau_mul_k_c2(u0 as int, u1 as int, u2 as int),
{
    let c0: i64 = u0 - u1 + u2;
    let c1: i64 = 2 * u0;
    let c2: i64 = -u0 + u1 + u2;
    proof {
        lemma_mul_bound(t as int, c0 as int, 1_000_000, 3_000_000);
        lemma_mul_bound(t as int, c1 as int, 1_000_000, 3_000_000);
        lemma_mul_bound(t as int, c2 as int, 1_000_000, 3_000_000);
    }
    assert(c0 as int == spec_ztau_mul_k_c0(u0 as int, u1 as int, u2 as int));
    assert(c1 as int == spec_ztau_mul_k_c1(u0 as int, u1 as int, u2 as int));
    assert(c2 as int == spec_ztau_mul_k_c2(u0 as int, u1 as int, u2 as int));
    (t * c0, t * c1, t * c2)
}

fn main() {}

} // verus!
