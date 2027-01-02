#![forbid(unsafe_code)]
//! `shtuka_unified` CLI — Full Unified Zero-Float Verification Suite (`U01..U10`),
//! Real Integer WAV Ingestion (`ingest-wav`), and Deliberative Stdio Engine (`serve-stdio`)!

use num_bigint::BigInt as Z;
use shtuka_unified::body_bridge::{parse_orla_sense_rywk, step_body_sense_tick, BodySenseTick};
use shtuka_unified::disdyakis::DisdyakisShell;
use shtuka_unified::gdual_586::{
    verify_q37_disdyakis_bijection, BlockCMembrane88, GraphGDual586, GDUAL_TOTAL,
};
use shtuka_unified::graph::GraphG3;
use shtuka_unified::model_state::{
    OrderedTransitionKey, SovereignModelState, NO_SIGHT_TAG,
};
use shtuka_unified::orla_resident::{OrlaResident, GrowthTier};
use shtuka_unified::poly_geom_v07::{
    verify_cyclic_rotations_and_j48, ztau_coprocessor, GreatIcoBypassLane, MonopoleGoldenShunt26,
    PolarDualDT62,
};
use shtuka_unified::pp_membrane::verify_pp_vs_can_membrane_flow;
use shtuka_unified::prime_spectrum::{
    classify_prime, hecke_mat4, legendre_odd, splitting_statistics, verify_adaptive_crt_power,
    AdaptiveSplitCrt4, SplitType,
};
use shtuka_unified::rescale::{auto_rescale_rank3, exact_max_bits, unit_mixed, unit_phi, unit_silver};
use shtuka_unified::ring::{fiber_zero, hex32, Fiber, R};
use shtuka_unified::sensory::FRAME_LEN;
use shtuka_unified::sturm::{verify_critical_lock, BiquadPoly};
use shtuka_unified::zfractional4::ZFractional4;
use std::env;
use std::io::{self, BufRead, Write};
use std::path::Path;

fn default_paths() -> (String, String, String) {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data_dir = manifest_dir.join("../sovereign-shtuka/data");
    let g3 = env::var("LOGOS_G3_PATH")
        .unwrap_or_else(|_| data_dir.join("g3_control_2150.json").to_string_lossy().into_owned());
    let q37 = env::var("LOGOS_Q37_PATH")
        .unwrap_or_else(|_| data_dir.join("Q37_poles.json").to_string_lossy().into_owned());
    let grd = env::var("LOGOS_GRD_PATH")
        .unwrap_or_else(|_| data_dir.join("grd.json").to_string_lossy().into_owned());
    (g3, q37, grd)
}

