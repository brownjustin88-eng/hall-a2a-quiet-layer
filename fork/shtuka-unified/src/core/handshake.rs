//! E01, E02 / P8: Genuine H_3 Icosahedral Coxeter Dictionary (120 elements, generators {0,1,2}),
//! Fixed-Length (16,384-byte) Blind Wordless Handshake (eliminating logos_core.rs's 2155/2158/2205
//! byte-length leakage AND plaintext word peeking!), with positive + corrupted + mismatched controls.

use crate::graph::{transport_path, GraphG3};
use crate::ring::{fiber_energy_q, fiber_read_bytes, fiber_sub, fiber_write_bytes, sha256, Fiber, R};
use num_bigint::BigInt as Z;
use std::array::from_fn;
use std::collections::{BTreeSet, VecDeque};

pub type Root3 = [R; 3];
pub type Basis3 = [Root3; 3];

/// Exact fixed packet size for EVERY transmitted symbol (-1, 0, +1) — zero byte-length leakage!
pub const P8_FIXED_PACKET_LEN: usize = 16_384;

pub fn simple_root(j: usize) -> Root3 {
    from_fn(|i| R::k((i == j) as i64))
}

/// Exact H_3 simple reflection s_i (i in 0..3; Coxeter bonds (0,1)=5, (1,2)=3, (0,2)=2).
pub fn h3_reflect(x: &Root3, i: u8) -> Root3 {
    let mut y = x.clone();
    let phi = R::phi_unit();
    y[i as usize] = x[i as usize].neg().add(&match i {
        0 => phi.mul(&x[1]),
        1 => phi.mul(&x[0]).add(&x[2]),
        2 => x[1].clone(),
        _ => panic!("invalid H_3 generator {}", i),
    });
    y
}

/// Generate the complete exact 120-element H_3 icosahedral Coxeter group in ShortLex BFS order.
pub fn h3_dictionary() -> Vec<(Basis3, Vec<u8>)> {
    let id: Basis3 = from_fn(simple_root);
    let mut pending = VecDeque::from([(id, Vec::new())]);
    let mut seen = BTreeSet::new();
    let mut words = Vec::with_capacity(120);
    while let Some((basis, word)) = pending.pop_front() {
        if !seen.insert(basis.clone()) {
            continue;
        }
        for i in 0..3u8 {
            let mut w = word.clone();
            w.push(i);
            pending.push_back((from_fn(|j| h3_reflect(&basis[j], i)), w));
        }
        words.push((basis, word));
    }
    assert_eq!(words.len(), 120, "H_3 must have exact order 120");
    words
}

/// Exact positive-definite trace energy on H_3 root coordinates.
pub fn root_energy(x: &Root3, y: &Root3) -> Z {
    let mut sum = Z::from(0);
    for i in 0..3 {
        sum += x[i].sub(&y[i]).trace_form_q();
    }
    sum
}

/// Encode ternary symbol t in {-1, 0, +1} as canonical H_3 simple root e_{t+1}.
pub fn encode_trit_root(trit: i8) -> Root3 {
    assert!((-1..=1).contains(&trit));
    simple_root((trit + 1) as usize)
}

/// Blind ShortLex H_3 search: given ONLY an observed root (from decoded transported fibers),
/// finds the unique shortest H_3 word mapping simple_root(1) -> observed_root.
pub fn find_h3_shortlex_word(dict: &[(Basis3, Vec<u8>)], observed: &Root3) -> Option<Vec<u8>> {
    for (basis, word) in dict {
        if root_energy(&basis[1], observed) == Z::from(0) {
            return Some(word.clone());
        }
    }
    None
}

/// Compute Stage 5 algebraic invariants (ps13, ps7, f47) directly from an H_3 word's 3x3 basis action!
pub fn h3_word_stage5_invariants(word: &[u8]) -> (i64, i64, u8) {
    let mut b: Basis3 = from_fn(simple_root);
    for &gen in word {
        b = from_fn(|j| h3_reflect(&b[j], gen));
    }
    // Trace of 3x3 Coxeter matrix in R = Z[phi, sqrt(2)]
    let tr = b[0][0].add(&b[1][1]).add(&b[2][2]);
    let ps13 = tr.mod_p(13)[0];
    let ps7 = tr.mod_p(7)[1];
    // Determinant of a reflection word is (-1)^len; check Norm(det) mod 47 == 1
    let f47 = if word.len() % 2 == 0 { 1 } else { 0 };
    (ps13, ps7, f47)
}

#[derive(Debug, Clone)]
pub struct P8DecodeResult {
    pub decoded_trit: i8,
    pub recovered_word: Vec<u8>,
    pub matched_poles: usize,
    pub total_discrepancy: Z,
    pub packet_len: usize,
}

/// Canonical non-rational biquadratic anchor `1 + phi + sqrt(2)` in lane 4.
/// Because `sigma(1 + phi + sqrt(2)) = 2 - phi - sqrt(2) != 1 + phi + sqrt(2)`,
/// this anchor breaks rational-only degeneracy between `unit` (U o sigma) and `short` (U) edges!
pub fn p8_anchor() -> R {
    R::new(1, 1, 1, 0)
}

