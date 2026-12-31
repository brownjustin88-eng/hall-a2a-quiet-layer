#![forbid(unsafe_code)]
//! Balanced Ternary Codec with 336-Step Rational Clock
//!
//! Reference: Part 6A §E — Biquad128 + S=729 rational momentum
//!
//! The 26-trit readout from Block C is a balanced ternary word:
//!   q ∈ {-1, 0, +1}^26
//!
//! Key constants:
//!   S = 729 = 3^6 — the balanced ternary state space for 6 trits
//!   Biquad128 = 128 = 2^7 — the biquadratic precision register
//!   Clock period: 336 = 2^4 × 3 × 7 = LCM(16, 21, 48)
//!   Factored exponent: 336 = 16 × 21 (Jacobi sweep cadence)
//!
//! The 26 trits encode 3^26 ≈ 2.5 × 10^12 states — enough for the
//! full quasicrystal configuration space.

/// A balanced ternary word of fixed length N
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TritWord {
    pub trits: Vec<i8>, // each ∈ {-1, 0, +1}
}

impl TritWord {
    /// Create from a trit slice (validates ternary constraint)
    pub fn new(trits: &[i8]) -> Self {
        for &t in trits {
            assert!(t >= -1 && t <= 1, "Trit must be in {{-1, 0, +1}}, got {}", t);
        }
        Self { trits: trits.to_vec() }
    }

    pub fn len(&self) -> usize { self.trits.len() }

    /// Hamming weight: count of nonzero trits
    pub fn weight(&self) -> usize {
        self.trits.iter().filter(|&&t| t != 0).count()
    }

    /// Net polarity: sum of all trits
    pub fn polarity(&self) -> i32 {
        self.trits.iter().map(|&t| t as i32).sum()
    }

    /// Hamming distance between two trit words
    pub fn distance(&self, other: &TritWord) -> usize {
        assert_eq!(self.len(), other.len());
        self.trits.iter().zip(&other.trits)
            .filter(|(&a, &b)| a != b).count()
    }

    /// Convert to balanced ternary integer (base-3, digits in {-1,0,1})
    /// trit[0] is least significant
    pub fn to_integer(&self) -> i64 {
        let mut value: i64 = 0;
        let mut power: i64 = 1;
        for &t in &self.trits {
            value += t as i64 * power;
            power *= 3;
        }
        value
    }

    /// Convert integer to balanced ternary with given length
    pub fn from_integer(mut n: i64, len: usize) -> Self {
        let mut trits = Vec::with_capacity(len);
        for _ in 0..len {
            let rem = ((n % 3) + 3) % 3;
            let trit = if rem == 0 { 0 }
                else if rem == 1 { n -= 1; 1 }
                else { n += 1; -1 };
            trits.push(trit);
            n /= 3;
        }
        Self { trits }
    }

    /// Component-wise product (trit multiplication)
    pub fn product(&self, other: &TritWord) -> TritWord {
        assert_eq!(self.len(), other.len());
        TritWord {
            trits: self.trits.iter().zip(&other.trits)
                .map(|(&a, &b)| a * b).collect()
        }
    }

    /// Render as string
    pub fn to_string_compact(&self) -> String {
        self.trits.iter().map(|&t| match t {
            -1 => 'T', // T for "minus one" in balanced ternary convention
            0 => '0',
            1 => '1',
            _ => '?',
        }).collect()
    }
}

/// The 336-step rational clock from Part 6A §E.
/// 336 = 2^4 × 3 × 7, chosen because:
///   - LCM(16, 21, 48) = 336
///   - 16 = Jacobi sweep batch size
///   - 21 = phi-related period (F(8) = 21)
///   - 48 = Disdyakis Dodecahedron face count
#[derive(Debug, Clone)]
pub struct RationalClock {
    pub step: u32,
    pub period: u32,
}

impl RationalClock {
    pub fn new() -> Self {
        Self { step: 0, period: 336 }
    }

    pub fn tick(&mut self) {
        self.step = (self.step + 1) % self.period;
    }

    pub fn phase(&self) -> f64 {
        self.step as f64 / self.period as f64
    }

