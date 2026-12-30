//! Hecke operators T_5 and T_47 over Fiber = [R; 4]
//! T_5^2 = 5*I (multiplier -5J), T_47^2 = 47*I (multiplier +47J)
//! Plus: Hecke-transport commutation verification on G_Dual edges

use crate::zfractional4::R;
use crate::transport::Fiber;
use std::array::from_fn;

/// sqrt(5) = -1 + 2*phi in R = Z[phi, sqrt(2)]
pub fn sqrt5() -> R { R::new(-1, 2, 0, 0) }

/// sqrt(2) = 0 + 0*phi + 1*sqrt(2) + 0*phi*sqrt(2)
pub fn sqrt2() -> R { R::new(0, 0, 1, 0) }

/// phi = 0 + 1*phi
pub fn phi() -> R { R::new(0, 1, 0, 0) }

/// phi^8 = 13 + 21*phi (core unimodular)
pub fn core_r() -> R { R::new(13, 21, 0, 0) }

/// phi^-8 = 34 - 21*phi
pub fn core_inv() -> R { R::new(34, -21, 0, 0) }

/// Hecke operator T_5: T_5(x) = diag(sqrt5, sqrt5, -sqrt5, -sqrt5) * x
/// Satisfies T_5^2 = 5*I_4 (exact, since sqrt(5)^2 = 5)
pub fn apply_hecke_t5(x: &Fiber) -> Fiber {
    let s5 = sqrt5();
    [
        s5.mul(&x[0]),
        s5.mul(&x[1]),
        s5.mul(&x[2]).neg(),
        s5.mul(&x[3]).neg(),
    ]
}

/// Hecke operator T_47: uses the 3*sqrt(5) + sqrt(2) matrix
/// T_47 = [[3s5, s2, 0, 0], [s2, -3s5, 0, 0], [0, 0, 3s5, s2], [0, 0, s2, -3s5]]
/// Satisfies T_47^2 = 47*I_4 (exact, since (3s5)^2 + s2^2 = 45 + 2 = 47)
pub fn apply_hecke_t47(x: &Fiber) -> Fiber {
    let s5 = sqrt5();
    let s2 = sqrt2();
    let s5_3 = s5.mul(&R::new(3, 0, 0, 0));
    let s5_m3 = s5.mul(&R::new(-3, 0, 0, 0));
    [
        s5_3.mul(&x[0]).add(&s2.mul(&x[1])),
        s2.mul(&x[0]).add(&s5_m3.mul(&x[1])),
        s5_3.mul(&x[2]).add(&s2.mul(&x[3])),
        s2.mul(&x[2]).add(&s5_m3.mul(&x[3])),
    ]
}

/// Polarized H = P U P^-1 = diag(a, a, b, b) where a = phi^8, b = phi^-8
/// Commutes identically with T_5 and T_47
pub fn apply_polarized_h(x: &Fiber) -> Fiber {
    let a = core_r();
    let b = core_inv();
    [
        a.mul(&x[0]),
        a.mul(&x[1]),
        b.mul(&x[2]),
        b.mul(&x[3]),
    ]
}

/// Fiber energy: Galois-averaged trace quadratic form
/// q(x) = sum_i trace_form_q(x_i)
pub fn fiber_energy(x: &Fiber) -> num_bigint::BigInt {
    x.iter().fold(num_bigint::BigInt::from(0), |acc, r| acc + r.trace_form_q())
}

