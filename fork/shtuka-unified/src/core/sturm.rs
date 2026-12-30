//! Exact Zero-Float BigInt Galois-Norm Sturm Critical-Interval Verifier.
//! Verifies that ALL roots across all 4 Klein-4 Galois embeddings of P(z) in Z[phi, sqrt(2)][z]
//! are real and strictly inside (-2, +2) (Joukowsky ring spectrality), with zero overflow!

use crate::ring::R;
use num_bigint::BigInt as Z;

fn big_abs(x: &Z) -> Z {
    if *x < Z::from(0) { -x } else { x.clone() }
}

fn big_sign(x: &Z) -> i8 {
    let z0 = Z::from(0);
    if *x > z0 { 1 } else if *x < z0 { -1 } else { 0 }
}

fn big_gcd(a: &Z, b: &Z) -> Z {
    let mut x = big_abs(a);
    let mut y = big_abs(b);
    let z0 = Z::from(0);
    while y != z0 {
        let r = &x % &y;
        x = y;
        y = r;
    }
    x
}

#[derive(Debug, Clone)]
pub struct BiquadPoly {
    pub coeffs: Vec<R>, // lowest degree first
}

impl BiquadPoly {
    pub fn new(mut coeffs: Vec<R>) -> Self {
        while coeffs.last().map_or(false, |c| c.is_zero()) {
            coeffs.pop();
        }
        Self { coeffs }
    }

    pub fn mul(&self, o: &Self) -> Self {
        if self.coeffs.is_empty() || o.coeffs.is_empty() {
            return Self::new(Vec::new());
        }
        let mut out = vec![R::zero(); self.coeffs.len() + o.coeffs.len() - 1];
        for (i, c1) in self.coeffs.iter().enumerate() {
            for (j, c2) in o.coeffs.iter().enumerate() {
                out[i + j] = out[i + j].add(&c1.mul(c2));
            }
        }
        Self::new(out)
    }

    /// Exact Klein-4 Galois norm N_{R/Q}(P)(z) in Z[z].
    pub fn norm_to_int_poly(&self) -> IntPoly {
        let p_phi = Self::new(self.coeffs.iter().map(|c| c.sigma_phi()).collect());
        let p_mid = self.mul(&p_phi);
        let p_s2 = Self::new(p_mid.coeffs.iter().map(|c| c.sigma_s2()).collect());
        let p_norm = p_mid.mul(&p_s2);
        let z0 = Z::from(0);
        let ints: Vec<Z> = p_norm
            .coeffs
            .into_iter()
            .map(|c| {
                assert!(c.0[1] == z0 && c.0[2] == z0 && c.0[3] == z0, "Galois norm did not land in Z");
                c.0[0].clone()
            })
            .collect();
        IntPoly::new(ints)
    }
}

#[derive(Debug, Clone)]
pub struct IntPoly {
    pub coeffs: Vec<Z>,
}

impl IntPoly {
    pub fn new(mut coeffs: Vec<Z>) -> Self {
        let z0 = Z::from(0);
        while coeffs.last().map_or(false, |c| *c == z0) {
            coeffs.pop();
        }
        let mut p = Self { coeffs };
        p.primitive_part_in_place();
        p
    }

    pub fn deg(&self) -> usize {
        self.coeffs.len().saturating_sub(1)
    }

    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    pub fn lc(&self) -> Z {
        self.coeffs.last().cloned().unwrap_or_else(|| Z::from(0))
    }

    pub fn max_bits(&self) -> usize {
        self.coeffs.iter().map(|c| c.bits() as usize).max().unwrap_or(0)
    }

    pub fn primitive_part_in_place(&mut self) {
        let z0 = Z::from(0);
        let z1 = Z::from(1);
        let mut g = z0.clone();
        for c in &self.coeffs {
            g = big_gcd(&g, c);
            if g == z1 {
                return;
            }
        }
        if g != z0 && g != z1 {
            for c in &mut self.coeffs {
                *c = &*c / &g;
            }
        }
    }

    pub fn derivative(&self) -> Self {
        if self.coeffs.len() <= 1 {
            return Self::new(Vec::new());
        }
        Self::new(
            self.coeffs
                .iter()
                .enumerate()
                .skip(1)
                .map(|(k, c)| c * (k as i64))
                .collect(),
        )
    }

    pub fn eval_int(&self, x: i64) -> Z {
        let bx = Z::from(x);
        self.coeffs.iter().rev().fold(Z::from(0), |acc, c| acc * &bx + c)
    }

    pub fn sign_neg_inf(&self) -> i8 {
        if self.is_zero() {
            return 0;
        }
        let s = big_sign(&self.lc());
        if self.deg() % 2 == 1 { -s } else { s }
    }

    pub fn sign_pos_inf(&self) -> i8 {
        if self.is_zero() {
            return 0;
        }
        big_sign(&self.lc())
    }

