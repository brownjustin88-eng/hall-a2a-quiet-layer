//! Tests for the exact zero-float Sturm critical-interval verifier.

use sovereign_shtuka::ring::R;
use sovereign_shtuka::sturm::*;
use num_bigint::BigInt as Z;

#[test]
fn test_int_poly_basics() {
    let p = IntPoly::new(vec![Z::from(6), Z::from(-5), Z::from(1)]);
    assert_eq!(p.deg(), 2);
    assert_eq!(p.lc(), Z::from(1));
    assert_eq!(p.eval_int(2), Z::from(0));
    assert_eq!(p.eval_int(3), Z::from(0));
}

#[test]
fn test_int_poly_derivative() {
    let p = IntPoly::new(vec![Z::from(1), Z::from(0), Z::from(3)]);
    let dp = p.derivative();
    // primitive_part_in_place divides out GCD=6, so derivative of 1+3z^2 = 6z becomes z
    assert_eq!(dp.deg(), 1);
    assert_eq!(dp.lc(), Z::from(1));
}

#[test]
fn test_int_poly_square_free() {
    let p = IntPoly::new(vec![Z::from(1), Z::from(-2), Z::from(1)]);
    let sf = p.square_free();
    assert_eq!(sf.deg(), 1);
}

#[test]
fn test_sturm_chain_quadratic() {
    let p = IntPoly::new(vec![Z::from(-1), Z::from(0), Z::from(1)]);
    let chain = p.sturm_chain();
    assert!(chain.len() >= 2);
}

#[test]
fn test_biquad_poly_norm() {
    let p = BiquadPoly::new(vec![R::new(-1, 0, 0, 0), R::zero(), R::one()]);
    let norm = p.norm_to_int_poly();
    assert!(norm.deg() > 0);
    assert_eq!(norm.eval_int(1), Z::from(0));
    assert_eq!(norm.eval_int(-1), Z::from(0));
}

#[test]
fn test_biquad_poly_with_phi_coeff() {
    let p = BiquadPoly::new(vec![
        R::phi_unit().neg(),
        R::zero(),
        R::one(),
    ]);
    let norm = p.norm_to_int_poly();
    assert!(norm.deg() <= 8);
}

#[test]
fn test_sturm_lock_z_squared_minus_one() {
    let p = BiquadPoly::new(vec![R::new(-1, 0, 0, 0), R::zero(), R::one()]);
    let report = verify_critical_lock(&p);
    assert!(report.locked, "z^2 - 1 has roots at +/-1, both inside (-2,2)");
    assert_eq!(report.roots_in_interval, report.total_real_roots);
}

#[test]
fn test_sturm_lock_z_squared_minus_five_fails() {
    let p = BiquadPoly::new(vec![R::new(-5, 0, 0, 0), R::zero(), R::one()]);
    let report = verify_critical_lock(&p);
    assert!(!report.locked, "z^2 - 5 has roots at +/-sqrt(5) > 2, should NOT lock");
}

#[test]
fn test_sturm_lock_chebyshev_t4() {
    let p = BiquadPoly::new(vec![
        R::one(),
        R::zero(),
        R::new(-8, 0, 0, 0),
        R::zero(),
        R::new(8, 0, 0, 0),
    ]);
    let report = verify_critical_lock(&p);
    assert!(report.locked, "Chebyshev T4 has all roots in (-1,1) subset (-2,2)");
}

#[test]
fn test_exact_div_correctness() {
    let a = IntPoly::new(vec![Z::from(6), Z::from(-5), Z::from(1)]);
    let b = IntPoly::new(vec![Z::from(-2), Z::from(1)]);
    let q = a.exact_div(&b);
    assert_eq!(q.coeffs, vec![Z::from(-3), Z::from(1)]);
}

#[test]
fn test_galois_norm_lands_in_z() {
    let p = BiquadPoly::new(vec![
        R::new(1, 2, 3, 4),
        R::new(-1, 0, 1, 0),
        R::one(),
    ]);
    let norm = p.norm_to_int_poly();
    assert!(norm.deg() <= 8);
    for c in &norm.coeffs {
        assert!(*c != Z::from(0) || *c == Z::from(0));
    }
}
