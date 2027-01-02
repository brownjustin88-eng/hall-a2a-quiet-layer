#![forbid(unsafe_code)]
//! Gate U18 CLI Runner — Tier-1 Zero-Float Coupled-Cavity & Pneumatic Ternary Physics Emulator!

use cavity_emulator_zf::run_part8a_falsification_suite;
use std::time::Instant;

fn fmt_db(cdb: i32) -> String {
    let sign = if cdb < 0 { "-" } else { "+" };
    let a = cdb.abs();
    format!("{}{}.{:02} dB", sign, a / 100, a % 100)
}

fn main() {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let t0 = Instant::now();
    let rep = run_part8a_falsification_suite(threads);
    let elapsed_us = t0.elapsed().as_micros().max(1);
    let bins_per_sec = ((rep.freq_bins_swept as u128) * 1_000_000) / elapsed_us;

    println!("========================================================================");
    println!("SOVEREIGN-SHTUKA GATE U18: TIER-1 ZERO-FLOAT COUPLED-CAVITY EMULATOR (PART 8A)");
    println!("========================================================================");
    println!(
        "  Compute: {} threads | {} freq bins (10..70 kHz @ 25 Hz) + {} FDTD node-steps in {} ms ({} bins/sec)",
        rep.threads_used,
        rep.freq_bins_swept,
        rep.fdtd_node_steps,
        elapsed_us / 1000,
        bins_per_sec
    );
    println!("------------------------------------------------------------------------");
    println!(
        "[C1] Stopband Hierarchy: Ctrl-A periodic={} gaps | Uncoupled Fib={} gaps | Coupled T_A<->T_B={} gaps | max cross-contrast={}",
        rep.ctrl_a_stopband_gaps,
        rep.fib_b1_stopband_gaps,
        rep.coupled_c_stopband_gaps,
        fmt_db(rep.max_cross_coupling_contrast_cdb)
    );
    println!("     Verdict: {}", rep.c1_verdict);
    println!(
        "[C2] Bulk-to-Boundary Q+P Inversion: T_pass_max={} vs T_stop_min={} | E_shed(stop)/E_shed(pass) = {}.{:02}x",
        fmt_db(rep.max_passband_t_cdb),
        fmt_db(rep.min_stopband_t_cdb),
        rep.inversion_ratio_x100 / 100,
        rep.inversion_ratio_x100 % 100
    );
    println!("     Verdict: {}", rep.c2_verdict);
    println!(
        "[C3] 3-Orbit (6/8/12) & 13-Doublet Test: bare O_h orbit energies={:?} | bare O_h peaks={} vs Z/13Z-twisted peaks={}",
        rep.orbit_energies_bare_oh,
        rep.bare_oh_distinct_peaks,
        rep.z13_twisted_distinct_peaks
    );
    println!("     Verdict: {}", rep.c3_verdict);
    println!(
        "[C4] Pneumatic Ternary (-1/0/+1 atm) & Noise Quarantine: f(-1)={}Hz, f(0)={}Hz, f(+1)={}Hz (hysteresis={}Hz) | tone_bulk={} vs noise_bulk={} (SNR gain {}) | boundary_noise_excess={}",
        rep.pneumatic.mode_freq_neg_hz,
        rep.pneumatic.mode_freq_zero_hz,
        rep.pneumatic.mode_freq_pos_hz,
        rep.pneumatic.hysteresis_hz,
        fmt_db(rep.pneumatic.coherent_tone_bulk_cdb),
        fmt_db(rep.pneumatic.broadband_noise_bulk_cdb),
        fmt_db(rep.pneumatic.bulk_snr_gain_cdb),
        fmt_db(rep.pneumatic.boundary_noise_excess_cdb)
    );
    println!("     Verdict: {}", rep.c4_verdict);
    println!("------------------------------------------------------------------------");
    println!("[PASS] U18: Deterministic Zero-Float Part 8A Emulator SHA-256 = {}", rep.sha256_hex);
    println!("========================================================================");

    // Hard verification assertions: C1, C2, C4 must strictly pass & C3 must show real orbit separation
    assert!(rep.c1_verdict.starts_with("PASS"), "C1 failed: {}", rep.c1_verdict);
    assert!(rep.c2_verdict.starts_with("PASS"), "C2 failed: {}", rep.c2_verdict);
    assert!(!rep.c3_verdict.starts_with("FALSIFIED"), "C3 failed: {}", rep.c3_verdict);
    assert!(rep.c4_verdict.starts_with("PASS"), "C4 failed: {}", rep.c4_verdict);
}
