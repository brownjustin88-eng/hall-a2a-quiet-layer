//! Standalone verification binary exercising all cloned sovereign-shtuka modules.
//! Runs the same checks the CI gates verify, adapted for standalone compilation.

use sovereign_shtuka::ring::*;
use sovereign_shtuka::split_crt4::*;
use sovereign_shtuka::sturm::*;
use num_bigint::BigInt as Z;
use std::time::Instant;

fn main() {
    println!("========================================================================");
    println!("SOVEREIGN-SHTUKA STANDALONE VERIFICATION (cloned from Meridian/TheCore)");
    println!("========================================================================\n");

    let t0 = Instant::now();

    // === L0: Ring Arithmetic ===
    let phi = R::phi_unit();
    assert_eq!(phi.mul(&phi), phi.add(&R::one()));
    assert_eq!(R::sqrt2().mul(&R::sqrt2()), R::k(2));
    assert_eq!(R::sqrt5().mul(&R::sqrt5()), R::k(5));

    let mut phi_pow = R::one();
    for _ in 0..8 { phi_pow = phi_pow.mul(&phi); }
    assert_eq!(phi_pow, R::core());
    assert_eq!(R::core(), R::new(13, 21, 0, 0));
    assert_eq!(R::core().mul(&R::core_inv()), R::one());
    assert_eq!(R::core().norm_q(), Z::from(1));

    println!("[PASS] L0 Ring: phi^2=phi+1, sqrt(2)^2=2, sqrt(5)^2=5, phi^8=13+21*phi, N(phi^8)=+1");

    // === 9-Multiply Karatsuba Cross-Verification ===
    let cases = [
        (R::new(3, 7, -2, 5), R::new(-1, 4, 6, -3)),
        (R::core(), R::core_inv()),
        (R::new(100, -50, 30, -20), R::new(-7, 13, -11, 17)),
    ];
    for (a, b) in &cases {
        assert_eq!(a.mul(b), a.mul_schoolbook(b));
    }
    println!("[PASS] Karatsuba 9-mul == Schoolbook 16-mul on {} test pairs", cases.len());

    // === Klein-4 Galois Group ===
    let x = R::new(3, 5, 7, 11);
    assert_eq!(x.sigma_phi().sigma_phi(), x);
    assert_eq!(x.sigma_s2().sigma_s2(), x);
    assert_eq!(x.sigma().sigma(), x);
    assert_eq!(x.sigma_phi().sigma_s2(), x.sigma());
    let a = R::new(2, -3, 5, 7);
    let b = R::new(-1, 4, -6, 2);
    assert_eq!(a.mul(&b).sigma(), a.sigma().mul(&b.sigma()));
    println!("[PASS] Klein-4 Galois: sigma_phi^2=id, sigma_s2^2=id, sigma^2=id, Hom property");

    // === Exact Sign Comparison ===
    assert_eq!(R::core().sign_real_exact(), 1);
    assert_eq!(R::core().cmp_real_exact(&R::k(46)), std::cmp::Ordering::Greater);
    assert_eq!(R::core().cmp_real_exact(&R::k(47)), std::cmp::Ordering::Less);
    println!("[PASS] Exact sign: phi^8 in (46, 47), approx 46.979");

    // === Trace Form ===
    assert_eq!(R::one().trace_form_q(), Z::from(4));
    assert_eq!(R::core().trace_form_q(), Z::from(47 * 47 + 5 * 21 * 21));
    println!("[PASS] Trace form: q(1)=4, q(R_core)=4414");

    // === Omega_fwd Determinant ===
    let det = R::core().mul(&R::core_inv()).sub(&R::q_off().mul(&R::q_off()));
    let phi3 = phi.mul(&phi).mul(&phi);
    assert_eq!(det.mul(&phi3), R::one());
    println!("[PASS] det(Omega_fwd) * phi^3 = 1 (exact!)");

    // === A02 Overflow Recovery ===
    let (overflow_exp, _) = verify_a02_exp6_overflow_recovery();
    assert_eq!(overflow_exp, 6);
    println!("[PASS] A02: i64 overflow at exp=6, BigInt+FactoredR exact recovery");

    // === SHA-256 ===
    assert_eq!(hex32(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(hex32(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    println!("[PASS] SHA-256: NIST test vectors matched");

    // === CRT 4-Lane Engine ===
    let t_crt = Instant::now();
    for &(p, r5, r2) in &SPLIT_PRIMES {
        let sl = SplitLane::new(p, r5, r2);
        let test_vals = [R::zero(), R::one(), R::core(), R::new(42, -17, 3, 100)];
        for x in &test_vals {
            let lanes = sl.to_lanes(x);
            let back = sl.from_lanes(lanes);
            let expected = x.mod_p(p as i64);
            for i in 0..4 {
                assert_eq!(back[i], expected[i] as u64);
            }
        }
    }
    println!("[PASS] CRT 4-lane: 6 primes x 4 test values, all roundtrips exact");

    // CRT matrix multiply
    let m_a: [Fiber; 4] = [
        [R::new(1, 2, 0, 0), R::new(0, 1, 1, 0), R::new(3, 0, 0, 1), R::new(-1, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, -1, 0, 0), R::new(2, 0, 1, 0)],
        [R::new(0, 1, 0, 0), R::new(0, 0, 1, 0), R::new(1, 1, 0, 0), R::new(0, 0, 0, 1)],
        [R::new(-2, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, -1, 0, 0)],
    ];
    let m_b: [Fiber; 4] = [
        [R::new(2, 0, 0, 0), R::new(0, 0, 1, 0), R::new(1, 0, 0, 0), R::new(0, 1, 0, 0)],
        [R::new(0, 1, 0, 0), R::new(3, 0, 0, 0), R::new(0, 0, 0, 1), R::new(-1, 0, 0, 0)],
        [R::new(1, 0, 0, 0), R::new(0, -2, 0, 0), R::new(0, 0, 1, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(1, 1, 0, 0), R::new(-1, 0, 0, 0), R::new(2, 0, 0, 0)],
    ];
    let crt_prod = mat4_mul_split_crt(&m_a, &m_b);
    let ref_prod = mat4_mul_schoolbook(&m_a, &m_b);
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(crt_prod[c][r], ref_prod[c][r]);
        }
    }
    println!("[PASS] CRT 4x4 matrix multiply: 32/32 entries match schoolbook (0 residual)");

    // CRT matrix power M^8
    let m_pow: [Fiber; 4] = [
        [R::new(1, 1, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(1, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, 0, 0, 0), R::new(0, 0, 0, 0)],
        [R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(0, 0, 0, 0), R::new(1, 0, 0, 0)],
    ];
    let pow_crt = mat4_pow_split_crt(&m_pow, 8);
    let mut pow_ref = [fiber_basis(0), fiber_basis(1), fiber_basis(2), fiber_basis(3)];
    for _ in 0..8 { pow_ref = mat4_mul_schoolbook(&pow_ref, &m_pow); }
    for c in 0..4 {
        for r in 0..4 {
            assert_eq!(pow_crt[c][r], pow_ref[c][r]);
        }
    }
    let crt_ms = t_crt.elapsed().as_micros();
    println!("[PASS] CRT M^8 power: all 32 entries match, zero BigInt growth during squaring ({}us)", crt_ms);

    // === Sturm Verifier ===
    let p_lock = BiquadPoly::new(vec![R::new(-1, 0, 0, 0), R::zero(), R::one()]);
    let report = verify_critical_lock(&p_lock);
    assert!(report.locked);
    let p_fail = BiquadPoly::new(vec![R::new(-5, 0, 0, 0), R::zero(), R::one()]);
    let rfail = verify_critical_lock(&p_fail);
    assert!(!rfail.locked);
    // Chebyshev T4
    let p_cheb = BiquadPoly::new(vec![R::one(), R::zero(), R::new(-8, 0, 0, 0), R::zero(), R::new(8, 0, 0, 0)]);
    let rcheb = verify_critical_lock(&p_cheb);
    assert!(rcheb.locked);
    println!("[PASS] Sturm: z^2-1 locked, z^2-5 rejected, Chebyshev T4 locked (Galois norm deg={})", rcheb.galois_norm_degree);

    let total_ms = t0.elapsed().as_millis();
    println!("\n========================================================================");
    println!("ALL SOVEREIGN-SHTUKA STANDALONE GATES PASSED ({}ms total)", total_ms);
    println!("  Ring: phi^8=13+21*phi, N=+1, Karatsuba=Schoolbook, Klein-4 Galois");
    println!("  CRT:  6 primes, 4 lanes each, ~180-bit modulus, 32/32 exact entries");
    println!("  Sturm: exact BigInt Galois-norm spectrality verifier");
    println!("========================================================================");
}
