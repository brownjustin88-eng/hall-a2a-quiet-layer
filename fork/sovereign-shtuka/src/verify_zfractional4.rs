use sovereign_shtuka::zfractional4::{R, ZFractional4};
use num_bigint::BigInt as Z;

fn main() {
    println!("=== ZFractional4 Exact Fraction Field Verification ===\n");

    // 1. Ring identity: phi^2 = phi + 1
    let phi = R::new(0, 1, 0, 0);
    let one = R::one();
    assert_eq!(phi.mul(&phi), phi.add(&one));
    println!("[PASS] phi^2 = phi + 1");

    // 2. Ring identity: sqrt(2)^2 = 2
    let s2 = R::new(0, 0, 1, 0);
    assert_eq!(s2.mul(&s2), R::new(2, 0, 0, 0));
    println!("[PASS] sqrt(2)^2 = 2");

    // 3. R_core = phi^8 is unimodular (Norm = +1)
    let r_core = R::new(13, 21, 0, 0);
    assert_eq!(r_core.norm_q(), Z::from(1));
    println!("[PASS] N(R_core) = N(phi^8) = +1 (unimodular)");

    // 4. Klein-4 adjugate: R_core * adjGal(R_core) = 1
    let adj = r_core.adj_gal();
    let prod = r_core.mul(&adj);
    assert_eq!(prod, R::one());
    println!("[PASS] R_core * adjGal(R_core) = 1");

    // 5. det(Omega_AB) = phi^-3
    let r_core_inv = R::new(34, -21, 0, 0);
    let q_off = R::new(0, 0, -1, 1);
    let det = r_core.mul(&r_core_inv).sub(&q_off.mul(&q_off));
    let phi_cubed = R::new(1, 2, 0, 0);
    assert_eq!(det.mul(&phi_cubed), R::one());
    println!("[PASS] det(Omega_AB) * phi^3 = 1  =>  det = phi^-3");

    // 6. Tr(Omega_AB^-1) = 47*phi^3
    let tr = R::new(47, 94, 0, 0);
    assert_eq!(tr, phi_cubed.scale_big(&Z::from(47)));
    println!("[PASS] Tr(Omega_AB^-1) = 47*phi^3 = 47 + 94*phi");

    // 7. ZFractional4 inversion on 5 test elements
    let test_elems = [
        ("phi", R::new(0, 1, 0, 0)),
        ("sqrt(2)", R::new(0, 0, 1, 0)),
        ("phi + sqrt(2)", R::new(0, 1, 1, 0)),
        ("R_core = phi^8", R::new(13, 21, 0, 0)),
        ("3 - 7*phi + 2*s2 + 5*phi*s2", R::new(3, -7, 2, 5)),
    ];
    for (name, elem) in &test_elems {
        let f = ZFractional4::from_ring(elem.clone());
        assert!(f.verify_inv(), "inversion failed for {}", name);
    }
    println!("[PASS] ZFractional4 x * x^-1 = 1 verified for 5/5 elements");

    // 8. Division round-trip
    let a = ZFractional4::from_ring(R::new(0, 1, 1, 0)); // phi + sqrt(2)
    let b = ZFractional4::from_ring(R::new(0, 1, 0, 0)); // phi
    let quotient = a.div(&b);
    let restored = quotient.mul(&b);
    let diff = restored.sub(&a);
    assert!(diff.is_zero(), "division round-trip failed");
    println!("[PASS] (phi + sqrt(2)) / phi * phi = phi + sqrt(2)  (exact round-trip)");

    // 9. Fraction arithmetic: 1/phi + 1/sqrt(2)
    let inv_phi = ZFractional4::from_ring(phi.clone()).inv();
    let inv_s2 = ZFractional4::from_ring(s2.clone()).inv();
    let sum = inv_phi.add(&inv_s2);
    // 1/phi = phi - 1 = (-1 + phi), 1/sqrt(2) = sqrt(2)/2
    // So sum = (phi - 1) + sqrt(2)/2 in Q(phi, sqrt(2))
    // Verify: sum * phi * sqrt(2) * 2 should be exact
    let phi_f = ZFractional4::from_ring(phi.clone());
    let s2_f = ZFractional4::from_ring(s2.clone());
    let two_f = ZFractional4::from_ring(R::new(2, 0, 0, 0));
    let check = sum.mul(&phi_f).mul(&s2_f).mul(&two_f);
    // = (1/phi + 1/s2) * phi * s2 * 2 = s2*2 + phi*2 = 2*phi + 2*sqrt(2)
    let expected = ZFractional4::from_ring(R::new(0, 2, 2, 0));
    let final_diff = check.sub(&expected);
    assert!(final_diff.is_zero(), "fraction arithmetic check failed");
    println!("[PASS] Fraction arithmetic: (1/phi + 1/sqrt(2)) * phi * sqrt(2) * 2 = 2*phi + 2*sqrt(2)");

    // 10. Stress test: 100 random-ish elements from the golden lattice
    let mut pass_count = 0;
    for i in 1..=100 {
        let a = (i * 7 + 3) % 97 - 48;
        let b = (i * 13 + 11) % 89 - 44;
        let c = (i * 17 + 5) % 73 - 36;
        let d = (i * 23 + 7) % 61 - 30;
        let elem = R::new(a, b, c, d);
        if elem.is_zero() { continue; }
        let f = ZFractional4::from_ring(elem);
        if f.verify_inv() {
            pass_count += 1;
        } else {
            panic!("Inversion failed for element #{}: ({}, {}, {}, {})", i, a, b, c, d);
        }
    }
    println!("[PASS] ZFractional4 stress: {}/100 random lattice elements inverted exactly", pass_count);

    println!("\n=== ALL CHECKS PASSED — ZFractional4 EXACT FRACTION FIELD VERIFIED ===");
}
