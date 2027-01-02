//! ISOLATED IEEE-754 f64 Reference Oracle (strictly inside `tests/`, NEVER compiled into `src/`!)
//! Measures the exact numerical drift between our zero-float Q30 transfer-matrix & trig solver
//! and standard double-precision `f64` physics across the 10..70 kHz acoustic band!

use cavity_emulator_zf::{
    build_words_21, eval_chain_t_q30, sincos_q30, L_PHI_UM, L_SHORT_UM, PHI_Q30, INV_PHI_Q30, Q30,
};

#[derive(Clone, Copy)]
struct CpxF64(f64, f64);

impl CpxF64 {
    fn add(self, o: Self) -> Self { Self(self.0 + o.0, self.1 + o.1) }
    fn mul(self, o: Self) -> Self { Self(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0) }
    fn norm2(self) -> f64 { self.0 * self.0 + self.1 * self.1 }
}

fn mat_mul_f64(a: [CpxF64; 4], b: [CpxF64; 4]) -> [CpxF64; 4] {
    [
        a[0].mul(b[0]).add(a[1].mul(b[2])),
        a[0].mul(b[1]).add(a[1].mul(b[3])),
        a[2].mul(b[0]).add(a[3].mul(b[2])),
        a[2].mul(b[1]).add(a[3].mul(b[3])),
    ]
}

fn eval_fib_f64(freq_hz: i64, fib: &[u8; 21]) -> f64 {
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let inv_phi = 1.0 / phi;
    let mut m = [CpxF64(1.0, 0.0), CpxF64(0.0, 0.0), CpxF64(0.0, 0.0), CpxF64(1.0, 0.0)];
    for &cell in fib {
        let (l_um, z, zi) = if cell == 1 { (L_PHI_UM as f64, phi, inv_phi) } else { (L_SHORT_UM as f64, 1.0, 1.0) };
        let theta = 2.0 * std::f64::consts::PI * (freq_hz as f64) * l_um / 343_000_000.0;
        let (s, c) = theta.sin_cos();
        let seg = [CpxF64(c, 0.0), CpxF64(0.0, z * s), CpxF64(0.0, zi * s), CpxF64(c, 0.0)];
        m = mat_mul_f64(seg, m);
    }
    let den = m[0].add(m[1]).add(m[2]).add(m[3]);
    (4.0 / den.norm2()).min(1.0)
}

#[test]
fn verify_zero_float_q30_vs_isolated_f64_oracle() {
    // 1. Check sincos_q30 accuracy over 1,000 angles in [-4*pi, +4*pi]
    let mut max_trig_err = 0.0_f64;
    for i in -500..=500 {
        let rad = (i as f64) * 0.025;
        let th_q30 = (rad * (Q30 as f64)).round() as i64;
        let (sq, cq) = sincos_q30(th_q30);
        let (sf, cf) = rad.sin_cos();
        let es = ((sq as f64) / (Q30 as f64) - sf).abs();
        let ec = ((cq as f64) / (Q30 as f64) - cf).abs();
        max_trig_err = max_trig_err.max(es).max(ec);
    }
    assert!(max_trig_err < 1e-7, "Q30 trig drift too high: {}", max_trig_err);

    // 2. Check full 21-cell Fibonacci transfer matrix transmission vs f64 across 240 frequencies!
    let (_ctrl, fib, _pell) = build_words_21();
    let mut max_t_err = 0.0_f64;
    for i in 0..240 {
        let f = 10_000 + i * 250;
        let t_q30 = eval_chain_t_q30(f, &fib, L_PHI_UM, L_SHORT_UM, PHI_Q30, INV_PHI_Q30, Q30, Q30);
        let t_zf = (t_q30 as f64) / (Q30 as f64);
        let t_ref = eval_fib_f64(f, &fib);
        let err = (t_zf - t_ref).abs();
        if err > max_t_err {
            max_t_err = err;
        }
    }
    println!("F64_ORACLE_DRIFT: max_trig_err={:.3e}, max_21cell_T_err={:.3e}", max_trig_err, max_t_err);
    assert!(max_t_err < 1e-4, "Q30 21-cell transfer matrix drift too high: {}", max_t_err);
}
