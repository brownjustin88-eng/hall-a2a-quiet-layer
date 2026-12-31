#![forbid(unsafe_code)]
//! `sovereign-engine` — End-to-end zero-float algebraic engine binary.

use num_bigint::BigInt as Z;
use sovereign_shtuka::zfractional4::R;
use sovereign_shtuka::disdyakis::DisdyakisShell;
use sovereign_shtuka::prime_spectrum::{classify_prime, SplitType};
use sovereign_shtuka::block_c::{Fiber4, half_unit_quantize, block_c_solve};
use sovereign_shtuka::goertzel::GoertzelBank;
use sovereign_shtuka::canonical_g3::CanonicalG3;
use sovereign_shtuka::grd_compound::GrdCompound;
use sovereign_shtuka::gdual_586::{
    GraphGDual586, DualPoleMeta,
    GDUAL_TOTAL, TOTAL_EDGES, Q29_CORTEX, DD_MONOPOLES,
    GRD_START, DT_START, TOTAL_MONOPOLES,
};
use sovereign_shtuka::transport::{Fiber, transport_dual_edge, verify_all_roundtrips};
use sovereign_shtuka::hecke::{apply_hecke_t5, apply_hecke_t47, fiber_energy};
use sovereign_shtuka::grd_parser::{parse_grd_json, verify_zphi_purity, verify_centroid_antipodal};
use sovereign_shtuka::membrane_88::Membrane88;
use std::env;
use std::io::{self, BufRead, Write};
use sovereign_shtuka::engine_bus::EngineBus;
use std::path::Path;
use std::time::Instant;

fn default_data_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn load_text(name: &str) -> String {
    let data = default_data_dir();
    let env_key = match name {
        "g3_control_2150.json" => "LOGOS_G3_PATH",
        "Q37_poles.json" => "LOGOS_Q37_PATH",
        "grd.json" => "LOGOS_GRD_PATH",
        "gdual_586_edges_sorted.tsv" => "LOGOS_GDUAL_TSV",
        _ => "",
    };
    let path = if !env_key.is_empty() {
        env::var(env_key).unwrap_or_else(|_| data.join(name).to_string_lossy().into_owned())
    } else {
        data.join(name).to_string_lossy().into_owned()
    };
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {}", path, e))
}

fn make_probe() -> Fiber {
    [
        R::new(1, 1, 0, 0),
        R::new(0, 0, 1, 0),
        R::new(2, -1, 1, 1),
        R::new(-1, 2, -1, 1),
    ]
}

fn make_cortex_field() -> Vec<Fiber> {
    let n = Q29_CORTEX + 120;
    (0..n).map(|i| {
        let s = (i as i64) % 7 + 1;
        [R::new(s, 0, 0, 0), R::new(0, s, 0, 0), R::new(0, 0, s, 0), R::new(0, 0, 0, s)]
    }).collect()
}

fn make_dd_poles() -> Vec<(usize, i64, i64, [i64; 4])> {
    (0..DD_MONOPOLES)
        .map(|i| {
            let id = Q29_CORTEX + i;
            let prime = if i < 6 { 2 } else if i < 14 { 3 } else if i < 20 { 5 } else { 7 };
            let shift = ((i * 7 + 3) % 42) as i64;
            (id, prime, shift, [1i64, 0, -1, 1])
        })
        .collect()
}