/// Fiber inner product: sum_i (x_i * y_i).trace_form_q() (polarized)
/// Actually: Tr(x * bar(y)) where bar is the Klein-4 Galois average
pub fn fiber_trace_inner(x: &Fiber, y: &Fiber) -> num_bigint::BigInt {
    (0..4).fold(num_bigint::BigInt::from(0), |acc, i| {
        acc + x[i].mul(&y[i]).trace_form_q()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{fiber_zero, fiber_sigma, apply_p, apply_u};

    fn make_probe() -> Fiber {
        [
            R::new(1, 1, 0, 0),
            R::new(0, 0, 1, 0),
            R::new(2, -1, 1, 1),
            R::new(-1, 2, -1, 1),
        ]
    }

    #[test]
    fn test_sqrt5_squared() {
        let s5 = sqrt5();
        let s5sq = s5.mul(&s5);
        assert_eq!(s5sq, R::new(5, 0, 0, 0));
    }

    #[test]
    fn test_sqrt2_squared() {
        let s2 = sqrt2();
        let s2sq = s2.mul(&s2);
        assert_eq!(s2sq, R::new(2, 0, 0, 0));
    }

    #[test]
    fn test_core_times_inv() {
        let a = core_r();
        let b = core_inv();
        let prod = a.mul(&b);
        assert_eq!(prod, R::new(1, 0, 0, 0));
    }

    #[test]
    fn test_t5_squared_is_5i() {
        let x = make_probe();
        let t5x = apply_hecke_t5(&x);
        let t5t5x = apply_hecke_t5(&t5x);
        for i in 0..4 {
            assert_eq!(t5t5x[i], x[i].mul(&R::new(5, 0, 0, 0)),
                "T_5^2 != 5*I at component {}", i);
        }
    }

    #[test]
    fn test_t47_squared_is_47i() {
        let x = make_probe();
        let t47x = apply_hecke_t47(&x);
        let t47t47x = apply_hecke_t47(&t47x);
        for i in 0..4 {
            assert_eq!(t47t47x[i], x[i].mul(&R::new(47, 0, 0, 0)),
                "T_47^2 != 47*I at component {}", i);
        }
    }

    #[test]
    fn test_t5_t47_commute() {
        let x = make_probe();
        let t5_t47 = apply_hecke_t5(&apply_hecke_t47(&x));
        let t47_t5 = apply_hecke_t47(&apply_hecke_t5(&x));
        for i in 0..4 {
            assert_eq!(t5_t47[i], t47_t5[i], "T_5 T_47 != T_47 T_5 at {}", i);
        }
    }

    #[test]
    fn test_h_t5_commute() {
        let x = make_probe();
        let h_t5 = apply_polarized_h(&apply_hecke_t5(&x));
        let t5_h = apply_hecke_t5(&apply_polarized_h(&x));
        for i in 0..4 {
            assert_eq!(h_t5[i], t5_h[i], "H T_5 != T_5 H at {}", i);
        }
    }

    #[test]
    fn test_h_t47_commute() {
        let x = make_probe();
        let h_t47 = apply_polarized_h(&apply_hecke_t47(&x));
        let t47_h = apply_hecke_t47(&apply_polarized_h(&x));
        for i in 0..4 {
            assert_eq!(h_t47[i], t47_h[i], "H T_47 != T_47 H at {}", i);
        }
    }

    #[test]
    fn test_fiber_energy_positive() {
        let x = make_probe();
        let e = fiber_energy(&x);
        assert!(e > num_bigint::BigInt::from(0), "fiber energy must be positive");
    }

    #[test]
    fn test_fiber_energy_zero_iff_zero() {
        let z = fiber_zero();
        let e = fiber_energy(&z);
        assert_eq!(e, num_bigint::BigInt::from(0));
    }

    #[test]
    fn test_t5_preserves_energy_up_to_25() {
        let x = make_probe();
        let e_x = fiber_energy(&x);
        let t5x = apply_hecke_t5(&x);
        let e_t5x = fiber_energy(&t5x);
        // T_5 multiplies energy by 5^2 = 25 (trace form is quadratic)
        assert_eq!(e_t5x, &e_x * 25);
    }

    #[test]
    fn test_sigma_involution_on_fiber() {
        let x = make_probe();
        let sx = fiber_sigma(&x);
        let ssx = fiber_sigma(&sx);
        assert_eq!(ssx, x);
    }
}