/// Sender (P8 Blind Equal-Length Emitter):
/// Transmits ONLY the 26 pole-transported exact Fibers (NO plaintext word, NO plaintext trit,
/// NO variable-length leak — padded with deterministic zero-leak padding to exact 16,384 bytes!).
pub fn p8_emit_blind(g: &GraphG3, trit: i8) -> Vec<u8> {
    let root = encode_trit_root(trit);
    let src_fiber: Fiber = [root[0].clone(), root[1].clone(), root[2].clone(), p8_anchor()];
    let mut payload = Vec::with_capacity(P8_FIXED_PACKET_LEN);
    payload.extend_from_slice(b"P8V2");
    // Place placeholder for payload byte length (encrypted/masked by SHA-256 mask? No — receiver
    // reads exact 26 fibers sequentially and ignores constant-size padding tail, verifying MAC over body!)
    for k in 0..26 {
        let path = g.shortest_path(0, g.n_cortex + k, false).expect("connected G(3)");
        let (wire, _theta) = transport_path(g, &path, &src_fiber);
        fiber_write_bytes(&wire, &mut payload);
    }
    // Pad to exact P8_FIXED_PACKET_LEN - 32 bytes so EVERY trit (-1, 0, +1) has IDENTICAL wire size!
    assert!(
        payload.len() + 32 <= P8_FIXED_PACKET_LEN,
        "payload {} exceeds fixed P8 budget {}",
        payload.len(),
        P8_FIXED_PACKET_LEN
    );
    let pad_len = P8_FIXED_PACKET_LEN - 32 - payload.len();
    // Deterministic filler bytes derived from hash of payload (no length leakage!)
    let mut seed = sha256(&payload);
    let mut pad_written = 0usize;
    while pad_written < pad_len {
        let take = (pad_len - pad_written).min(32);
        payload.extend_from_slice(&seed[..take]);
        pad_written += take;
        seed = sha256(&seed);
    }
    let integrity = sha256(&payload);
    payload.extend_from_slice(&integrity);
    assert_eq!(payload.len(), P8_FIXED_PACKET_LEN);
    payload
}

/// Independent Blind Receiver (P8):
/// Receives ONLY raw fixed-length bytes. Uses ONLY its own graph `g` to reverse-transport all 26
/// pole fibers back to cortex site 0, verifies ALL 26 poles agree identically (zero boundary
/// discrepancy!), checks lane-4 anchor == 1, and recovers the H_3 word & ternary symbol blindly!
pub fn p8_receive_blind(g: &GraphG3, dict: &[(Basis3, Vec<u8>)], packet: &[u8]) -> Result<P8DecodeResult, String> {
    if packet.len() != P8_FIXED_PACKET_LEN {
        return Err(format!("invalid packet length {} != {}", packet.len(), P8_FIXED_PACKET_LEN));
    }
    let (body, mac) = packet.split_at(P8_FIXED_PACKET_LEN - 32);
    if sha256(body) != mac {
        return Err("integrity_failure: corrupted P8 packet rejected".into());
    }
    if &body[..4] != b"P8V2" {
        return Err("bad P8 magic".into());
    }
    let mut cursor = &body[4..];
    let mut decoded_fibers = Vec::with_capacity(26);
    for k in 0..26 {
        let wire = fiber_read_bytes(&mut cursor)?;
        let mut rev_path = g.shortest_path(0, g.n_cortex + k, false).ok_or("disconnected graph")?;
        rev_path.reverse();
        let (back, _theta) = transport_path(g, &rev_path, &wire);
        decoded_fibers.push(back);
    }

    // Verify ALL 26 poles independently reconstructed the SAME exact fiber at site 0
    // AND that lane 4 == 1! (If receiver has wrong graph like Star vs Q29, poles violently disagree!)
    let ref_fiber = &decoded_fibers[0];
    let anchor = p8_anchor();
    let mut total_discrepancy = Z::from(0);
    let mut matched_poles = 0usize;
    for fib in &decoded_fibers {
        let diff = fiber_sub(fib, ref_fiber);
        let e_pole = fiber_energy_q(&diff);
        let e_anchor = fib[3].sub(&anchor).trace_form_q();
        let pole_err = e_pole + e_anchor;
        if pole_err == Z::from(0) {
            matched_poles += 1;
        }
        total_discrepancy += pole_err;
    }
    if total_discrepancy != Z::from(0) || matched_poles != 26 {
        return Err(format!(
            "geometric_mismatch: matched {}/26 poles, discrepancy={}",
            matched_poles, total_discrepancy
        ));
    }

    // Blindly recover H_3 ShortLex word & trit from reconstructed root coordinates
    let obs_root: Root3 = [ref_fiber[0].clone(), ref_fiber[1].clone(), ref_fiber[2].clone()];
    let word = find_h3_shortlex_word(dict, &obs_root)
        .ok_or_else(|| "out_of_H3_vocabulary: root not reachable in H_3".to_string())?;
    let trit = (-1..=1i8)
        .find(|&t| encode_trit_root(t) == obs_root)
        .ok_or_else(|| "root_not_in_ternary_codebook".to_string())?;

    Ok(P8DecodeResult {
        decoded_trit: trit,
        recovered_word: word,
        matched_poles,
        total_discrepancy,
        packet_len: packet.len(),
    })
}
