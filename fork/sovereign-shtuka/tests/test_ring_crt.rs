//! Comprehensive tests for Meridian's ring.rs and split_crt4.rs
//! Exercises: BiquadRing arithmetic, Galois group, norms, CRT 4-lane engine,
//! matrix multiplication cross-verification, and matrix power.

use sovereign_shtuka::ring::*;
use sovereign_shtuka::split_crt4::*;
use num_bigint::BigInt as Z;

// === Ring Arithmetic Tests ===

#[test]
fn test_phi_squared_eq_phi_plus_one() {
    let phi = R::phi_unit();
    let phi_sq = phi.mul(&phi);
    let phi_plus_one = phi.add(&R::one());
    assert_eq!(phi_sq, phi_plus_one, "phi^2 must equal phi + 1");
}

#[test]
fn test_sqrt2_squared_eq_two() {
    let s2 = R::sqrt2();
    let s2_sq = s2.mul(&s2);
    assert_eq!(s2_sq, R::k(2), "sqrt(2)^2 must equal 2");
}

#[test]
fn test_sqrt5_squared_eq_five() {
    let s5 = R::sqrt5();
    let s5_sq = s5.mul(&s5);
    assert_eq!(s5_sq, R::k(5), "sqrt(5)^2 must equal 5");
}

#[test]
fn test_core_is_phi8() {
    let phi = R::phi_unit();
    let mut acc = R::one();
    for _ in 0..8 {
        acc = acc.mul(&phi);
    }
    assert_eq!(acc, R::core(), "phi^8 must equal 13 + 21*phi");
    assert_eq!(R::core(), R::new(13, 21, 0, 0));
}

#[test]
fn test_core_times_core_inv_eq_one() {
    let prod = R::core().mul(&R::core_inv());
    assert_eq!(prod, R::one(), "R_core * R_core_inv must be identity");
}

#[test]
fn test_core_norm_is_one() {
    let n = R::core().norm_q();
    assert_eq!(n, Z::from(1), "Norm(phi^8) must be +1 (unimodular)");
}

#[test]
fn test_karatsuba_matches_schoolbook() {
    let cases = [
        (R::new(3, 7, -2, 5), R::new(-1, 4, 6, -3)),
        (R::core(), R::core_inv()),
        (R::new(100, -50, 30, -20), R::new(-7, 13, -11, 17)),
        (R::sqrt2(), R::phi_unit()),
        (R::q_off(), R::core()),
    ];
    for (a, b) in &cases {
        let k = a.mul(b);
        let s = a.mul_schoolbook(b);
        assert_eq!(k, s, "Karatsuba != Schoolbook for {:?} * {:?}", a, b);
    }
}

#[test]
fn test_mul_commutative_on_basis() {
    let elems = [R::one(), R::phi_unit(), R::sqrt2(), R::new(0, 0, 0, 1)];
    for a in &elems {
        for b in &elems {
            assert_eq!(a.mul(b), b.mul(a), "multiplication must commute");
        }
    }
}

#[test]
fn test_mul_associative() {
    let a = R::new(2, 3, -1, 4);
    let b = R::new(-5, 1, 7, -2);
    let c = R::new(0, 6, -3, 1);
    let ab_c = a.mul(&b).mul(&c);
    let a_bc = a.mul(&b.mul(&c));
    assert_eq!(ab_c, a_bc, "multiplication must be associative");
}

#[test]
fn test_mul_distributes_over_add() {
    let a = R::new(1, 2, 3, 4);
    let b = R::new(5, -1, 0, 2);
    let c = R::new(-3, 7, 1, -5);
    let lhs = a.mul(&b.add(&c));
    let rhs = a.mul(&b).add(&a.mul(&c));
    assert_eq!(lhs, rhs, "multiplication must distribute over addition");
}

// === Galois Group Tests ===

#[test]
fn test_galois_klein_four() {
    let x = R::new(3, 5, 7, 11);
    let id = x.clone();
    let sp = x.sigma_phi();
    let ss = x.sigma_s2();
    let full = x.sigma();
    assert_eq!(sp.sigma_phi(), id, "sigma_phi^2 = id");
    assert_eq!(ss.sigma_s2(), id, "sigma_s2^2 = id");
    assert_eq!(sp.sigma_s2(), full, "sigma_phi o sigma_s2 = sigma");
    assert_eq!(ss.sigma_phi(), full, "sigma_s2 o sigma_phi = sigma");
    assert_eq!(full.sigma(), id, "sigma^2 = id");
}