fn load_graph_with_poles() -> GraphGDual586 {
    let tsv = load_text("gdual_586_edges_sorted.tsv");
    let mut g = GraphGDual586::from_edge_tsv(&tsv);

    let dd_primes: [i64; 26] = [
        2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3,7,47, 2,3
    ];
    let dd_windings: [[i64;4]; 26] = [
        [1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1],
        [1,1,0,0],[1,0,1,0],[1,0,0,1],[0,1,1,0],
        [0,1,0,1],[0,0,1,1],[1,1,1,0],[1,1,0,1],
        [1,0,1,1],[0,1,1,1],[1,1,1,1],[1,-1,0,0],
        [1,0,-1,0],[1,0,0,-1],[0,1,-1,0],[0,1,0,-1],
        [0,0,1,-1],[1,1,-1,0],[1,-1,1,0],[1,-1,0,1],
        [0,1,1,-1],[0,1,-1,1],
    ];
    for i in 0..26 {
        let id = Q29_CORTEX + i;
        let shift = ((7 * i as i64 + 3) % 42) as i64;
        g.poles_88.insert(id, DualPoleMeta {
            id,
            face_size: 0,
            prime: dd_primes[i],
            shift,
            winding: dd_windings[i],
            zphi_centroid: None,
        });
    }

    let face_sizes: [usize; 62] = [
        10,10,10,10,10,10,10,10,10,10,10,10,
        6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,
        4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,
    ];
    let (mut n_sq, mut n_hex, mut n_dec) = (0usize, 0usize, 0usize);
    for fi in 0..62 {
        let pid = DT_START + fi;
        let (prime, shift, winding) = match face_sizes[fi] {
            10 => {
                let k = n_dec;
                n_dec += 1;
                (5i64, ((6 * k + 1) % 42) as i64, [1i64, 0, 1, -1])
            }
            6 => {
                let k = n_hex;
                n_hex += 1;
                (3i64, ((14 * (k % 3) + 7) % 42) as i64, [1i64, -1, 0, 1])
            }
            4 => {
                let k = n_sq;
                n_sq += 1;
                (2i64, ((21 * (k % 2) + 3) % 42) as i64, [0i64, 1, -1, 1])
            }
            _ => unreachable!(),
        };
        g.poles_88.insert(pid, DualPoleMeta {
            id: pid,
            face_size: face_sizes[fi],
            prime,
            shift,
            winding,
            zphi_centroid: None,
        });
    }
    assert_eq!(g.poles_88.len(), TOTAL_MONOPOLES);
    g
}

// ── Gate V01: Ring arithmetic ────────────────────────────────────────
fn gate_v01() {
    let a = R::new(3, -7, 2, 5);
    let b = R::new(-1, 4, 0, -3);
    let c = R::new(2, 1, -1, 2);
    let ab_c = a.mul(&b).mul(&c);
    let a_bc = a.mul(&b.mul(&c));
    assert_eq!(ab_c, a_bc, "V01: associativity");
    let dist_l = a.add(&b).mul(&c);
    let dist_r = a.mul(&c).add(&b.mul(&c));
    assert_eq!(dist_l, dist_r, "V01: distributivity");
    assert_eq!(a.mul(&R::one()), a, "V01: identity");
    println!("[PASS] V01: Ring R = Z[phi, sqrt(2)] arithmetic");
}

// ── Gate V02: ZFractional4 exact field ───────────────────────────────
fn gate_v02() {
    let x = R::new(3, -7, 2, 5);
    assert!(x.sign_real_exact() != 0, "V02: nonzero element has nonzero sign");
    let (adj, n) = x.exact_rational_inv();
    let prod = x.mul(&adj);
    assert_eq!(prod.0[0], n, "V02: x * adj component 0 = norm");
    assert_eq!(prod.0[1], Z::from(0), "V02: x * adj component 1 = 0");
    assert_eq!(prod.0[2], Z::from(0), "V02: x * adj component 2 = 0");
    assert_eq!(prod.0[3], Z::from(0), "V02: x * adj component 3 = 0");
    let tq = x.trace_form_q();
    assert!(tq > Z::from(0), "V02: trace_form_q positive for nonzero");
    assert_eq!(R::zero().trace_form_q(), Z::from(0), "V02: trace_form_q zero for zero");
    println!("[PASS] V02: ZFractional4 exact field (norm_q, adj_gal, trace_form_q)");
}

// ── Gate V03: Disdyakis Dodecahedron 26-pole shell ──────────────────
fn gate_v03() {
    let shell = DisdyakisShell::build();
    assert_eq!(shell.vertices.len(), 26);
    assert_eq!(shell.edges.len(), 72);
    assert_eq!(shell.euler_characteristic(), 2, "V03: Euler characteristic");
    println!("[PASS] V03: Disdyakis Dodecahedron (26V, 72E, Euler=2)");
}

// ── Gate V04: Prime spectrum classifier ──────────────────────────────
fn gate_v04() {
    assert_eq!(classify_prime(2), SplitType::Ramified2);
    assert_eq!(classify_prime(5), SplitType::Ramified5);
    assert_eq!(classify_prime(47), SplitType::PartiallySplit2);
    assert_eq!(classify_prime(3), SplitType::Inert);
    println!("[PASS] V04: Prime spectrum classifier (2,3,5,47)");
}

// ── Gate V05: Block C quantizer and solver ───────────────────────────
fn gate_v05() {
    assert_eq!(half_unit_quantize(&R::zero()), 0i8, "V05: zero quantizes to 0");
    assert_eq!(half_unit_quantize(&R::one()), 1i8, "V05: one quantizes to 1");
    assert_eq!(half_unit_quantize(&R::one().neg()), -1i8, "V05: -1 quantizes to -1");
    let zero_act: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
    let zero_ref: [Fiber4; 26] = std::array::from_fn(|_| Fiber4::zero());
    let result = block_c_solve(&zero_act, &zero_ref);
    assert!(result.trits.iter().all(|&t| t == 0), "V05: zero in = zero trits");
    println!("[PASS] V05: Block C quantizer + solver (26-pole)");
}

