#![forbid(unsafe_code)]
//! Full Sovereign-Shtuka Pipeline Orchestrator
//!
//! This module ties the complete signal path together as described in
//! Part 6A "Orla and the living resident":
//!
//!   1. Audio PCM → Goertzel bank → dominant channel + Fiber4
//!   2. Pigment-modulated injection at cortex root
//!   3. 2-sweep Jacobi graph propagation
//!   4. Block C: 26-monopole displacement → trit readout
//!   5. Stage 5 confirmation → CoherentLocked
//!   6. Balanced ternary encoding
//!   7. 336-step clock scheduling
//!
//! Also provides CRT verification entry points for the 47-multiplication
//! tensor module.

use crate::zfractional4::R;
use crate::block_c::{Fiber4, ConfirmState, BlockCResult};
use crate::goertzel::GoertzelBank;
use crate::graph_g3::{self, Edge, GraphState};
use crate::pigment::{Pigment, assign_pigments_g3, pigment_census};
use crate::ternary::{TritWord, RationalClock};

/// Complete pipeline state
pub struct PipelineState {
    pub bank: GoertzelBank,
    pub edges: Vec<Edge>,
    pub n_cortex: usize,
    pub n_total: usize,
    pub pigments: Vec<Pigment>,
    pub confirm: ConfirmState,
    pub clock: RationalClock,
    pub frame_count: u64,
    pub last_trit_word: Option<TritWord>,
    pub locked_count: u64,
}

impl PipelineState {
    pub fn new() -> Self {
        let (edges, n_cortex, n_total) = graph_g3::build_test_graph();
        let pigments = assign_pigments_g3();
        Self {
            bank: GoertzelBank::new(),
            edges,
            n_cortex,
            n_total,
            pigments,
            confirm: ConfirmState::Tentative1,
            clock: RationalClock::new(),
            frame_count: 0,
            last_trit_word: None,
            locked_count: 0,
        }
    }

    /// Process one 120-sample audio frame through the full pipeline.
    /// Returns the pipeline result for this frame.
    pub fn process_frame(&mut self, samples: &[i64]) -> FrameResult {
        self.frame_count += 1;
        self.clock.tick();

        // Step 1: Silence check
        if GoertzelBank::is_silence(samples, 100) {
            return FrameResult {
                dominant_channel: None,
                trit_word: TritWord::new(&vec![0i8; 26]),
                is_silence: true,
                is_locked: false,
                clock_step: self.clock.step,
            };
        }

        // Step 2: Goertzel analysis
        self.bank.analyze_frame(samples);
        let (dom_ch, _energy) = self.bank.dominant_channel();

        // Step 3: Build input fiber with pigment modulation
        let raw_fiber = self.bank.build_input_fiber();
        let root_pigment = &self.pigments[0];
        let modulated_fiber = root_pigment.modulate(&raw_fiber);

        // Step 4: Graph propagation (2 Jacobi sweeps)
        let result = graph_g3::full_pipeline(
            modulated_fiber, 0, &self.edges, self.n_cortex, self.n_total
        );

        // Step 5: Encode as balanced ternary
        let trit_word = TritWord::new(&result.trits);

        // Step 6: Stage 5 confirmation
        let matches_previous = match &self.last_trit_word {
            Some(prev) => prev == &trit_word,
            None => false,
        };
        if matches_previous {
            self.confirm = self.confirm.advance();
        } else {
            self.confirm = ConfirmState::Tentative1;
        }

        let is_locked = self.confirm == ConfirmState::Established;
        if is_locked { self.locked_count += 1; }

        self.last_trit_word = Some(trit_word.clone());

        FrameResult {
            dominant_channel: Some(dom_ch),
            trit_word,
            is_silence: false,
            is_locked,
            clock_step: self.clock.step,
        }
    }

    /// Run a full 336-step clock cycle on repeated frames
    pub fn run_cycle(&mut self, samples: &[i64]) -> CycleResult {
        let mut results = Vec::new();
        for _ in 0..336 {
            results.push(self.process_frame(samples));
        }
        let locked = results.iter().filter(|r| r.is_locked).count();
        let silent = results.iter().filter(|r| r.is_silence).count();
        CycleResult { frame_results: results, locked_frames: locked, silent_frames: silent }
    }

    pub fn status(&self) -> PipelineStatus {
        let census = pigment_census(&self.pigments);
        PipelineStatus {
            frame_count: self.frame_count,
            confirm_state: self.confirm,
            locked_count: self.locked_count,
            clock_step: self.clock.step,
            n_cortex: self.n_cortex,
            n_monopole: self.n_total - self.n_cortex,
            n_edges: self.edges.len(),
            pigment_red: census.red,
            pigment_yellow: census.yellow,
            pigment_white: census.white,
            pigment_black: census.black,
        }
    }
}

#[derive(Debug)]
pub struct FrameResult {
    pub dominant_channel: Option<usize>,
    pub trit_word: TritWord,
    pub is_silence: bool,
    pub is_locked: bool,
    pub clock_step: u32,
}

pub struct CycleResult {
    pub frame_results: Vec<FrameResult>,
    pub locked_frames: usize,
    pub silent_frames: usize,
}

#[derive(Debug)]
pub struct PipelineStatus {
    pub frame_count: u64,
    pub confirm_state: ConfirmState,
    pub locked_count: u64,
    pub clock_step: u32,
    pub n_cortex: usize,
    pub n_monopole: usize,
    pub n_edges: usize,
    pub pigment_red: usize,
    pub pigment_yellow: usize,
    pub pigment_white: usize,
    pub pigment_black: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pipeline_init() {
        let state = PipelineState::new();
        let status = state.status();
        assert_eq!(status.n_cortex, 378);
        assert_eq!(status.n_monopole, 26);
        assert_eq!(status.frame_count, 0);
        assert_eq!(status.locked_count, 0);
    }

    #[test]
    fn test_pipeline_silence() {
        let mut state = PipelineState::new();
        let silent = vec![0i64; 120];
        let result = state.process_frame(&silent);
        assert!(result.is_silence);
        assert!(result.dominant_channel.is_none());
        assert_eq!(result.trit_word.weight(), 0);
    }

    #[test]
    fn test_pipeline_tone() {
        let mut state = PipelineState::new();
        let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..12 { frame.extend_from_slice(&pat10); }

        let result = state.process_frame(&frame);
        assert!(!result.is_silence);
        assert_eq!(result.dominant_channel, Some(0));
        assert_eq!(result.trit_word.len(), 26);
    }

    #[test]
    fn test_pipeline_confirmation_cycle() {
        let mut state = PipelineState::new();
        let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
        let mut frame = Vec::with_capacity(120);
        for _ in 0..12 { frame.extend_from_slice(&pat10); }

        // Process 4 identical frames
        for i in 0..4 {
            let result = state.process_frame(&frame);
            if i >= 3 { // After 3 matching frames, should be locked
                // Note: first frame starts Tentative1, 2nd match → Tentative2, 3rd → Established
                assert!(result.is_locked || i < 3,
                    "Frame {} should eventually lock", i);
            }
        }
        assert_eq!(state.confirm, ConfirmState::Established);
    }

    #[test]
    fn test_pipeline_clock_integration() {
        let mut state = PipelineState::new();
        let frame = vec![0i64; 120]; // silence

        // Process 336 frames (one full clock cycle)
        for _ in 0..336 {
            state.process_frame(&frame);
        }
        assert_eq!(state.frame_count, 336);
        assert!(state.clock.is_cycle_complete());
    }
}
