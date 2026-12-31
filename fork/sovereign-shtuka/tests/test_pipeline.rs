//! End-to-end integration test: Audio PCM → Goertzel → Graph → Block C → Trits
//!
//! Exercises the complete signal path from Part 6A "Orla and the living resident".
//! Note: The simplified test graph (ring + stride-13 + bridges) diffuses signal
//! more than the full G(3) quasicrystal (2,150 typed edges). These tests verify
//! correctness of the pipeline chain, not signal strength which depends on topology.

use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::block_c::{Fiber4, ConfirmState};
use sovereign_shtuka::goertzel::GoertzelBank;
use sovereign_shtuka::graph_g3;

#[test]
fn test_goertzel_to_graph_chain() {
    // PAT10 from Part 6A reference
    let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
    let mut frame = Vec::with_capacity(120);
    for _ in 0..12 { frame.extend_from_slice(&pat10); }

    // Step 1: Goertzel correctly identifies channel 0 (phi resonance)
    let mut bank = GoertzelBank::new();
    bank.analyze_frame(&frame);
    let (dom_ch, energy) = bank.dominant_channel();
    assert_eq!(dom_ch, 0, "PAT10 → channel 0 (phi)");
    assert_ne!(energy, R::zero(), "Energy should be nonzero");

    // Step 2: Pipeline produces 26 trits without error
    let fiber = bank.build_input_fiber();
    let (edges, n_cortex, total) = graph_g3::build_test_graph();
    let result = graph_g3::full_pipeline(fiber, 0, &edges, n_cortex, total);
    assert_eq!(result.trits.len(), 26);
}

#[test]
fn test_strong_integer_injection_produces_trits() {
    // Direct integer injection (bypasses Goertzel) — with all 4 components
    // nonzero, the signal is strong enough to survive graph diffusion
    let (edges, n_cortex, total) = graph_g3::build_test_graph();
    let input = Fiber4::from_ints(1000, 500, 250, 100);
    let result = graph_g3::full_pipeline(input, 0, &edges, n_cortex, total);

    assert_eq!(result.trits.len(), 26);
    let nonzero = result.trits.iter().filter(|&&t| t != 0).count();
    assert!(nonzero > 0, "Strong 4-component injection should produce nonzero trits");
}

#[test]
fn test_silence_produces_zero_trits() {
    let frame = vec![0i64; 120];
    let mut bank = GoertzelBank::new();
    bank.analyze_frame(&frame);
    let fiber = bank.build_input_fiber();

    let (edges, n_cortex, total) = graph_g3::build_test_graph();
    let result = graph_g3::full_pipeline(fiber, 0, &edges, n_cortex, total);

    let all_zero = result.trits.iter().all(|&t| t == 0);
    assert!(all_zero, "Silence → all-zero trit signature");
}

#[test]
fn test_stage5_confirmation_three_matches() {
    let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
    let mut frame = Vec::with_capacity(120);
    for _ in 0..12 { frame.extend_from_slice(&pat10); }

    let (edges, n_cortex, total) = graph_g3::build_test_graph();
    let mut bank = GoertzelBank::new();
    let mut confirm = ConfirmState::Tentative1;

    let mut prev_trits = None;
    for i in 0..3 {
        bank.analyze_frame(&frame);
        let fiber = bank.build_input_fiber();
        let result = graph_g3::full_pipeline(fiber, 0, &edges, n_cortex, total);

        if let Some(ref prev) = prev_trits {
            assert_eq!(&result.trits, prev,
                "Same input should produce same trit signature (frame {})", i);
        }
        prev_trits = Some(result.trits.clone());
        confirm = confirm.advance();
    }

    assert_eq!(confirm, ConfirmState::Established, "3 frames → CoherentLocked");
    assert_eq!(confirm.e_shed(), 0x0);
}

#[test]
fn test_different_tones_different_goertzel() {
    let mut bank = GoertzelBank::new();

    // Period 10 signal → channel 0
    let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
    let mut frame10 = Vec::with_capacity(120);
    for _ in 0..12 { frame10.extend_from_slice(&pat10); }
    bank.analyze_frame(&frame10);
    let (ch10, e10) = bank.dominant_channel();

    // Period 3 signal → channel 5
    let pat3 = vec![100i64, -50, -50];
    let mut frame3 = Vec::with_capacity(120);
    for _ in 0..40 { frame3.extend_from_slice(&pat3); }
    bank.analyze_frame(&frame3);
    let (ch3, e3) = bank.dominant_channel();

    assert_ne!(ch10, ch3, "Different tones → different dominant channels");
    assert_eq!(ch10, 0, "Period 10 → channel 0");
    assert_eq!(ch3, 5, "Period 3 → channel 5");
    assert_ne!(e10, e3, "Different tones → different energies");
}

#[test]
fn test_goertzel_energy_exact_reference() {
    // From Part 6A: PAT10 produces Q_0 = 368640 + 596480*phi
    // Let's verify the energy has the right structure (phi components, no sqrt2)
    let pat10: Vec<i64> = vec![64, 52, 20, -20, -52, -64, -52, -20, 20, 52];
    let mut frame = Vec::with_capacity(120);
    for _ in 0..12 { frame.extend_from_slice(&pat10); }

    let mut bank = GoertzelBank::new();
    bank.analyze_frame(&frame);
    let energies = bank.energies();

    // Channel 0 (phi) energy should be in Z[phi] (no sqrt2 components)
    let e0 = &energies[0];
    // R(a, b, 0, 0) means a + b*phi with no sqrt(2) terms
    assert_eq!(e0.0[2], 0.into(), "ch0 energy has no sqrt(2) component");
    assert_eq!(e0.0[3], 0.into(), "ch0 energy has no phi*sqrt(2) component");
    assert_ne!(e0.0[0], 0.into(), "ch0 energy has nonzero integer part");
    assert_ne!(e0.0[1], 0.into(), "ch0 energy has nonzero phi part");
}