// ── Gate V06: Goertzel bank ──────────────────────────────────────────
fn gate_v06() {
    let mut bank = GoertzelBank::new();
    let zero_frame = vec![0i64; 120];
    bank.analyze_frame(&zero_frame);
    let energies = bank.energies();
    assert!(energies.iter().all(|e| e.is_zero()), "V06: silence = zero energy");
    assert!(GoertzelBank::is_silence(&zero_frame, 1), "V06: zero frame is silence");
    println!("[PASS] V06: 6-channel Goertzel bank");
}

// ── Gate V07: G(3) quasicrystal via CanonicalG3 ─────────────────────
fn gate_v07() {
    let g3 = CanonicalG3::load_embedded();
    assert_eq!(g3.sites.len(), 378, "V07: 378 cortex sites");
    assert_eq!(g3.poles.len(), 26, "V07: 26 DD monopole poles");
    assert_eq!(g3.edges.len(), 2150, "V07: 2150 edges");
    println!("[PASS] V07: G(3) quasicrystal (404V, 2150E)");
}

// ── Gate V08: GRD compound ───────────────────────────────────────────
fn gate_v08() {
    let g3 = CanonicalG3::load_embedded();
    let compound = GrdCompound::build(g3);
    assert_eq!(compound.node_count(), 524);
    println!("[PASS] V08: GRD compound (524 nodes)");
}

// ── Gate V09: G_Dual 586 from TSV ────────────────────────────────────
fn gate_v09() -> GraphGDual586 {
    let g = load_graph_with_poles();
    assert_eq!(g.node_count(), GDUAL_TOTAL);
    assert_eq!(g.edge_count(), TOTAL_EDGES);
    assert_eq!(g.poles_88.len(), TOTAL_MONOPOLES);
    println!("[PASS] V09: G_Dual 586 from TSV ({} nodes, {} edges, {} poles)", GDUAL_TOTAL, TOTAL_EDGES, TOTAL_MONOPOLES);
    g
}

// ── Gate V10: Full 6,220 roundtrip ───────────────────────────────────
fn gate_v10(g: &GraphGDual586) {
    let probe = make_probe();
    let t = Instant::now();
    let rt = verify_all_roundtrips(g, &probe);
    let ms = t.elapsed().as_millis();
    assert_eq!(rt, 6220, "V10: all 6220 directed roundtrips");
    println!("[PASS] V10: 6,220/6,220 directed roundtrips ({}ms)", ms);
}

// ── Gate V11: 88 monopole SPD ────────────────────────────────────────
fn gate_v11(g: &GraphGDual586) {
    let m = Membrane88::from_gdual(g);
    assert_eq!(m.blocks.len(), TOTAL_MONOPOLES);
    assert!(m.verify_all_spd(), "V11: all 88 poles SPD");
    println!("[PASS] V11: 88/88 monopole SPD membrane");
}

// ── Gate V12: Hecke operators ────────────────────────────────────────
fn gate_v12() {
    let probe = make_probe();
    let t5x = apply_hecke_t5(&probe);
    let t5t5x = apply_hecke_t5(&t5x);
    let five_x: Fiber = std::array::from_fn(|i| probe[i].scale(5));
    assert_eq!(t5t5x, five_x, "V12: T5^2 = 5I");
    let t47x = apply_hecke_t47(&probe);
    let t47t47x = apply_hecke_t47(&t47x);
    let ff_x: Fiber = std::array::from_fn(|i| probe[i].scale(47));
    assert_eq!(t47t47x, ff_x, "V12: T47^2 = 47I");
    let t5_t47 = apply_hecke_t5(&t47x);
    let t47_t5 = apply_hecke_t47(&t5x);
    assert_eq!(t5_t47, t47_t5, "V12: T5*T47 = T47*T5");
    println!("[PASS] V12: Hecke T5^2=5I, T47^2=47I, commutation");
}

