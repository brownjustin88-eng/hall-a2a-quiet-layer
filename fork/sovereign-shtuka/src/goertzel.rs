#![forbid(unsafe_code)]
//! 6-Channel Exact Integer Goertzel Bank over Z[phi, sqrt(2)]
//!
//! Reference: Part 6A "Orla and the living resident" (Spec(Z) document)
//! Section A2: 120-sample integer PCM frame → 6-channel Z[φ,√2] Goertzel bank
//! Section C1: dimensionless period ratios 10:8:6:5:4:3
//!
//! Each channel is an exact Z[phi, sqrt(2)] resonator tuned to a period ratio.
//! The 6 channels capture the dominant spectral content of a 120-sample frame:
//!   ch0: period 10 (c0 = phi)       — fundamental golden ratio
//!   ch1: period 8  (c1 = sqrt(2))   — octagonal/silver ratio
//!   ch2: period 6  (c2 = 1)         — hexagonal
//!   ch3: period 5  (c3 = phi + 1)   — pentatonic (phi^2)
//!   ch4: period 4  (c4 = 0)         — nyquist/square
//!   ch5: period 3  (c5 = -1)        — tritone
//!
//! All arithmetic is exact integer — no floats, no rounding, no drift.
//! 120 = LCM(10, 8, 6, 5, 4, 3) so all channels complete exact cycles.

use crate::zfractional4::R;

/// Goertzel resonator state for one channel
#[derive(Debug, Clone)]
pub struct GoertzelState {
    pub s1: R,     // s[n-1]
    pub s2: R,     // s[n-2]
    pub coeff: R,  // 2*cos(2π/period) in Z[phi, sqrt(2)]
}

impl GoertzelState {
    pub fn new(coeff: R) -> Self {
        Self { s1: R::zero(), s2: R::zero(), coeff }
    }

    /// Process one sample through the Goertzel recursion:
    ///   s[n] = coeff * s[n-1] - s[n-2] + x[n]
    pub fn tick(&mut self, sample: i64) {
        let x = R::new(sample, 0, 0, 0);
        let new_s = self.coeff.mul(&self.s1).sub(&self.s2).add(&x);
        self.s2 = self.s1.clone();
        self.s1 = new_s;
    }

    /// Compute the energy (squared magnitude) after processing a full frame.
    /// |X[k]|^2 = s1^2 + s2^2 - coeff * s1 * s2
    pub fn energy(&self) -> R {
        let s1_sq = self.s1.mul(&self.s1);
        let s2_sq = self.s2.mul(&self.s2);
        let cross = self.coeff.mul(&self.s1).mul(&self.s2);
        s1_sq.add(&s2_sq).sub(&cross)
    }

    pub fn reset(&mut self) {
        self.s1 = R::zero();
        self.s2 = R::zero();
    }
}

/// The 6-channel Goertzel bank
#[derive(Debug, Clone)]
pub struct GoertzelBank {
    pub channels: [GoertzelState; 6],
}

/// Exact Goertzel coefficients: 2*cos(2π*k/N) for each channel's period.
/// These are exact elements of Z[phi, sqrt(2)]:
///
///   Period 10: 2*cos(2π/10) = 2*cos(36°) = (1+√5)/2 = φ
///              coeff = R(0, 1, 0, 0) = phi
///
///   Period 8:  2*cos(2π/8) = 2*cos(45°) = √2
///              coeff = R(0, 0, 1, 0) = sqrt(2)
///
///   Period 6:  2*cos(2π/6) = 2*cos(60°) = 1
///              coeff = R(1, 0, 0, 0) = 1
///
///   Period 5:  2*cos(2π/5) = 2*cos(72°) = φ - 1 = 1/φ
///              Actually: 2*cos(72°) = (√5 - 1)/2 = φ - 1
///              coeff = R(-1, 1, 0, 0) = phi - 1
///
///   Period 4:  2*cos(2π/4) = 2*cos(90°) = 0
///              coeff = R(0, 0, 0, 0) = 0
///
///   Period 3:  2*cos(2π/3) = 2*cos(120°) = -1
///              coeff = R(-1, 0, 0, 0) = -1
fn goertzel_coefficients() -> [R; 6] {
    [
        R::new(0, 1, 0, 0),   // ch0: phi (period 10)
        R::new(0, 0, 1, 0),   // ch1: sqrt(2) (period 8)
        R::new(1, 0, 0, 0),   // ch2: 1 (period 6)
        R::new(-1, 1, 0, 0),  // ch3: phi - 1 (period 5)
        R::new(0, 0, 0, 0),   // ch4: 0 (period 4)
        R::new(-1, 0, 0, 0),  // ch5: -1 (period 3)
    ]
}

impl GoertzelBank {
    pub fn new() -> Self {
        let coeffs = goertzel_coefficients();
        Self {
            channels: [
                GoertzelState::new(coeffs[0].clone()),
                GoertzelState::new(coeffs[1].clone()),
                GoertzelState::new(coeffs[2].clone()),
                GoertzelState::new(coeffs[3].clone()),
                GoertzelState::new(coeffs[4].clone()),
                GoertzelState::new(coeffs[5].clone()),
            ],
        }
    }

    /// Process a full 120-sample integer PCM frame through all 6 channels.
    pub fn analyze_frame(&mut self, samples: &[i64]) {
        assert_eq!(samples.len(), 120, "Frame must be exactly 120 samples");
        for ch in &mut self.channels {
            ch.reset();
        }
        for &sample in samples {
            for ch in &mut self.channels {
                ch.tick(sample);
            }
        }
    }