    /// Clean sign-preserving pseudo-remainder (no redundant padding).
    pub fn positive_pseudo_rem(&self, divisor: &Self) -> Self {
        assert!(!divisor.is_zero());
        if self.is_zero() || self.deg() < divisor.deg() {
            return self.clone();
        }
        let z0 = Z::from(0);
        let mut rem = self.coeffs.clone();
        let deg_g = divisor.deg();
        let lc_g = divisor.lc();
        let scale = big_abs(&lc_g);
        let lc_g_sign = big_sign(&lc_g);

        while rem.len() > deg_g {
            let deg_r = rem.len() - 1;
            let shift = deg_r - deg_g;
            let lc_r = rem[deg_r].clone();
            if lc_r == z0 {
                rem.pop();
                continue;
            }
            let sub_factor = if lc_g_sign < 0 { -lc_r } else { lc_r };
            for c in &mut rem {
                *c = &*c * &scale;
            }
            for i in 0..=deg_g {
                rem[i + shift] = &rem[i + shift] - (&sub_factor * &divisor.coeffs[i]);
            }
            while rem.last().map_or(false, |c| *c == z0) {
                rem.pop();
            }
        }
        Self::new(rem)
    }

    pub fn exact_div(&self, divisor: &Self) -> Self {
        if self.is_zero() {
            return Self::new(Vec::new());
        }
        let mut rem = self.coeffs.clone();
        let deg_g = divisor.deg();
        let lc_g = divisor.lc();
        let deg_q = self.deg() - deg_g;
        let mut quot = vec![Z::from(0); deg_q + 1];
        for k in (0..=deg_q).rev() {
            let q_k = &rem[k + deg_g] / &lc_g;
            assert_eq!(&rem[k + deg_g] % &lc_g, Z::from(0), "non-exact integer poly div");
            quot[k] = q_k.clone();
            for i in 0..=deg_g {
                rem[i + k] = &rem[i + k] - (&q_k * &divisor.coeffs[i]);
            }
        }
        Self::new(quot)
    }

    pub fn square_free(&self) -> Self {
        if self.deg() <= 1 {
            return self.clone();
        }
        let mut a = self.clone();
        let mut b = self.derivative();
        while !b.is_zero() {
            let r = a.positive_pseudo_rem(&b);
            a = b;
            b = r;
        }
        let mut sf = self.exact_div(&a);
        if big_sign(&sf.lc()) < 0 {
            for c in &mut sf.coeffs {
                *c = -&*c;
            }
        }
        sf
    }

    pub fn sturm_chain(&self) -> Vec<IntPoly> {
        let f0 = self.square_free();
        if f0.deg() == 0 {
            return vec![f0];
        }
        let mut chain = vec![f0.clone(), f0.derivative()];
        loop {
            let n = chain.len();
            let rem = chain[n - 2].positive_pseudo_rem(&chain[n - 1]);
            if rem.is_zero() {
                break;
            }
            chain.push(IntPoly::new(rem.coeffs.into_iter().map(|c| -c).collect()));
        }
        chain
    }
}

fn sign_changes(signs: &[i8]) -> usize {
    let mut changes = 0;
    let mut prev = 0i8;
    for &s in signs {
        if s != 0 {
            if prev != 0 && s != prev {
                changes += 1;
            }
            prev = s;
        }
    }
    changes
}

#[derive(Debug, Clone)]
pub struct SturmReport {
    pub galois_norm_degree: usize,
    pub total_real_roots: usize,
    pub roots_in_interval: usize,
    pub max_sturm_bits: usize,
    pub locked: bool,
}

pub fn verify_critical_lock(poly: &BiquadPoly) -> SturmReport {
    let sf = poly.norm_to_int_poly().square_free();
    let deg = sf.deg();
    assert!(sf.eval_int(-2) != Z::from(0) && sf.eval_int(2) != Z::from(0));
    let chain = sf.sturm_chain();
    let max_bits = chain.iter().map(|p| p.max_bits()).max().unwrap_or(0);
    let v_ninf = sign_changes(&chain.iter().map(|p| p.sign_neg_inf()).collect::<Vec<_>>());
    let v_pinf = sign_changes(&chain.iter().map(|p| p.sign_pos_inf()).collect::<Vec<_>>());
    let v_m2 = sign_changes(&chain.iter().map(|p| big_sign(&p.eval_int(-2))).collect::<Vec<_>>());
    let v_p2 = sign_changes(&chain.iter().map(|p| big_sign(&p.eval_int(2))).collect::<Vec<_>>());
    let real = v_ninf - v_pinf;
    let inside = v_m2 - v_p2;
    SturmReport {
        galois_norm_degree: deg,
        total_real_roots: real,
        roots_in_interval: inside,
        max_sturm_bits: max_bits,
        locked: real == deg && inside == deg,
    }
}