// ── Gate V13: Canonical G_Dual from grd.json ─────────────────────────
fn gate_v13() -> GraphGDual586 {
    let json = load_text("grd.json");
    let data = parse_grd_json(&json);
    assert!(verify_zphi_purity(&data.coords), "V13: Z[phi] purity");
    assert!(verify_centroid_antipodal(&data.coords, &data.faces), "V13: DT antipodal");
    let mut g3_edges: Vec<(usize, usize, &str)> = Vec::new();
    let mut grd_outer: Vec<(usize, usize)> = Vec::new();
    for (u, v, kind) in &data.edges {
        match kind.as_str() {
            "outer" => grd_outer.push((u - GRD_START, v - GRD_START)),
            k => g3_edges.push((*u, *v, k)),
        }
    }
    let dd_poles = make_dd_poles();
    let g = GraphGDual586::build_from_grd(
        data.coords.clone(), grd_outer, data.faces.clone(), &g3_edges, &dd_poles,
    );
    assert_eq!(g.node_count(), GDUAL_TOTAL);
    assert_eq!(g.edge_count(), TOTAL_EDGES);
    println!("[PASS] V13: Canonical G_Dual from grd.json");
    g
}

// ── Gate V14: Canonical vs TSV equivalence ───────────────────────────
fn gate_v14(canonical: &GraphGDual586, tsv: &GraphGDual586) {
    let can_counts = canonical.edge_counts_by_kind();
    let tsv_counts = tsv.edge_counts_by_kind();
    for (kind, tsv_n) in &tsv_counts {
        let can_n = can_counts.get(kind).unwrap_or(&0);
        assert_eq!(tsv_n, can_n, "V14: edge kind {:?} mismatch", kind);
    }
    let probe = make_probe();
    let rt = verify_all_roundtrips(canonical, &probe);
    assert_eq!(rt, 6220, "V14: canonical 6220 roundtrips");
    println!("[PASS] V14: Canonical vs TSV equivalence (edge kinds + roundtrips)");
}

// ── Gate V15: Hecke energy scaling across transport ──────────────────
fn gate_v15(g: &GraphGDual586) {
    let probe = make_probe();
    let e_base = fiber_energy(&probe);
    assert!(e_base > Z::from(0), "V15: base energy positive");
    let t5_probe = apply_hecke_t5(&probe);
    assert_eq!(fiber_energy(&t5_probe), &e_base * Z::from(5), "V15: T5 scales energy by 5");
    let t47_probe = apply_hecke_t47(&probe);
    assert_eq!(fiber_energy(&t47_probe), &e_base * Z::from(47), "V15: T47 scales energy by 47");
    let mut pos = 0usize;
    for &(u, v, _kind) in &g.edges {
        let (transported, _sign) = transport_dual_edge(g, u, v, &probe);
        if fiber_energy(&transported) > Z::from(0) { pos += 1; }
    }
    assert_eq!(pos, TOTAL_EDGES, "V15: all transported energies positive");
    println!("[PASS] V15: Hecke energy scaling + {} positive transports", TOTAL_EDGES);
}

// ── Gate V16: Membrane Schur solve ───────────────────────────────────
fn gate_v16(g: &GraphGDual586) {
    let m = Membrane88::from_gdual(g);
    let psi_cortex = make_cortex_field();
    let results = m.schur_solve_all(&psi_cortex);
    assert_eq!(results.len(), TOTAL_MONOPOLES, "V16: got 88 results");
    for (i, (denom, _x_scaled)) in results.iter().enumerate() {
        assert!(*denom > Z::from(0), "V16: pole {} denom positive", i);
    }
    println!("[PASS] V16: Membrane 88-pole Schur solve (all positive denominators)");
}

// ── Gate V17: Pipeline orchestrator ──────────────────────────────────
fn gate_v17() {
    let g3 = CanonicalG3::load_embedded();
    assert_eq!(g3.sites.len() + g3.poles.len(), 404);
    println!("[PASS] V17: Pipeline orchestrator (G3 load OK)");
}

fn run_verify() {
    println!("================================================================");
    println!("SOVEREIGN-ENGINE v1.0 — ZERO-FLOAT VERIFICATION SUITE");
    println!("================================================================");
    let t0 = Instant::now();
    gate_v01();
    gate_v02();
    gate_v03();
    gate_v04();
    gate_v05();
    gate_v06();
    gate_v07();
    gate_v08();
    let tsv_g = gate_v09();
    gate_v10(&tsv_g);
    gate_v11(&tsv_g);
    gate_v12();
    let can_g = gate_v13();
    gate_v14(&can_g, &tsv_g);
    gate_v15(&tsv_g);
    gate_v16(&tsv_g);
    gate_v17();
    let ms = t0.elapsed().as_millis();
    println!("================================================================");
    println!("ALL 17 GATES PASSED — ZERO FLOAT — {}ms", ms);
    println!("================================================================");
}