fn default_wav(name: &str) -> std::path::PathBuf {
    if let Ok(root) = env::var("LOGOS_WAV_ROOT") {
        let p = Path::new(&root).join("phonics_wav").join(name);
        if p.exists() { return p; }
        let p2 = Path::new(&root).join("human_fsdd_wav").join(name);
        if p2.exists() { return p2; }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/wav").join(name)
}

fn parse_sight_arg(s: &str) -> Result<[i32; 4], String> {
    let parts: Vec<i32> = s
        .split(',')
        .map(|p| p.trim().parse::<i32>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if parts.len() != 4 {
        return Err("sight must be R,Y,W,K (4 ints)".into());
    }
    Ok([parts[0], parts[1], parts[2], parts[3]])
}

fn run_verify_suite() {
    let (g3_path, q37_path, grd_path) = default_paths();
    println!("========================================================================");
    println!("SHTUKA-UNIFIED v0.7.0 — FULL ZERO-FLOAT VERIFICATION SUITE (U01..U17)");
    println!("========================================================================");

    // U01: Single Canonical Ring R + ZFractional4 exact field K = Q(phi, sqrt(2))
    let x = ZFractional4::new(R::new(3, -7, 2, 5), Z::from(13));
    let x_inv = x.inv();
    assert_eq!(x.mul(&x_inv), ZFractional4::one());
    assert_eq!(ZFractional4::new(R::k(1), Z::from(2)).half_unit_quantize(), 0);
    assert_eq!(ZFractional4::new(R::phi_unit(), Z::from(2)).half_unit_quantize(), 1);
    println!("[PASS] U01: Single canonical ring::R + ZFractional4 field inverses & half-unit dead-band exact");

    // U02: Prime Spectrum Classifier (p=2 fixed!) + Dynamic AdaptiveSplitCrt4 (>180-bit T_47^100!)
    assert_eq!(legendre_odd(5, 2), None);
    assert_eq!(classify_prime(47), SplitType::PartiallySplit2);
    let (ram, split, p5, p2, inert) = splitting_statistics(1000);
    assert_eq!((ram, ram + split + p5 + p2 + inert), (2, 168));
    let t5 = hecke_mat4(5);
    let t47 = hecke_mat4(47);
    let crt = AdaptiveSplitCrt4::for_min_bits(350);
    assert!(crt.modulus_bits() >= 350);
    assert_eq!(crt.mat4_mul(&t5, &t47), crt.mat4_mul(&t47, &t5));
    assert!(verify_adaptive_crt_power(&t47, 100, 350));
    println!(
        "[PASS] U02: PrimeSpectrum (168 primes, p=2 safe, R/47R=F_47^2 x F_47^2) + AdaptiveSplitCrt4 ({}-bit, T_47^100 exact)",
        crt.modulus_bits()
    );

    // U03: Rank-3 Fundamental Unit Rescaler (phi, 1+sqrt(2), phi+sqrt(2)) on >250-bit BigInt (NO i64 truncation!)
    let u1 = unit_phi();
    let u2 = unit_silver();
    let u3 = unit_mixed();
    assert_eq!(u1.value.mul(&u1.inverse), R::one());
    assert_eq!(u2.value.mul(&u2.inverse), R::one());
    assert_eq!(u3.value.mul(&u3.inverse), R::one());
    assert_eq!(u3.value.norm_q(), Z::from(-1));
    let mut big = R::new(3, 2, -1, 1);
    for _ in 0..80 {
        big = big.mul(&u1.value).mul(&u2.value).mul(&u3.value);
    }
    let before_bits = exact_max_bits(&big);
    assert!(before_bits > 250);
    let rescaled = auto_rescale_rank3(&big, 400);
    assert!(rescaled.max_coeff_bits() < 16);
    assert_eq!(rescaled.recover(), big);
    println!(
        "[PASS] U03: Rank-3 UnitRescaler (phi, 1+s2, phi+s2) collapsed {} bits -> {} bits with exact recovery",
        before_bits,
        rescaled.max_coeff_bits()
    );

    // U04: Exact Polar-42 Disdyakis Dodecahedron (26V / 72E / 48 enumerated faces / 144 polar-42 dots / Q37 bijection!)
    let g3 = GraphG3::load_canonical(&g3_path, &q37_path).expect("load canonical Q29/Q37");
    let dd = DisdyakisShell::build_polar_42();
    assert_eq!((dd.vertices.len(), dd.edges.len(), dd.faces.len()), (26, 72, 48));
    assert_eq!(dd.euler_characteristic(), 2);
    assert!(dd.verify_closed_manifold());
    let (n42, n_int) = dd.verify_polar_42_and_convexity();
    assert_eq!((n42, n_int), (144, 48 * 23));
    let (q37_mapped, dd_faces) = verify_q37_disdyakis_bijection(&g3);
    assert_eq!((q37_mapped, dd_faces), (26, 48));
    println!(
        "[PASS] U04: Polar-42 Disdyakis Dodecahedron: 26V/72E/48 real faces (chi=2, 2 faces/edge), 144/144 dot==42, 26/26 Q37 bijection"
    );

    // U05: Canonical 586-Node G_Dual built strictly from grd.json + Q37_poles.json + 6,220 round-trips + Decagon transit!
    let gd = GraphGDual586::build_canonical(&g3, &grd_path).expect("build canonical G_Dual");
    let tsv_sha = gd.canonical_edges_tsv_sha256();
    assert_eq!(
        tsv_sha,
        "976bc872fb37bd7135d498587325452c1a8f56640b2ad12b756587d73e010de3",
        "canonical G_Dual edge list SHA-256 mismatch!"
    );
    let probe: Fiber = [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ];
    let rt = gd.verify_all_6220_roundtrips(&probe);
    assert_eq!(rt, 6220);
    let (grd_n, dd_n, ctx_n) = gd.verify_decagon_to_cortex_transit();
    assert_eq!((grd_n, dd_n, ctx_n), (10, 6, 58));
    println!(
        "[PASS] U05: Canonical G_Dual 586 (sha256={}..): 6,220/6,220 exact round-trips, 62 antipodal Z[phi] centroids, decagon 10->6->58 transit",
        &tsv_sha[..16]
    );

    // U06: Roadmap #1 — Hecke T_5 & T_47 transported commutation across ALL 88/88 monopoles!
    let hecke_ok = gd.verify_hecke_all_88_monopoles(&probe);
    assert_eq!(hecke_ok, 88);
    println!("[PASS] U06: Hecke T_5 & T_47 ([T_p,H]=0, [T_5,T_47]=0, T_47^2=47I, mult -5/+47) verified across ALL 88/88 monopoles!");

    // U07: Roadmap #3 — Full Simultaneous 352x352 BlockCMembrane88 exact fraction-free Schur solve!
    let mem88 = BlockCMembrane88::from_gdual(&gd);
    let mut init_586 = vec![fiber_zero(); GDUAL_TOTAL];
    init_586[0] = probe.clone();
    init_586[404] = [R::new(2, 1, 0, 0), R::new(0, -1, 1, 0), R::new(1, 0, 0, 1), R::k(3)];
    let (prop_586, _class_e) = gd.propagate_two_sweeps(&init_586);
    let sol88 = mem88.schur_solve_all_88(&gd, &prop_586);
    assert_eq!(sol88.zero_residual_verified, 88);
    assert!(sol88.dd_nonzero > 0 && sol88.dt_nonzero > 0);
    println!(
        "[PASS] U07: Full 352x352 BlockCMembrane88 simultaneous Schur solve: 88/88 exact 0 residual (active poles: {} DD + {} DT = {}/88)",
        sol88.dd_nonzero, sol88.dt_nonzero, sol88.nonzero_poles
    );

    // U08: Unified Sturm Critical-Interval Lock on SAME canonical ring::R!
    let cheb4 = BiquadPoly::new(vec![R::one(), R::zero(), R::k(-8), R::zero(), R::k(8)]);
    assert!(verify_critical_lock(&cheb4).locked);
    let bad = BiquadPoly::new(vec![R::k(-5), R::zero(), R::one()]);
    assert!(!verify_critical_lock(&bad).locked);
    println!("[PASS] U08: Exact BigInt Sturm critical-interval lock unified on canonical ring::R");

    // U09: Roadmap #6 — REAL 16-bit & 24-bit Recorded WAV Audio Ingestion -> G_Dual -> 352x352 Block C -> Stage 5!
    let mut model = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load model state");
    let wav_a_p = default_wav("f2_moon.wav");
    let wav_b_p = default_wav("0_george_0.wav");
    let wav_a = wav_a_p.as_path();
    let wav_b = wav_b_p.as_path();
    let sum_a = model.ingest_wav_file(wav_a, None).expect("ingest f2_moon.wav");
    let sum_b = model.ingest_wav_file(wav_b, Some([120, 40, 10, 5])).expect("ingest 0_george_0.wav");
    assert!(sum_a.active_frames > 10 && sum_a.total_block_c_solves == sum_a.active_frames);
    assert!(sum_b.active_frames > 5 && sum_b.total_block_c_solves == sum_b.active_frames);
    println!(
        "[PASS] U09: Real WAV audio -> G_Dual -> 352x352 Block C -> Stage 5: f2_moon ({} active/{} frames, {}Hz {}-bit) + 0_george_0 ({} active/{} frames, {}Hz {}-bit) | lessons={} est, {} pend",
        sum_a.active_frames, sum_a.total_frames, sum_a.sample_rate, sum_a.bits_per_sample,
        sum_b.active_frames, sum_b.total_frames, sum_b.sample_rate, sum_b.bits_per_sample,
        sum_b.established_lessons, sum_b.pending_lessons
    );

    // U10: Q43 Pending 2/3 Cold Restart + Raw Ordered Pair (0->2 vs 2->0) + Quiet Tick (G37/G38/G39) + SHT5 Tamper Guard!
    let mut m2 = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load m2");
    let pat10: [i32; 10] = [640, 520, 200, -200, -520, -640, -520, -200, 200, 520]; // ch 0
    let pat6: [i32; 6] = [1000, 500, -500, -1000, -500, 500]; // ch 2
    let pat4: [i32; 4] = [1000, 0, -1000, 0]; // ch 4
    let mut f0 = [0i32; FRAME_LEN];
    let mut f2 = [0i32; FRAME_LEN];
    let mut f4 = [0i32; FRAME_LEN];
    for i in 0..FRAME_LEN {
        f0[i] = pat10[i % 10];
        f2[i] = pat6[i % 6];
        f4[i] = pat4[i % 4];
    }
    let quiet = [0i32; FRAME_LEN];

    // Feed pattern 0 -> 2 -> 4 twice (reaches pending 2/3 on key (0,2) -> 4) + quiet frame!
    for (idx, fr) in [&f0, &f2, &f4, &quiet, &f0, &f2, &f4].iter().enumerate() {
        let r = m2.step_pcm_frame(idx, fr, None, 100);
        if idx == 3 {
            assert!(r.is_quiet && r.dominant_channel.is_none());
        }
    }
    let key02 = OrderedTransitionKey { prev_ch: 0, curr_ch: 2, sight_tag: NO_SIGHT_TAG };
    let key20 = OrderedTransitionKey { prev_ch: 2, curr_ch: 0, sight_tag: NO_SIGHT_TAG };
    assert_eq!(m2.lessons.get(&key02).map(|l| l.confirms), Some(2), "must be pending 2/3 before save!");
    assert_ne!(key02, key20, "raw pair 0->2 must remain distinct from 2->0");

    // Atomic SHT5 checkpoint save -> cold reload -> verify 2/3 survives -> 3rd occurrence locks 3/3 -> 4th predicts!
    let ckpt = std::env::temp_dir().join("shtuka_unified_u10_test.sht5");
    let h_saved = m2.save_checkpoint(&ckpt).expect("save SHT5");
    let mut m3 = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load m3");
    let h_loaded = m3.load_checkpoint(&ckpt).expect("load SHT5");
    assert_eq!(h_saved, h_loaded);
    assert_eq!(m3.lessons.get(&key02).map(|l| l.confirms), Some(2), "Q43 pending 2/3 must survive cold restart!");
    assert_eq!(m3.total_quiet_ticks, 1);

    // 3rd occurrence commits 3/3; 4th occurrence predicts ch 4 BEFORE reveal!
    m3.step_pcm_frame(7, &f0, None, 100);
    m3.step_pcm_frame(8, &f2, None, 100);
    let r9 = m3.step_pcm_frame(9, &f4, None, 100);
    assert_eq!(r9.pending_confirms_after, 3);
    m3.step_pcm_frame(10, &f0, None, 100);
    m3.step_pcm_frame(11, &f2, None, 100);
    let r12 = m3.step_pcm_frame(12, &f4, None, 100);
    assert_eq!(r12.predicted_before_reveal, Some(4));
    assert_eq!(r12.prediction_correct, Some(true));

    // Verify torn/tampered SHT5 is rejected cleanly!
    let mut raw = std::fs::read(&ckpt).unwrap();
    raw[10] ^= 0xFF;
    std::fs::write(&ckpt, &raw).unwrap();
    assert!(m3.load_checkpoint(&ckpt).is_err(), "tampered SHT5 must be rejected!");
    let _ = std::fs::remove_file(&ckpt);

    println!(
        "[PASS] U10: Q43 pending 2/3 cold SHT5 survival + 0->2 != 2->0 + quiet tick + 4th-frame predict-before-reveal + SHA-256 tamper guard"
    );

    // U11: Aleph A2 "I CAN PP" Exact Zero-Float Z[phi] PURE_PHI vs CAN Membrane & Information-Flow Proof!
    let pp_rep = verify_pp_vs_can_membrane_flow();
    assert_eq!((pp_rep.can_edges, pp_rep.pp_edges, pp_rep.extra_edges), (2150, 3592, 1442));
    assert_eq!((pp_rep.can_isolated, pp_rep.pp_isolated), (26, 0));
    assert_eq!(
        (
            pp_rep.shell_2_plus_phi_both_active,
            pp_rep.shell_2_plus_phi_one_isolate,
            pp_rep.shell_2_plus_phi_two_isolates,
            pp_rep.shell_36_minus_20phi_both_active,
        ),
        (1274, 96, 24, 48)
    );
    assert!(pp_rep.margin_ratio_x100 >= 750);
    assert!(pp_rep.pp_max_over_mean_bp < pp_rep.can_max_over_mean_bp);
    println!(
        "[PASS] U11: Aleph A2 PURE_PHI vs CAN (exact Z[phi]): 3,592 vs 2,150 (+1,442=1274+96+24+48), 0 vs 26 isolates, membrane {}.{:02}x thinner, bottleneck max/mean {}.{:03}x -> {}.{:03}x (more even flow!), pairs 142,506 -> 162,812!",
        pp_rep.margin_ratio_x100 / 100,
        pp_rep.margin_ratio_x100 % 100,
        pp_rep.can_max_over_mean_bp / 1000,
        pp_rep.can_max_over_mean_bp % 1000,
        pp_rep.pp_max_over_mean_bp / 1000,
        pp_rep.pp_max_over_mean_bp % 1000
    );

    // U12: Live Sovereign Body Sensorimotor Bridge (Goethe [R,Y,W,K] JSON + 6 exact chime periods -> G_Dual + 352x352 Block C + Stage 5)!
    let mut body_model = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load body model");
    let sight_gold = parse_orla_sense_rywk(r#"{"schema":"orla-sense/0.1","r":320,"y":610,"w":45,"k":120}"#).unwrap();
    let mut last_body_rec = None;
    for cyc in 0..4 {
        for (k, &per) in [10u8, 8, 6].iter().enumerate() {
            let rec = step_body_sense_tick(
                &mut body_model,
                &BodySenseTick {
                    tick_id: cyc * 3 + k,
                    sight_rywk: Some(sight_gold),
                    chime_period: Some(per),
                },
            );
            assert_eq!(rec.block_c_zero_residual, 88);
            last_body_rec = Some(rec);
        }
    }
    let last_b = last_body_rec.unwrap();
    assert_eq!(last_b.predicted_before_reveal, Some(2));
    assert_eq!(last_b.prediction_correct, Some(true));
    println!(
        "[PASS] U12: Live Sovereign Body Bridge (Goethe [R,Y,W,K] + 6 exact chimes -> G_Dual + 352x352 Block C): 4th-cycle chime predict-before-reveal ch=2 exact!"
    );

    // U13: Locked Orla v0.6.0 Resident (Q1 parallel PP+Q29, Q2 tick-1 cortex-only + feedback shift before sight,
    //      Q3 degree-weighted D_mon + 3-orbit flux + 52-bit mask, Q5 cross-utterance 3/3 + 1-2 vs >=3 quiet, Q6 two-field clash + seq_id dedup)!
    let mut orla = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot blank-slate Orla");
    assert!(orla.observe_only, "Q9.2: blank-slate Orla MUST default to observe_only=true!");
    let mut seq = 1u64;

    // 1. Repeat 0->2->4 THREE times inside ONE single utterance + bridge 2 quiet frames (plosive closure):
    //    MUST NOT reach 3/3 inside a single utterance (Q5.2 & Q5.3)!
    let r_first = orla.step_frame(seq, &f0, 16, None);
    assert_eq!(r_first.tick1_nonzero_poles, 0, "Q2.2: Tick 1 must be cortex-only!");
    assert!(r_first.tick2_nonzero_poles > 0 && r_first.pp_active_sites > 0);
    // Q6.3 idempotent duplicate check on seq=1:
    let r_dup = orla.step_frame(seq, &f0, 16, None);
    assert!(r_dup.duplicate_ignored && orla.clock.total_ticks == 1);
    seq += 1;
    let _ = orla.step_frame(seq, &f2, 16, None); seq += 1;
    let r_u1_hit1 = orla.step_frame(seq, &f4, 16, None); seq += 1;
    let energy_naive = r_u1_hit1.total_pole_energy.clone();
    let energy_bits_naive = r_u1_hit1.total_pole_energy_bits;
    assert_eq!(r_u1_hit1.confirms_after, 1);
    // 2 quiet frames bridged (plosive stop, utterance MUST stay open!)
    let rq1 = orla.step_frame(seq, &quiet, 16, None); seq += 1;
    let rq2 = orla.step_frame(seq, &quiet, 16, None); seq += 1;
    assert!(!rq1.utterance_closed && !rq2.utterance_closed && orla.utterance_id == 1);
    // Repeat 0->2->4 again inside SAME utterance #1 -> confirms MUST stay 1 (NOT 2 or 3!)
    for fr in [&f0, &f2, &f4] {
        let r = orla.step_frame(seq, fr, 16, None);
        seq += 1;
        if fr == &f4 {
            assert_eq!(r.confirms_after, 1, "Q5.2: single utterance repeat MUST NOT advance confirms!");
        }
    }
    // 3 quiet frames close utterance #1 & reset cortex to 0 (Q2.3 & Q5.3)!
    let _ = orla.step_frame(seq, &quiet, 16, None); seq += 1;
    let _ = orla.step_frame(seq, &quiet, 16, None); seq += 1;
    let rq_close = orla.step_frame(seq, &quiet, 16, None); seq += 1;
    assert!(rq_close.utterance_closed && orla.utterance_id == 2);
    assert!(orla.cortex_state.iter().all(|f| f.iter().all(|c| c.is_zero())), "Q2.3: cortex must reset on >=3 quiet!");

    // 2. Feed distinct Utterance #2 and Utterance #3 (each closed by 3 quiet frames) -> reaches 3/3!
    for expected_c in [2u32, 3u32] {
        let _ = orla.step_frame(seq, &f0, 16, None); seq += 1;
        let _ = orla.step_frame(seq, &f2, 16, None); seq += 1;
        let r = orla.step_frame(seq, &f4, 16, None); seq += 1;
        assert_eq!(r.confirms_after, expected_c);
        for _ in 0..3 { let _ = orla.step_frame(seq, &quiet, 16, None); seq += 1; }
    }

    // 3. Utterance #4 (ZERO sight!): Stage 5 feedback bias shifts live crystal response & predicts ch=4 BEFORE reveal!
    let _ = orla.step_frame(seq, &f0, 16, None); seq += 1;
    let _ = orla.step_frame(seq, &f2, 16, None); seq += 1;
    let r_u4 = orla.step_frame(seq, &f4, 16, None); seq += 1;
    assert!(r_u4.stage5_feedback_applied, "Q2.3: Stage 5 feedback bias must fire on 4th encounter!");
    assert_eq!(r_u4.predicted_before_reveal, Some(4));
    assert_eq!(r_u4.prediction_correct, Some(true));
    assert_eq!(r_u4.e_shed, 0x0);
    assert!(
        r_u4.total_pole_energy != energy_naive,
        "Q2.3: Stage-5 top-down feedback must measurably shift exact live crystal pole energy before sight!"
    );
    // Close utterance #4 cleanly
    for _ in 0..3 { let _ = orla.step_frame(seq, &quiet, 16, None); seq += 1; }

    // 4. Q6.1 Two-field clash telemetry test: inject contradiction (0->2->0) then clean repeat (0->2->4)!
    let _ = orla.step_frame(seq, &f0, 16, None); seq += 1;
    let _ = orla.step_frame(seq, &f2, 16, None); seq += 1;
    let r_clash = orla.step_frame(seq, &f0, 16, None); seq += 1; // contradicts predicted 4!
    assert!(r_clash.last_encounter_clash > 0 && r_clash.lifetime_clash_count >= 1);
    for _ in 0..3 { let _ = orla.step_frame(seq, &quiet, 16, None); seq += 1; }
    // Verify Tier-1 lag expanded cleanly on ambiguity (Q6.2)
    assert!(matches!(orla.growth_tier, GrowthTier::LagExpanded(_)) && orla.active_lag >= 3);
    println!(
        "[PASS] U13: Orla v0.6.0 Q1-Q6 laws: Tick1=0 poles, PP parallel ({} active/{} iso), 1-utt locked@1/3, 3-utt->3/3 + Port-0 feedback shift ({}b->{}b) + 2-field clash + Tier-1 lag={} + seq_id dedup!",
        r_first.pp_active_sites, r_first.pp_isolates_excited, energy_bits_naive, r_u4.total_pole_energy_bits, orla.active_lag
    );

    // U14: Q5.4 Cross-Modal Grounding + Swapped-Position Negative Control on REAL 24-bit WAV Audio!
    let mut orla_cm = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot blank-slate Orla CM");
    let wav_moon_p = default_wav("f2_moon.wav");
    let wav_cat_p = default_wav("f2_cat.wav");
    let wav_moon = wav_moon_p.as_path();
    let wav_cat = wav_cat_p.as_path();
    let sight_moon = [320, 610, 45, 120];
    let sight_cat = [40, 20, 15, 780];
    let moon_tag = shtuka_unified::model_state::encode_goethe_sight(Some(sight_moon));
    let cat_tag = shtuka_unified::model_state::encode_goethe_sight(Some(sight_cat));
    let mut last_moon_mask = 0u64;
    // 3 distinct utterances each (cross-utterance 3/3 lock!)
    for _ in 0..3 {
        let (_, _, _, u_m) = orla_cm.observe_wav_utterance(wav_moon, Some(sight_moon)).expect("moon utt");
        last_moon_mask = u_m.expect("moon utt record").summary_trit_mask_52;
        orla_cm.observe_wav_utterance(wav_cat, Some(sight_cat)).expect("cat utt");
    }
    // Verify Level-2 whole-utterance cross-modal grounding BEFORE 4th take:
    //   (moon_mask52, sight_moon) is established (3/3), while swapped (moon_mask52, sight_cat) is strictly absent (0)!
    let pre_match_utt_confirms = orla_cm.utterance_memory.get(&(last_moon_mask, moon_tag)).map(|x| x.1).unwrap_or(0);
    let pre_swap_utt_confirms = orla_cm.utterance_memory.get(&(last_moon_mask, cat_tag)).map(|x| x.1).unwrap_or(0);
    assert_eq!(pre_match_utt_confirms, 3, "matched (f2_moon, Gold) must lock 3/3 at whole-utterance level!");
    assert_eq!(pre_swap_utt_confirms, 0, "swapped (f2_moon, Dark) MUST have 0 whole-utterance locks!");

    // 4th take MATCHED vs SWAPPED-POSITION CONTROL (landmark predict-before-reveal):
    let clashes_before_match = orla_cm.lifetime_clash_count;
    let (_, pred_match, ok_match, _) = orla_cm.observe_wav_utterance(wav_moon, Some(sight_moon)).expect("moon matched");
    let clashes_during_match = orla_cm.lifetime_clash_count - clashes_before_match;
    let clashes_before_swap = orla_cm.lifetime_clash_count;
    let (_, pred_swap, ok_swap, _) = orla_cm.observe_wav_utterance(wav_moon, Some(sight_cat)).expect("moon swapped");
    let clashes_during_swap = orla_cm.lifetime_clash_count - clashes_before_swap;
    assert!(
        pred_match >= 4 && ok_match == pred_match,
        "matched audio+sight must predict 100% exact on locked landmarks: {}/{}", ok_match, pred_match
    );
    assert!(
        ok_swap < ok_match && ok_swap * 2 <= pred_swap && clashes_during_swap > clashes_during_match,
        "swapped-position control must fail to lock & clash: swap={}/{} (clashes={}) vs match={}/{} (clashes={})",
        ok_swap, pred_swap, clashes_during_swap, ok_match, pred_match, clashes_during_match
    );
    println!(
        "[PASS] U14: Q5.4 Cross-Modal Grounding + Swapped Control (24-bit WAV): matched f2_moon+Gold = {}/{} exact (utt=3/3, clashes={}) | swapped f2_moon+Dark = {}/{} (utt=0/3, clashes={})!",
        ok_match, pred_match, clashes_during_match, ok_swap, pred_swap, clashes_during_swap
    );

    // U15: Atomic ORL6 Checkpoint Save + Backward-Compatible Reload + SHA-256 Receipt!
    let orl_ckpt = std::env::temp_dir().join("orla_v07_u15_test.orl6");
    let orl_sha = orla_cm.save_orl6(&orl_ckpt).expect("save ORL6");
    assert_eq!(orl_sha.len(), 64);
    let mut orla_v6_reload = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot reload");
    let orl_reload_sha = orla_v6_reload.load_orl(&orl_ckpt).expect("backward-compat load ORL6");
    assert_eq!(orl_sha, orl_reload_sha);
    assert_eq!(orla_v6_reload.lessons.len(), orla_cm.lessons.len());
    let _ = std::fs::remove_file(&orl_ckpt);
    println!(
        "[PASS] U15: Atomic ORL6 checkpoint save + backward-compatible reload (sha256={}.., {} utts, {} lessons, Port-0 rescaled={}b)",
        &orl_sha[..16], orla_cm.completed_utterances.len(), orla_cm.lessons.len(), r_u4.port0_rescaled_bits
    );

    // U16: Phase 1 — Live Runtime Multi-Scale Mesh Unfolding (404 -> 432 -> 1,316 -> 404) inside OrlaResident + ORL7 Cold Survival!
    let mut orla_ms = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot Orla multi-scale");
    let mut ms_seq = 1u64;
    // Seed active cortex state on base 404
    let r404 = orla_ms.step_frame(ms_seq, &f0, 16, None); ms_seq += 1;
    assert_eq!((r404.active_node_count, r404.unfolded_block_c_verified), (404, 26));
    assert_eq!(orla_ms.verify_current_mesh_isometry(), 404);

    // Promote live -> Tier-2 LocalUnfold432 on canonical deg-11 pole 402 (index 24): 404 + 6 + 22 = 432!
    let n_t2 = orla_ms.promote_to_local_unfold(24);
    assert_eq!(n_t2, 432, "Tier-2 unfold of deg-11 pole 402 must yield exact 432 nodes!");
    assert_eq!(orla_ms.verify_current_mesh_isometry(), 404);
    let r432 = orla_ms.step_frame(ms_seq, &f2, 16, None); ms_seq += 1;
    assert_eq!(r432.growth_tier, GrowthTier::LocalUnfold432);
    assert_eq!(r432.active_node_count, 432);
    assert_eq!(r432.tick1_nonzero_poles, 0, "Tier-2 Tick-1 must keep poles at 0!");
    assert_eq!(r432.unfolded_block_c_verified, 32, "25 base poles + 7 unfolded pole-402 sectors = 32!");

    // Promote live -> Tier-3 FullInflation1316 (full 1,316-node / 9,182-edge G(4) + 728x728 Block C!)
    let n_t3 = orla_ms.promote_to_full_g4();
    assert_eq!(n_t3, 1316);
    assert_eq!(orla_ms.verify_current_mesh_isometry(), 404);
    let r1316 = orla_ms.step_frame(ms_seq, &f4, 16, None); ms_seq += 1;
    assert_eq!(r1316.growth_tier, GrowthTier::FullInflation1316);
    assert_eq!(r1316.active_node_count, 1316);
    assert_eq!(r1316.tick1_nonzero_poles, 0, "G(4) Tick-1 must keep all 182 poles at 0!");
    assert_eq!(r1316.unfolded_block_c_verified, 182, "G(4) 728x728 Block C must verify 182/182 zero residual!");
    assert!(r1316.tick2_nonzero_poles > 0 && r1316.total_pole_energy > Z::from(0));

    // Atomic ORL7 save -> cold reload at live Tier-3 1,316 scale -> deterministic continuation + tamper guard!
    let orl7_path = std::env::temp_dir().join("orla_v07_u16_test.orl7");
    let orl7_sha_saved = orla_ms.save_orl7(&orl7_path).expect("save ORL7");
    let mut orla_ms_cold = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot cold ORL7");
    let orl7_sha_loaded = orla_ms_cold.load_orl(&orl7_path).expect("load ORL7");
    assert_eq!(orl7_sha_saved, orl7_sha_loaded);
    assert_eq!(orla_ms_cold.growth_tier, GrowthTier::FullInflation1316);
    assert_eq!(orla_ms_cold.active_node_count, 1316);
    assert_eq!(orla_ms_cold.verify_current_mesh_isometry(), 404);
    let r1316_live = orla_ms.step_frame(ms_seq, &f0, 16, None);
    let r1316_cold = orla_ms_cold.step_frame(ms_seq, &f0, 16, None);
    assert_eq!(r1316_live.trit_mask_52, r1316_cold.trit_mask_52);
    assert_eq!(r1316_live.total_pole_energy, r1316_cold.total_pole_energy);

    // Tamper check on ORL7
    let mut bad_orl7 = std::fs::read(&orl7_path).unwrap();
    bad_orl7[12] ^= 0xAA;
    std::fs::write(&orl7_path, &bad_orl7).unwrap();
    assert!(orla_ms_cold.load_orl(&orl7_path).is_err(), "tampered ORL7 must be rejected!");
    let _ = std::fs::remove_file(&orl7_path);

    // Deflate live 1,316 -> base 404 cleanly via pi_* and verify exact continuation!
    let n_def = orla_ms.deflate_to_base_404();
    assert_eq!(n_def, 404);
    assert_eq!(orla_ms.verify_current_mesh_isometry(), 404);
    println!(
        "[PASS] U16: Live Runtime Unfolding 404->432(32 blkC)->1,316(182/182 728x728 blkC)->404 | pi_* o pi^* = id (404/404) | cold ORL7 parity sha256={}..",
        &orl7_sha_saved[..16]
    );

    // U17: Phase 2 — Verified Pure-Z[phi] Geometry & Segregated Z[tau] Coprocessor!
    let (rot_ok, j48_ok) = verify_cyclic_rotations_and_j48();
    assert_eq!((rot_ok, j48_ok), (4, 48));
    let dt62 = PolarDualDT62::build_exact_lcm66();
    let (dt_faces, dt_inc, dt_int) = dt62.verify_against_canonical_grd(&gd.grd_coords);
    assert_eq!((dt_faces, dt_inc, dt_int), (62, 360, 62 * 120 - 360));
    let edges_before_bypass = gd.edges.len();
    let bypass = GreatIcoBypassLane::build_from_gdual(&gd, true);
    let brep = bypass.verify_diameter_compression(&gd);
    assert_eq!(gd.edges.len(), edges_before_bypass, "G_Dual canonical edges must stay untouched!");
    let shunt26 = MonopoleGoldenShunt26::from_polar42_dd();
    let shunt_steps = shunt26.verify_contraction(12);
    assert_eq!(shunt_steps, 12);
    let ztau_checked = ztau_coprocessor::verify_ztau_coprocessor();
    assert_eq!(ztau_checked, 1331);
    println!(
        "[PASS] U17: Pure-Z[phi] & Z[tau] Upgrades: 2R_1..4 + J_48(48/48) | DT62 lcm=66 polar-dual 62/62 (360 exact C=330+330phi hits, 7,080 strict) | GreatIco 30-chord bypass diam 15->4 (avg {}/{}) | L_mono P_mono 12-step exact contraction | Z[tau] isolated kernel 1,331/1,331!",
        brep.bypass_avg_num, brep.bypass_avg_den
    );

    println!("========================================================================");
    println!("SHTUKA-UNIFIED v0.7.0: ALL 17/17 UNIFIED ZERO-FLOAT GATES PASSED!");
    println!("  digest={}..", &hex32(&gd.grd_digest)[..16]);
    println!("========================================================================");
}

fn run_ingest_wav(args: &[String]) {
    let wav = Path::new(&args[2]);
    let mut ckpt_opt: Option<String> = None;
    let mut sight_opt: Option<[i32; 4]> = None;
    let mut i = 3usize;
    while i < args.len() {
        if args[i] == "--ckpt" && i + 1 < args.len() {
            ckpt_opt = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--sight" && i + 1 < args.len() {
            sight_opt = Some(parse_sight_arg(&args[i + 1]).expect("parse --sight"));
            i += 2;
        } else {
            i += 1;
        }
    }
    let (g3_path, q37_path, grd_path) = default_paths();
    let mut model = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load model");
    if let Some(ref c) = ckpt_opt {
        let p = Path::new(c);
        if p.exists() {
            model.load_checkpoint(p).expect("load existing ckpt");
        }
    }
    let s = model.ingest_wav_file(wav, sight_opt).expect("ingest wav");
    let ckpt_sha = if let Some(ref c) = ckpt_opt {
        model.save_checkpoint(Path::new(c)).expect("save ckpt")
    } else {
        s.state_digest.clone()
    };
    println!(
        "{{\"ok\":true,\"wav\":\"{}\",\"sample_rate\":{},\"bits\":{},\"frames\":{},\"active_frames\":{},\"quiet_frames\":{},\"block_c_88_solves\":{},\"predictions\":{},\"correct\":{},\"established_lessons\":{},\"pending_lessons\":{},\"clock_ticks\":{},\"tick_336\":{},\"state_sha256\":\"{}\"}}",
        wav.display(),
        s.sample_rate, s.bits_per_sample, s.total_frames, s.active_frames, s.quiet_frames,
        s.total_block_c_solves, s.predictions_made, s.predictions_correct,
        s.established_lessons, s.pending_lessons, s.clock_total_ticks, s.clock_tick_336, ckpt_sha
    );
}

/// Deliberative stdio JSON-lines interface (`serve-stdio`) for Hermes-loop / multi-seat control:
/// Commands (one per line):
///   `WAV <path> [R,Y,W,K]`  -> ingest real WAV through G_Dual + 352x352 Block C + Stage 5
///   `PAT <0|2|4|quiet> [R,Y,W,K]` -> step exact canonical test waveform frame
///   `STATUS` -> report full model state metrics & SHA-256
///   `SAVE <path>` -> atomic SHT5 checkpoint
///   `QUIT` -> exit cleanly
fn run_serve_stdio(args: &[String]) {
    let (g3_path, q37_path, grd_path) = default_paths();
    let mut model = SovereignModelState::load(&g3_path, &q37_path, &grd_path).expect("load model");
    if args.len() >= 4 && args[2] == "--ckpt" {
        let p = Path::new(&args[3]);
        if p.exists() {
            let _ = model.load_checkpoint(p);
        }
    }
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut step_idx = 0usize;
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l.trim().to_string(),
            Err(_) => break,
        };
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts[0] {
            "QUIT" => {
                let _ = writeln!(stdout, "{{\"ok\":true,\"event\":\"quit\",\"ticks\":{}}}", model.clock.total_ticks);
                let _ = stdout.flush();
                break;
            }
            "STATUS" => {
                let est = model.lessons.values().filter(|l| l.confirms >= 3).count();
                let pend = model.lessons.values().filter(|l| l.confirms > 0 && l.confirms < 3).count();
                let _ = writeln!(
                    stdout,
                    "{{\"ok\":true,\"ticks\":{},\"tick_336\":{},\"commits\":{},\"quiet_ticks\":{},\"predictions\":{},\"correct\":{},\"established\":{},\"pending\":{},\"state_sha256\":\"{}\"}}",
                    model.clock.total_ticks, model.clock.tick_336, model.total_commits,
                    model.total_quiet_ticks, model.total_predictions, model.correct_predictions,
                    est, pend, model.state_digest_hex()
                );
            }
            "SAVE" if parts.len() >= 2 => {
                match model.save_checkpoint(Path::new(parts[1])) {
                    Ok(h) => { let _ = writeln!(stdout, "{{\"ok\":true,\"saved\":\"{}\",\"sha256\":\"{}\"}}", parts[1], h); }
                    Err(e) => { let _ = writeln!(stdout, "{{\"ok\":false,\"error\":\"{}\"}}", e); }
                }
            }
            "WAV" if parts.len() >= 2 => {
                let sight = if parts.len() >= 3 { parse_sight_arg(parts[2]).ok() } else { None };
                match model.ingest_wav_file(Path::new(parts[1]), sight) {
                    Ok(s) => {
                        let _ = writeln!(
                            stdout,
                            "{{\"ok\":true,\"verdict\":\"advance\",\"active_frames\":{},\"quiet_frames\":{},\"block_c_88_solves\":{},\"established\":{},\"pending\":{},\"ticks\":{},\"state_sha256\":\"{}\"}}",
                            s.active_frames, s.quiet_frames, s.total_block_c_solves,
                            s.established_lessons, s.pending_lessons, s.clock_total_ticks, s.state_digest
                        );
                    }
                    Err(e) => { let _ = writeln!(stdout, "{{\"ok\":false,\"verdict\":\"quarantine\",\"error\":\"{}\"}}", e); }
                }
            }
            "PAT" if parts.len() >= 2 => {
                let sight = if parts.len() >= 3 { parse_sight_arg(parts[2]).ok() } else { None };
                let mut buf = [0i32; FRAME_LEN];
                match parts[1] {
                    "0" => {
                        let p = [640, 520, 200, -200, -520, -640, -520, -200, 200, 520];
                        for i in 0..FRAME_LEN { buf[i] = p[i % 10]; }
                    }
                    "2" => {
                        let p = [1000, 500, -500, -1000, -500, 500];
                        for i in 0..FRAME_LEN { buf[i] = p[i % 6]; }
                    }
                    "4" => {
                        let p = [1000, 0, -1000, 0];
                        for i in 0..FRAME_LEN { buf[i] = p[i % 4]; }
                    }
                    "quiet" => {}
                    other => {
                        let _ = writeln!(stdout, "{{\"ok\":false,\"verdict\":\"quarantine\",\"error\":\"unknown pattern {}\"}}", other);
                        let _ = stdout.flush();
                        continue;
                    }
                }
                let rec = model.step_pcm_frame(step_idx, &buf, sight, 100);
                step_idx += 1;
                let _ = writeln!(
                    stdout,
                    "{{\"ok\":true,\"verdict\":\"{}\",\"quiet\":{},\"ch\":{},\"pred\":{},\"pred_ok\":{},\"confirms\":{},\"block_c_zero_res\":{},\"nonzero_poles_88\":{},\"ticks\":{},\"tick_336\":{}}}",
                    rec.verdict.as_str(),
                    rec.is_quiet,
                    rec.dominant_channel.map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
                    rec.predicted_before_reveal.map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
                    rec.prediction_correct.map(|b| b.to_string()).unwrap_or_else(|| "null".into()),
                    rec.pending_confirms_after,
                    rec.block_c_zero_residual,
                    rec.nonzero_poles_88,
                    rec.clock_total_ticks,
                    rec.clock_tick_336
                );
            }
            other => {
                let _ = writeln!(stdout, "{{\"ok\":false,\"error\":\"unknown command {}\"}}", other);
            }
        }
        let _ = stdout.flush();
    }
}

fn run_orla_blank_observe(args: &[String]) {
    let (g3_path, q37_path, _grd_path) = default_paths();
    let mut orla = OrlaResident::new_blank_slate(&g3_path, &q37_path).expect("boot blank-slate Orla");
    let mut ckpt_opt: Option<String> = None;
    let mut sight_opt: Option<[i32; 4]> = None;
    let mut wavs: Vec<String> = Vec::new();
    let mut i = 2usize;
    while i < args.len() {
        if args[i] == "--ckpt" && i + 1 < args.len() {
            ckpt_opt = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--sight" && i + 1 < args.len() {
            sight_opt = Some(parse_sight_arg(&args[i + 1]).expect("parse --sight"));
            i += 2;
        } else {
            wavs.push(args[i].clone());
            i += 1;
        }
    }
    println!(
        "{{\"event\":\"orla_blank_boot\",\"version\":\"0.6.0\",\"observe_only\":{},\"q29_edges\":{},\"pp_edges\":{},\"initial_lessons\":0}}",
        orla.observe_only, orla.g3.edges.len(), orla.pp_graph.edges.len()
    );
    for (idx, w) in wavs.iter().enumerate() {
        let (active, preds, ok, utt_opt) = orla.observe_wav_utterance(Path::new(w), sight_opt).expect("observe wav");
        let (flux, mask52) = utt_opt
            .map(|u| (u.summary_orbit_flux, u.summary_trit_mask_52))
            .unwrap_or(([0, 0, 0], 0));
        let est = orla.lessons.values().filter(|l| l.confirms >= 3).count();
        let pend = orla.lessons.values().filter(|l| l.confirms > 0 && l.confirms < 3).count();
        println!(
            "{{\"event\":\"utterance_observed\",\"utt\":{},\"wav\":\"{}\",\"active_frames\":{},\"preds\":{},\"correct\":{},\"established\":{},\"pending\":{},\"orbit_flux\":[{},{},{}],\"trit_mask_52\":\"0x{:013x}\",\"last_clash\":{},\"lifetime_clash\":{},\"active_lag\":{},\"clock_ticks\":{}}}",
            idx + 1, w, active, preds, ok, est, pend,
            flux[0], flux[1], flux[2], mask52,
            orla.last_encounter_clash, orla.lifetime_clash_count, orla.active_lag, orla.clock.total_ticks
        );
    }
    if let Some(ref c) = ckpt_opt {
        let sha = orla.save_orl6(Path::new(c)).expect("save ORL6");
        println!("{{\"event\":\"orl6_saved\",\"path\":\"{}\",\"sha256\":\"{}\"}}", c, sha);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 3 && args[1] == "ingest-wav" {
        run_ingest_wav(&args);
    } else if args.len() >= 2 && args[1] == "serve-stdio" {
        run_serve_stdio(&args);
    } else if args.len() >= 3 && args[1] == "orla-observe-blank" {
        run_orla_blank_observe(&args);
    } else {
        run_verify_suite();
    }
}