    /// Get the energy of each channel after analysis.
    pub fn energies(&self) -> [R; 6] {
        [
            self.channels[0].energy(),
            self.channels[1].energy(),
            self.channels[2].energy(),
            self.channels[3].energy(),
            self.channels[4].energy(),
            self.channels[5].energy(),
        ]
    }

    /// Find the dominant channel (highest energy by exact real embedding comparison).
    /// Returns (channel_index, energy).
    pub fn dominant_channel(&self) -> (usize, R) {
        let energies = self.energies();
        let mut best_idx = 0;
        let mut best_energy = energies[0].clone();
        for i in 1..6 {
            let diff = energies[i].sub(&best_energy);
            if diff.sign_real_exact() > 0 {
                best_idx = i;
                best_energy = energies[i].clone();
            }
        }
        (best_idx, best_energy)
    }

    /// Get the terminal state (s[N-1], s[N-2]) for the dominant channel,
    /// which forms the first two components of the input Fiber4 vector.
    pub fn terminal_state(&self, channel: usize) -> (R, R) {
        (
            self.channels[channel].s1.clone(),
            self.channels[channel].s2.clone(),
        )
    }

    /// Build the input Fiber4 for injection at cortex root port.
    /// ψ_in = (s_{119}, s_{118}, Q_c, dom_id)
    /// where Q_c is the energy and dom_id encodes the channel index.
    pub fn build_input_fiber(&self) -> crate::block_c::Fiber4 {
        let (dom_ch, energy) = self.dominant_channel();
        let (s1, s2) = self.terminal_state(dom_ch);
        crate::block_c::Fiber4 {
            components: [s1, s2, energy, R::new(dom_ch as i64, 0, 0, 0)],
        }
    }

    /// Check if a frame is silence (energy below threshold).
    /// Reference: "If sum(x[n]^2) < floor, mark as Silence"
    pub fn is_silence(samples: &[i64], floor: i64) -> bool {
        let energy: i64 = samples.iter().map(|&x| x.saturating_mul(x)).sum();
        energy < floor
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_goertzel_coefficients_phi_squared() {
        // phi^2 = phi + 1 is a known identity
        let phi = R::new(0, 1, 0, 0);
        let phi_sq = phi.mul(&phi);
        let phi_plus_1 = phi.add(&R::new(1, 0, 0, 0));
        assert_eq!(phi_sq, phi_plus_1, "phi^2 = phi + 1");
    }

    #[test]
    fn test_goertzel_pure_tone_period_10() {
        // A pure period-10 tone: 12 complete cycles in 120 samples
        // PAT10 = [64, 52, 20, -20, -52, -64, -52, -20, 20, 52] from Part 6A
        let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..12 { frame.extend_from_slice(&pat10); }

        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        let (dom_ch, _energy) = bank.dominant_channel();
        assert_eq!(dom_ch, 0, "Period-10 tone should dominate channel 0 (phi)");
    }

    #[test]
    fn test_goertzel_pure_tone_period_6() {
        // Period-6 tone: 20 complete cycles in 120 samples
        // Simple: [100, 50, -50, -100, -50, 50]
        let pat6 = vec![100i64, 50, -50, -100, -50, 50];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..20 { frame.extend_from_slice(&pat6); }

        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        let (dom_ch, _) = bank.dominant_channel();
        assert_eq!(dom_ch, 2, "Period-6 tone should dominate channel 2 (coeff=1)");
    }

    #[test]
    fn test_goertzel_pure_tone_period_4() {
        // Period-4 tone: 30 complete cycles in 120 samples
        // [100, 0, -100, 0]
        let pat4 = vec![100i64, 0, -100, 0];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..30 { frame.extend_from_slice(&pat4); }

        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        let (dom_ch, _) = bank.dominant_channel();
        assert_eq!(dom_ch, 4, "Period-4 tone should dominate channel 4 (coeff=0)");
    }

    #[test]
    fn test_goertzel_pure_tone_period_3() {
        // Period-3 tone: 40 complete cycles in 120 samples
        // [100, -50, -50]
        let pat3 = vec![100i64, -50, -50];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..40 { frame.extend_from_slice(&pat3); }

        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        let (dom_ch, _) = bank.dominant_channel();
        assert_eq!(dom_ch, 5, "Period-3 tone should dominate channel 5 (coeff=-1)");
    }

    #[test]
    fn test_silence_detection() {
        let silent = vec![0i64; 120];
        assert!(GoertzelBank::is_silence(&silent, 100));

        let loud = vec![100i64; 120];
        assert!(!GoertzelBank::is_silence(&loud, 100));
    }

    #[test]
    fn test_build_input_fiber() {
        let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..12 { frame.extend_from_slice(&pat10); }

        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        let fiber = bank.build_input_fiber();
        // Fourth component should encode channel 0
        assert_eq!(fiber.components[3], R::new(0, 0, 0, 0));
        // Energy (third component) should be nonzero
        assert_ne!(fiber.components[2], R::zero());
    }

    #[test]
    fn test_goertzel_zero_frame() {
        let frame = vec![0i64; 120];
        let mut bank = GoertzelBank::new();
        bank.analyze_frame(&frame);

        // All energies should be zero
        let energies = bank.energies();
        for e in &energies {
            assert_eq!(*e, R::zero());
        }
    }
}