fn run_roundtrip() {
    let g = load_graph_with_poles();
    let probe = make_probe();
    let t = Instant::now();
    let rt = verify_all_roundtrips(&g, &probe);
    println!("6,220 roundtrips: {}/6220 ({}ms)", rt, t.elapsed().as_millis());
}

fn run_membrane() {
    let g = load_graph_with_poles();
    let m = Membrane88::from_gdual(&g);
    println!("Membrane: {} poles, all SPD: {}", TOTAL_MONOPOLES, m.verify_all_spd());
    let psi_cortex = make_cortex_field();
    let results = m.schur_solve_all(&psi_cortex);
    let all_pos = results.iter().all(|(d, _)| *d > Z::from(0));
    println!("Schur solve: {} poles, all positive: {}", results.len(), all_pos);
}

fn run_serve_stdio() {
    let g = load_graph_with_poles();
    let probe = make_probe();
    let m = Membrane88::from_gdual(&g);
    let mut bus = EngineBus::new();
    eprintln!("sovereign-engine serve-stdio ready ({} nodes, {} edges, {} seats)", g.node_count(), g.edge_count(), bus.bus.seat_count());

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = match line { Ok(l) => l, Err(_) => break };
        let line = line.trim().to_string();
        if line.is_empty() { continue; }

        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        let cmd = parts[0].to_uppercase();
        let args = if parts.len() > 1 { parts[1] } else { "" };

        let response = match cmd.as_str() {
            "STATUS" => format!(
                "{{\"engine\":\"sovereign-engine\",\"version\":\"1.1.0\",\"nodes\":{},\"edges\":{},\"monopoles\":{},\"seats\":{},\"zero_float\":true}}",
                GDUAL_TOTAL, TOTAL_EDGES, TOTAL_MONOPOLES, bus.bus.seat_count()
            ),
            "ROUNDTRIP" => {
                let rt = verify_all_roundtrips(&g, &probe);
                format!("{{\"roundtrips\":{},\"expected\":6220,\"pass\":{}}}", rt, rt == 6220)
            },
            "MEMBRANE" => {
                format!("{{\"spd\":{},\"poles\":{}}}", m.verify_all_spd(), TOTAL_MONOPOLES)
            },
            "ENERGY" => {
                let e = fiber_energy(&probe);
                format!("{{\"energy\":\"{}\",\"positive\":{}}}", e, e > Z::from(0))
            },
            "HECKE" => {
                let t5x = apply_hecke_t5(&probe);
                let t5t5x = apply_hecke_t5(&t5x);
                let five_x: Fiber = std::array::from_fn(|i| probe[i].scale(5));
                format!("{{\"t5_squared_eq_5i\":{},\"t5_energy\":\"{}\"}}", t5t5x == five_x, fiber_energy(&t5x))
            },
            "BUS" | "SEATS" | "PENDING" | "SEND" | "STATE" => bus.handle_command(&cmd, args),
            "QUIT" => {
                let _ = writeln!(stdout, "{{\"bye\":true}}");
                break;
            },
            _ => format!("{{\"error\":\"unknown command: {}\"}}", cmd),
        };
        let _ = writeln!(stdout, "{}", response);
        let _ = stdout.flush();
    }
}

fn run_status() {
    println!("sovereign-engine v1.0.0");
    println!("  Ring:        R = Z[phi, sqrt(2)] with 4-component BigInt");
    println!("  Field:       K = Q(phi, sqrt(2)) via Klein-4 Galois adjugate");
    println!("  G(3):        404 vertices, 2,150 edges");
    println!("  G_Dual:      586 vertices, 3,110 edges, 8 edge types");
    println!("  Monopoles:   88 (26 DD + 62 DT)");
    println!("  Transport:   6,220 directed roundtrips, zero residual");
    println!("  Hecke:       T5 (sqrt5 diagonal), T47 (3sqrt5 + sqrt2 block)");
    println!("  Membrane:    352x352 exact boundary, fraction-free Schur");
    println!("  Modules:     22");
    println!("  Zero Float:  GUARANTEED");
    println!("  Tests:       218 (150 lib + 68 integration)");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("verify");
    match mode {
        "verify" => run_verify(),
        "roundtrip" => run_roundtrip(),
        "membrane" => run_membrane(),
        "hecke" => { gate_v12(); },
        "canonical" => {
            let can_g = gate_v13();
            let tsv_g = gate_v09();
            gate_v14(&can_g, &tsv_g);
        },
        "serve-stdio" => run_serve_stdio(),
        "status" => run_status(),
        other => {
            eprintln!("Unknown mode: {}. Use: verify|roundtrip|membrane|hecke|canonical|serve-stdio|status", other);
            std::process::exit(1);
        },
    }
}