#[test]
fn test_galois_are_ring_homomorphisms() {
    let a = R::new(2, -3, 5, 7);
    let b = R::new(-1, 4, -6, 2);
    assert_eq!(a.mul(&b).sigma_phi(), a.sigma_phi().mul(&b.sigma_phi()));
    assert_eq!(a.mul(&b).sigma_s2(), a.sigma_s2().mul(&b.sigma_s2()));
    assert_eq!(a.mul(&b).sigma(), a.sigma().mul(&b.sigma()));
    assert_eq!(a.add(&b).sigma_phi(), a.sigma_phi().add(&b.sigma_phi()));
}

#[test]
fn test_norm_multiplicative() {
    let a = R::new(1, 2, 3, 4);
    let b = R::new(5, -1, 0, 2);
    let na = a.norm_q();
    let nb = b.norm_q();
    let nab = a.mul(&b).norm_q();
    assert_eq!(nab, &na * &nb, "norm must be multiplicative");
}

// === Sign and Comparison Tests ===

#[test]
fn test_sign_basic() {
    assert_eq!(R::one().sign_real_exact(), 1);
    assert_eq!(R::one().neg().sign_real_exact(), -1);
    assert_eq!(R::zero().sign_real_exact(), 0);
    assert_eq!(R::phi_unit().sign_real_exact(), 1);
    assert_eq!(R::sqrt2().sign_real_exact(), 1);
    assert_eq!(R::core().sign_real_exact(), 1);
}

#[test]
fn test_cmp_real_exact() {
    assert_eq!(R::core().cmp_real_exact(&R::k(46)), std::cmp::Ordering::Greater);
    assert_eq!(R::core().cmp_real_exact(&R::k(47)), std::cmp::Ordering::Less);
}

// === Trace Form Tests ===

#[test]
fn test_trace_form_positive_definite() {
    let cases = [
        R::one(), R::phi_unit(), R::sqrt2(), R::new(0, 0, 0, 1),
        R::new(1, 1, 1, 1), R::core(),
    ];
    for x in &cases {
        assert!(x.trace_form_q() > Z::from(0), "trace form must be > 0 for nonzero {:?}", x);
    }
    assert_eq!(R::zero().trace_form_q(), Z::from(0));
}

#[test]
fn test_trace_form_values() {
    assert_eq!(R::one().trace_form_q(), Z::from(4));
    let core_tf = R::core().trace_form_q();
    assert_eq!(core_tf, Z::from(47 * 47 + 5 * 21 * 21));
}

// === Exact Inverse Tests ===

#[test]
fn test_exact_rational_inv() {
    let x = R::new(3, 1, 2, -1);
    let (adj, det) = x.exact_rational_inv();
    let prod = x.mul(&adj);
    for i in 0..4 {
        assert_eq!(prod.0[i], if i == 0 { det.clone() } else { Z::from(0) });
    }
}

// === Serialization Round-Trip ===

#[test]
fn test_serialize_roundtrip() {
    let values = [R::zero(), R::one(), R::core(), R::new(-100, 50, -30, 20)];
    for x in &values {
        let mut buf = Vec::new();
        x.write_bytes(&mut buf);
        let mut slice: &[u8] = &buf;
        let recovered = R::read_bytes(&mut slice).unwrap();
        assert_eq!(*x, recovered);
        assert!(slice.is_empty());
    }
}

// === Fiber Tests ===

#[test]
fn test_fiber_energy_positive() {
    let f = [R::new(1, 0, 0, 0), R::new(0, 1, 0, 0), R::new(0, 0, 1, 0), R::new(0, 0, 0, 1)];
    assert!(fiber_energy_q(&f) > Z::from(0));
    assert_eq!(fiber_energy_q(&fiber_zero()), Z::from(0));
}

// === A02 Overflow Recovery ===

#[test]
fn test_a02_overflow_recovery() {
    let (overflow_exp, exact6) = verify_a02_exp6_overflow_recovery();
    assert_eq!(overflow_exp, 6, "i64 overflow should occur at exponent 6");
    assert_eq!(exact6.norm_q(), Z::from(1));
}

// === SHA-256 ===