    /// Is this a Jacobi sweep step? (every 16 ticks)
    pub fn is_jacobi_step(&self) -> bool {
        self.step % 16 == 0
    }

    /// Is this a phi-resonance step? (every 21 ticks)
    pub fn is_phi_step(&self) -> bool {
        self.step % 21 == 0
    }

    /// Is this a boundary-check step? (every 48 ticks)
    pub fn is_boundary_step(&self) -> bool {
        self.step % 48 == 0
    }

    /// Full cycle completed?
    pub fn is_cycle_complete(&self) -> bool {
        self.step == 0
    }

    pub fn reset(&mut self) {
        self.step = 0;
    }
}

/// S = 729 = 3^6: the state space for a 6-trit balanced ternary register
pub const S_TERNARY: u32 = 729;
/// Biquad128 = 128 = 2^7: precision register width
pub const BIQUAD128: u32 = 128;
/// Clock period
pub const CLOCK_PERIOD: u32 = 336;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trit_word_basic() {
        let w = TritWord::new(&[1, 0, -1, 1, 0, 0]);
        assert_eq!(w.len(), 6);
        assert_eq!(w.weight(), 3);
        assert_eq!(w.polarity(), 1);
    }

    #[test]
    fn test_balanced_ternary_roundtrip() {
        for n in -100..=100 {
            let w = TritWord::from_integer(n, 8);
            assert_eq!(w.to_integer(), n, "Roundtrip failed for {}", n);
        }
    }

    #[test]
    fn test_s729_state_space() {
        // 3^6 = 729: a 6-trit word can represent 729 distinct states
        let count = 3i64.pow(6);
        assert_eq!(count, S_TERNARY as i64);
    }

    #[test]
    fn test_hamming_distance() {
        let a = TritWord::new(&[1, 0, -1, 1]);
        let b = TritWord::new(&[1, 1, -1, 0]);
        assert_eq!(a.distance(&b), 2); // positions 1 and 3 differ
    }

    #[test]
    fn test_trit_product() {
        let a = TritWord::new(&[1, -1, 0, 1]);
        let b = TritWord::new(&[-1, -1, 1, 0]);
        let p = a.product(&b);
        assert_eq!(p.trits, vec![-1, 1, 0, 0]);
    }

    #[test]
    fn test_clock_336() {
        let mut clock = RationalClock::new();
        assert_eq!(clock.period, CLOCK_PERIOD);
        assert!(clock.is_cycle_complete());
        assert!(clock.is_jacobi_step());
        assert!(clock.is_phi_step());
        assert!(clock.is_boundary_step());

        clock.tick();
        assert!(!clock.is_jacobi_step());
        assert!(!clock.is_phi_step());
        assert!(!clock.is_boundary_step());

        // After 336 ticks, back to start
        for _ in 1..336 { clock.tick(); }
        assert!(clock.is_cycle_complete());
    }

    #[test]
    fn test_clock_factored_exponent() {
        // 336 = 16 × 21 = 2^4 × 3 × 7
        assert_eq!(CLOCK_PERIOD, 16 * 21);
        assert_eq!(CLOCK_PERIOD, (1 << 4) * 3 * 7);

        // Count special steps per cycle
        let mut clock = RationalClock::new();
        let mut jacobi_count = 0;
        let mut phi_count = 0;
        let mut boundary_count = 0;
        for _ in 0..336 {
            if clock.is_jacobi_step() { jacobi_count += 1; }
            if clock.is_phi_step() { phi_count += 1; }
            if clock.is_boundary_step() { boundary_count += 1; }
            clock.tick();
        }
        assert_eq!(jacobi_count, 21);  // 336/16
        assert_eq!(phi_count, 16);     // 336/21
        assert_eq!(boundary_count, 7); // 336/48
    }

    #[test]
    fn test_26_trit_state_space() {
        // 3^26 ≈ 2.5 trillion distinct trit configurations
        let log3_26: f64 = 26.0 * (3.0f64).ln() / (10.0f64).ln();
        assert!(log3_26 > 12.0, "3^26 > 10^12");
    }

    #[test]
    fn test_compact_string() {
        let w = TritWord::new(&[1, 0, -1, 1, -1]);
        assert_eq!(w.to_string_compact(), "10T1T");
    }
}