#[test]
fn test_sha256_empty() {
    let h = sha256(b"");
    assert_eq!(
        hex32(&h),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn test_sha256_abc() {
    let h = sha256(b"abc");
    assert_eq!(
        hex32(&h),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

// === Pack Mod 47 ===

#[test]
fn test_pack_mod47() {
    let zero_pack = R::zero().pack_mod47();
    assert_eq!(zero_pack, 0);
    let one_pack = R::one().pack_mod47();
    assert_eq!(one_pack, ((1u32 * 47) * 47) * 47);
    assert!(R::core().pack_mod47() < (1 << 23));
}

// === FactoredR ===

#[test]
fn test_factored_r_materialize() {
    let f = FactoredR::new(R::one(), 1);
    assert_eq!(f.materialize(), R::core());
    let f_neg = FactoredR::new(R::one(), -1);
    assert_eq!(f_neg.materialize(), R::core_inv());
    let f2 = FactoredR::new(R::one(), 2);
    assert_eq!(f2.materialize(), R::core().mul(&R::core()));
}

// === CRT 4-Lane Tests ===

#[test]
fn test_split_lane_roundtrip() {
    for &(p, r5, r2) in &SPLIT_PRIMES {
        let sl = SplitLane::new(p, r5, r2);
        let test_vals = [R::zero(), R::one(), R::core(), R::new(42, -17, 3, 100)];
        for x in &test_vals {
            let lanes = sl.to_lanes(x);
            let back = sl.from_lanes(lanes);
            let expected = x.mod_p(p as i64);
            for i in 0..4 {
                assert_eq!(back[i], expected[i] as u64,
                    "CRT roundtrip failed for prime {} coord {}", p, i);
            }
        }
    }
}

#[test]
fn test_split_lane_mul_homomorphism() {
    let a = R::new(7, -3, 5, 2);
    let b = R::new(-2, 11, -4, 6);
    let ab = a.mul(&b);
    for &(p, r5, r2) in &SPLIT_PRIMES {
        let sl = SplitLane::new(p, r5, r2);
        let la = sl.to_lanes(&a);
        let lb = sl.to_lanes(&b);
        let lab_direct: [u64; 4] = std::array::from_fn(|i| sl.mul_scalar(la[i], lb[i]));
        let lab_ring = sl.to_lanes(&ab);
        assert_eq!(lab_direct, lab_ring, "Lane multiply must match ring multiply mod {}", p);
    }
}

#[test]
fn test_mat4_mul_crt_vs_schoolbook() {
    let a: [Fiber; 4] = [
        [R::new(1, 2, 0, 0), R::new(0, 1, 1, 0), R::new(3, 0, 0, 1), R::new(-1, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, -1, 0, 0), R::new(2, 0, 1, 0)],
        [R::new(0, 1, 0, 0), R::new(0, 0, 1, 0), R::new(1, 1, 0, 0), R::new(0, 0, 0, 1)],
        [R::new(-2, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, -1, 0, 0)],
    ];
    let b: [Fiber; 4] = [
        [R::new(2, 0, 0, 0), R::new(0, 0, 1, 0), R::new(1, 0, 0, 0), R::new(0, 1, 0, 0)],
        [R::new(0, 1, 0, 0), R::new(3, 0, 0, 0), R::new(0, 0, 0, 1), R::new(-1, 0, 0, 0)],
        [R::new(1, 0, 0, 0), R::new(0, -2, 0, 0), R::new(0, 0, 1, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(1, 1, 0, 0), R::new(-1, 0, 0, 0), R::new(2, 0, 0, 0)],
    ];

    let crt_result = mat4_mul_split_crt(&a, &b);
    let ref_result = mat4_mul_schoolbook(&a, &b);
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(crt_result[c][r], ref_result[c][r],
                "CRT 4-lane product mismatch at ({},{})", c, r);
        }
    }
}

#[test]
fn test_mat4_pow_crt_identity() {
    let id: [Fiber; 4] = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    let pow0 = mat4_pow_split_crt(&id, 0);
    for c in 0..4 {
        for r in 0..4 {
            let expected = if c == r { R::one() } else { R::zero() };
            assert_eq!(pow0[c][r], expected, "I^0 must be I at ({},{})", c, r);
        }
    }
}

#[test]
fn test_mat4_pow_crt_vs_repeated_schoolbook() {
    let m: [Fiber; 4] = [
        [R::new(1, 1, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(1, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, 0, 0, 0)],
    ];
    let pow_crt = mat4_pow_split_crt(&m, 8);
    let mut pow_ref = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for _ in 0..8 {
        pow_ref = mat4_mul_schoolbook(&pow_ref, &m);
    }
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(pow_crt[c][r], pow_ref[c][r], "CRT M^8 mismatch at ({},{})", c, r);
        }
    }
}

#[test]
fn test_omega_fwd_determinant() {
    let det = R::core().mul(&R::core_inv()).sub(&R::q_off().mul(&R::q_off()));
    let phi = R::phi_unit();
    let phi3 = phi.mul(&phi).mul(&phi);
    let det_times_phi3 = det.mul(&phi3);
    assert_eq!(det_times_phi3, R::one(), "det(Omega_fwd) * phi^3 must equal 1");
}
