#![forbid(unsafe_code)]
//! mc-serve `hear` & `listen` lines (GrokBot + Meridian + Astra strict .meta validation).
//!
//! Commands:
//!   - `hear [bits=24|bits=16] <stem> <s0r s0y s0w s0k> <s1..> <s2..> <s3..> [teach_idx]`
//!     Stage II sight-sound pairing (scores BEFORE feedback; uses frozen `rle4+dE5+minmax5`).
//!   - `listen [bits=24|bits=16] [mode=both|onset|golden] <stem>`
//!     Stage I unlabeled acoustic recurrence (`Spec(Z) 1440` L4262-63: ZERO sights, ZERO labels!).
//!     Keeps GrokBot's `onset` cues (`cue_kind 1..3`) and Meridian's exact `Z[phi]` `golden`
//!     trace cues (`cue_kind 20..23`) strictly separate & distinguishable under no-sight tag `0`,
//!     reports prior recurrence strictly BEFORE updating Stage 5 confirms, and records Q29
//!     378-cortex / 26-monopole boundary response (`route_hops`, `pole402_ok`).

use crate::crystal_bands::measure_crystal_three_bands;
use crate::gemini_stage5::{Biquad128 as GBq, Vec2Bq as GVec};
use crate::hear_cues::{
    CausalHearSummary, GoldenAcousticSignature, CAUSAL_FLOOR_24BIT, SCALE_SQ_16BIT, SCALE_SQ_24BIT,
};
use crate::learner::CausalLogosEngine;
use crate::sensory::{analyze_integer_stream, Biquad128, ResonatorSignature, Vec2Bq, FRAME_LEN};
use crate::stage5::HolographicKey;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Strict zero-float native 16-bit or 24-bit mono integer PCM WAV parser (rejects IEEE float!).
pub fn read_wav_pcm_int(path: &Path) -> Result<(u32, u16, Vec<i32>), String> {
    let raw = fs::read(path).map_err(|e| format!("read {:?}: {}", path, e))?;
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return Err("not RIFF/WAVE".into());
    }
    let mut pos = 12usize;
    let mut fmt_code = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut data_slice: Option<&[u8]> = None;
    let mut subfmt_is_pcm = false;
    while pos + 8 <= raw.len() {
        let id = &raw[pos..pos + 4];
        let sz = u32::from_le_bytes(raw[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        if pos + sz > raw.len() { break; }
        if id == b"fmt " && sz >= 16 {
            fmt_code = u16::from_le_bytes([raw[pos], raw[pos + 1]]);
            channels = u16::from_le_bytes([raw[pos + 2], raw[pos + 3]]);
            sample_rate = u32::from_le_bytes(raw[pos + 4..pos + 8].try_into().unwrap());
            bits = u16::from_le_bytes([raw[pos + 14], raw[pos + 15]]);
            if fmt_code == 0xFFFE && sz >= 40 {
                const PCM_GUID: [u8; 16] = [
                    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00,
                    0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
                ];
                subfmt_is_pcm = &raw[pos + 24..pos + 40] == &PCM_GUID;
            }
        } else if id == b"data" {
            data_slice = Some(&raw[pos..pos + sz]);
        }
        pos += sz + (sz & 1);
    }
    if !(fmt_code == 1 || (fmt_code == 0xFFFE && subfmt_is_pcm)) {
        return Err(format!("rejected non-PCM audio_format={}", fmt_code));
    }
    if channels != 1 || (bits != 16 && bits != 24) {
        return Err(format!("expected mono 16/24-bit PCM, got ch={} bits={}", channels, bits));
    }
    let data = data_slice.ok_or("missing data chunk")?;
    let samples = if bits == 16 {
        data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as i32).collect()
    } else {
        data.chunks_exact(3).map(|c| {
            let mut v = (c[0] as i32) | ((c[1] as i32) << 8) | ((c[2] as i32) << 16);
            if (v & 0x800000) != 0 { v |= !0xFFFFFF; }
            v
        }).collect()
    };
    Ok((sample_rate, bits, samples))
}

/// Convert native 16-bit or 24-bit mono integer PCM WAV to exact Astra 33-int `.frames`, `.meta`, and `.tail`!
pub fn wav2frames_exact(wav_path: &Path, out_stem: &str) -> Result<(u32, u16, usize, usize, usize, usize), String> {
    let (sr, bits, samples) = read_wav_pcm_int(wav_path)?;
    if let Some(parent) = Path::new(out_stem).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir: {}", e))?;
        }
    }
    let mut rows = BufWriter::new(fs::File::create(format!("{}.frames", out_stem)).map_err(|e| e.to_string())?);
    let mut meta = BufWriter::new(fs::File::create(format!("{}.meta", out_stem)).map_err(|e| e.to_string())?);
    let chunks = samples.chunks_exact(FRAME_LEN);
    let tail = chunks.remainder();
    let tail_bytes: Vec<u8> = tail.iter().flat_map(|s| s.to_le_bytes()).collect();
    fs::write(format!("{}.tail", out_stem), &tail_bytes).map_err(|e| e.to_string())?;
    let mut silent = 0usize;
    let mut n_frames = 0usize;
    for (i, chunk) in chunks.enumerate() {
        let raw_sil = chunk.iter().all(|&v| v == 0);
        if raw_sil { silent += 1; }
        writeln!(meta, "{} {} {}", sr, i * FRAME_LEN, u8::from(raw_sil)).map_err(|e| e.to_string())?;
        let s = analyze_integer_stream(chunk.try_into().unwrap());
        write!(rows, "{}", s.dominant_channel).map_err(|e| e.to_string())?;
        for r in [s.state_vec.x, s.state_vec.y].iter().chain(s.energies.iter()) {
            write!(rows, " {} {} {} {}", r.a, r.b, r.c, r.d).map_err(|e| e.to_string())?;
        }
        writeln!(rows).map_err(|e| e.to_string())?;
        n_frames += 1;
    }
    rows.flush().map_err(|e| e.to_string())?;
    meta.flush().map_err(|e| e.to_string())?;
    Ok((sr, bits, samples.len(), n_frames, silent, tail.len()))
}

/// Parse Astra's 33-int frame row: dominant_channel, state_vec.x(a,b,c,d), y(a,b,c,d), energies[0..6](a,b,c,d).
pub fn parse_resonator_33(row: &str) -> Result<ResonatorSignature, String> {
    let v: Vec<i128> = row
        .split_whitespace()
        .map(|s| s.parse::<i128>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if v.len() != 33 {
        return Err(format!("frame row has {} ints, need 33", v.len()));
    }
    if !(0..=5).contains(&v[0]) {
        return Err(format!("dominant_channel {} out of 0..5", v[0]));
    }
    let bq = |i: usize| Biquad128::new(v[i], v[i + 1], v[i + 2], v[i + 3]);
    Ok(ResonatorSignature {
        dominant_channel: v[0] as usize,
        state_vec: Vec2Bq { x: bq(1), y: bq(5) },
        energies: std::array::from_fn(|c| bq(9 + 4 * c)),
    })
}

/// Load `<stem>.frames` + `<stem>.meta` with strict validation before any learning:
/// 3 fields (`rate start flag`), one nonzero rate across the clip, `start == row * 120`, flag strictly `0` or `1`.
pub fn load_frame_receipt(stem: &str) -> Result<(u32, Vec<(ResonatorSignature, bool)>), String> {
    let fr = fs::read_to_string(format!("{}.frames", stem)).map_err(|e| format!("{}.frames: {}", stem, e))?;
    let me = fs::read_to_string(format!("{}.meta", stem)).map_err(|e| format!("{}.meta: {}", stem, e))?;
    let rows: Vec<&str> = fr.lines().filter(|l| !l.trim().is_empty()).collect();
    let metas: Vec<&str> = me.lines().filter(|l| !l.trim().is_empty()).collect();
    if rows.is_empty() {
        return Err("empty frame receipt".into());
    }
    if rows.len() != metas.len() {
        return Err(format!("{} frames vs {} meta rows", rows.len(), metas.len()));
    }
    let mut expected_rate: Option<u32> = None;
    let mut out = Vec::with_capacity(rows.len());
    for (idx, (r, m)) in rows.iter().zip(metas.iter()).enumerate() {
        let mf: Vec<&str> = m.split_whitespace().collect();
        if mf.len() != 3 {
            return Err(format!("meta row {} has {} fields, need 3", idx, mf.len()));
        }
        let rate: u32 = mf[0].parse().map_err(|_| format!("meta row {} bad rate", idx))?;
        let offset: usize = mf[1].parse().map_err(|_| format!("meta row {} bad offset", idx))?;
        if rate == 0 {
            return Err(format!("meta row {} zero rate", idx));
        }
        match expected_rate {
            None => expected_rate = Some(rate),
            Some(r0) if r0 != rate => return Err(format!("meta row {} rate mismatch {} vs {}", idx, rate, r0)),
            _ => {}
        }
        let exp_off = idx.checked_mul(FRAME_LEN).ok_or("offset overflow")?;
        if offset != exp_off {
            return Err(format!("meta row {} offset {} != expected {}", idx, offset, exp_off));
        }
        let silent = match mf[2] {
            "0" => false,
            "1" => true,
            other => return Err(format!("meta row {} invalid silence flag '{}'", idx, other)),
        };
        out.push((parse_resonator_33(r)?, silent));
    }
    Ok((expected_rate.unwrap_or(0), out))
}

pub fn pigment_tag(p: [i64; 4]) -> i16 {
    (p[0] * 3 + p[1] * 5 + p[2] * 7 + p[3] * 11).rem_euclid(361) as i16
}

pub fn pigment_to_vec2(p: [i64; 4]) -> GVec {
    GVec {
        x: GBq::new(p[0] as i128, p[1] as i128, 0, 0),
        y: GBq::new(p[2] as i128, p[3] as i128, 0, 0),
    }
}

/// Votes per sight from verified pole-402 Stage 5 records; `Some(idx)` only for a unique top vote.
pub fn choose_4way(
    eng: &mut CausalLogosEngine,
    route_sig: [u8; 32],
    s: &CausalHearSummary,
    sights: &[[i64; 4]; 4],
) -> (Option<usize>, [usize; 4]) {
    let tuples = s.frozen_multi_cue_tuples();
    let mut votes = [0usize; 4];
    if tuples.is_empty() {
        return (None, votes);
    }
    for (idx, &p) in sights.iter().enumerate() {
        let tag = pigment_tag(p);
        for t in &tuples {
            let mut kv = t.clone();
            kv.push(tag);
            let k = HolographicKey { lag_tuple: kv, momentum_sign: 0 };
            if let Some((w_holo, act, _)) = eng.stage5.recall_holographic_weight(&k, &route_sig) {
                if act == 1 {
                    if let Some(e) = eng.stage5.get_holographic_entry(&k, &route_sig) {
                        let fib = e.transported_pole402_fiber.clone();
                        if eng.reverse_decode_weight_from_pole402(&fib) == Some(w_holo) {
                            votes[idx] += 1;
                        }
                    }
                }
            }
        }
    }
    let max_v = *votes.iter().max().unwrap();
    if max_v == 0 {
        return (None, votes);
    }
    let winners: Vec<usize> = (0..4).filter(|&i| votes[i] == max_v).collect();
    (if winners.len() == 1 { Some(winners[0]) } else { None }, votes)
}

pub fn teach(
    eng: &mut CausalLogosEngine,
    route_sig: [u8; 32],
    s: &CausalHearSummary,
    tgt_p: [i64; 4],
    true_side: i8,
) -> usize {
    let tag = pigment_tag(tgt_p);
    let pole402 = eng.forward_encode_weight_to_pole402(tag).expect("pole402");
    let mut n = 0;
    for mut tuple in s.frozen_multi_cue_tuples() {
        let kind = tuple[0];
        tuple.push(tag);
        let key = HolographicKey { lag_tuple: tuple, momentum_sign: 0 };
        let wsym = [(kind.rem_euclid(7)) as u8, ((tag as i32).rem_euclid(7)) as u8];
        eng.epoch += 1;
        let ep = eng.epoch;
        eng.stage5
            .commit_holographic_weight(
                key, &wsym, route_sig, tag, 1, true_side, pigment_to_vec2(tgt_p),
                pole402.clone(), ((ep * 7) % 42) as u8, 1, ep,
            )
            .expect("commit multi-cue");
        n += 1;
    }
    n
}

/// Handle one Stage II `hear [bits=24|bits=16] <stem> <16 sight ints> [teach_idx]` line.
pub fn handle_hear_line(eng: &mut CausalLogosEngine, f_in: &[&str]) -> (String, bool) {
    let mut f: Vec<&str> = f_in.to_vec();
    let mut scale_sq: u64 = SCALE_SQ_24BIT;
    let mut bits = 24u32;
    if f.len() > 1 && f[1].starts_with("bits=") {
        match f[1] {
            "bits=24" => {}
            "bits=16" => {
                scale_sq = SCALE_SQ_16BIT;
                bits = 16;
            }
            _ => return ("hear error=bits_must_be_16_or_24".into(), false),
        }
        f.remove(1);
    }
    if f.len() != 18 && f.len() != 19 {
        return ("hear error=need_stem_16_sight_ints_[teach_idx]".into(), false);
    }
    let (rate, frames) = match load_frame_receipt(f[1]) {
        Ok(v) => v,
        Err(e) => return (format!("hear error={}", e.replace(' ', "_")), false),
    };
    let ints: Result<Vec<i64>, _> = f[2..18].iter().map(|s| s.parse::<i64>()).collect();
    let Ok(ints) = ints else {
        return ("hear error=sight_parse".into(), false);
    };
    let sights: [[i64; 4]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| ints[4 * i + j]));
    let teach_idx: Option<usize> = match f.get(18) {
        Some(s) => match s.parse::<usize>() {
            Ok(i) if i < 4 => Some(i),
            _ => return ("hear error=teach_idx".into(), false),
        },
        None => None,
    };
    let summary = CausalHearSummary::from_exact_frames_scaled(&frames, scale_sq, CAUSAL_FLOOR_24BIT);
    let (_, _, route_sig) = eng.live_causal_route();
    let (choice, votes) = choose_4way(eng, route_sig, &summary, &sights);
    let mut taught = 0;
    if let Some(t) = teach_idx {
        if !summary.frozen_multi_cue_tuples().is_empty() {
            taught = teach(eng, route_sig, &summary, sights[t], 1);
        }
    }
    let ch = choice.map(|c| c.to_string()).unwrap_or_else(|| "abstain".into());
    let correct = match (choice, teach_idx) {
        (Some(c), Some(t)) => if c == t { "yes" } else { "no" },
        (None, Some(_)) => "abstain",
        _ => "-",
    };
    (
        format!(
            "hear bits={} rate={} choice={} votes={},{},{},{} correct_before_feedback={} cues={} active_frames={} silent_frames={} taught_records={} stage5_entries={} epoch={}",
            bits, rate, ch, votes[0], votes[1], votes[2], votes[3], correct,
            summary.frozen_multi_cue_tuples().len(), summary.active_frame_count,
            summary.raw_silent_frame_count, taught, eng.stage5.holographic_record_count(), eng.epoch
        ),
        taught > 0,
    )
}

/// Probe prior unlabeled recurrence in Stage 5 strictly BEFORE updating confirms.
/// Uses reserved `NO_SIGHT_TAG = -1` (aligned with GrokBot's no-sight tag `-1`: strictly disjoint
/// from all non-negative `0..=360` visual pigment tags so Stage I listening and Stage II naming
/// NEVER collide!).
const NO_SIGHT_TAG: i16 = -1;

fn probe_unlabeled_group(eng: &mut CausalLogosEngine, route_sig: [u8; 32], tuples: &[Vec<i16>]) -> (usize, u32, bool) {
    let mut matched = 0usize;
    let mut max_conf = 0u32;
    let mut all_pole402_ok = true;
    for t in tuples {
        let mut kv = t.clone();
        kv.push(NO_SIGHT_TAG);
        let k = HolographicKey { lag_tuple: kv, momentum_sign: 0 };
        if let Some((w_holo, act, _)) = eng.stage5.recall_holographic_weight(&k, &route_sig) {
            if act == 1 {
                if let Some(e) = eng.stage5.get_holographic_entry(&k, &route_sig) {
                    let fib = e.transported_pole402_fiber.clone();
                    if eng.reverse_decode_weight_from_pole402(&fib) == Some(w_holo) {
                        matched += 1;
                        if e.confirms > max_conf {
                            max_conf = e.confirms;
                        }
                    } else {
                        all_pole402_ok = false;
                    }
                }
            }
        }
    }
    (matched, max_conf, all_pole402_ok)
}

fn commit_unlabeled_group(eng: &mut CausalLogosEngine, route_sig: [u8; 32], tuples: &[Vec<i16>]) -> usize {
    let pole402 = eng.forward_encode_weight_to_pole402(NO_SIGHT_TAG).expect("pole402");
    let zero_vis = GVec { x: GBq::new(0, 0, 0, 0), y: GBq::new(0, 0, 0, 0) };
    let mut n = 0;
    for t in tuples {
        let kind = t[0];
        let mut kv = t.clone();
        kv.push(NO_SIGHT_TAG);
        let k = HolographicKey { lag_tuple: kv, momentum_sign: 0 };
        let wsym = [(kind.rem_euclid(7)) as u8, 0u8];
        eng.epoch += 1;
        let ep = eng.epoch;
        eng.stage5
            .commit_holographic_weight(
                k, &wsym, route_sig, NO_SIGHT_TAG, 1, 1, zero_vis,
                pole402.clone(), ((ep * 7) % 42) as u8, 1, ep,
            )
            .expect("commit unlabeled listen cue");
        n += 1;
    }
    n
}

/// Handle one Stage I unlabeled `listen [bits=24|bits=16] [mode=both|onset|golden] <stem>` line!
/// ZERO sights, ZERO labels: checks prior recurrence BEFORE committing, distinguishes `onset`
/// (`cue_kind 1..3`) from `golden` (`cue_kind 20..23`), separates raw silence from below-floor
/// room sound, and reports live Q29 378-cortex / 26-monopole causal route & pole-402 boundary check!
pub fn handle_listen_line(eng: &mut CausalLogosEngine, f_in: &[&str]) -> (String, bool) {
    let mut f: Vec<&str> = f_in.to_vec();
    let mut scale_sq: u64 = SCALE_SQ_24BIT;
    let mut bits = 24u32;
    let mut mode = "both";
    while f.len() > 1 && (f[1].starts_with("bits=") || f[1].starts_with("mode=")) {
        if f[1].starts_with("bits=") {
            match f[1] {
                "bits=24" => {}
                "bits=16" => {
                    scale_sq = SCALE_SQ_16BIT;
                    bits = 16;
                }
                _ => return ("listen error=bits_must_be_16_or_24".into(), false),
            }
        } else {
            match f[1] {
                "mode=both" => mode = "both",
                "mode=onset" => mode = "onset",
                "mode=golden" => mode = "golden",
                _ => return ("listen error=mode_must_be_both_onset_or_golden".into(), false),
            }
        }
        f.remove(1);
    }
    if f.len() != 2 {
        return ("listen error=need_stem_only".into(), false);
    }
    let (rate, frames) = match load_frame_receipt(f[1]) {
        Ok(v) => v,
        Err(e) => return (format!("listen error={}", e.replace(' ', "_")), false),
    };
    let total_frames = frames.len();
    let summary = CausalHearSummary::from_exact_frames_scaled(&frames, scale_sq, CAUSAL_FLOOR_24BIT);
    let golden_opt = GoldenAcousticSignature::from_exact_frames_scaled(&frames, scale_sq, CAUSAL_FLOOR_24BIT);
    let below_floor_frames = total_frames
        .saturating_sub(summary.raw_silent_frame_count)
        .saturating_sub(summary.active_frame_count);

    // Real Q29 378-cortex / 26-pole causal route + Pole-402 boundary verification
    let (route_path, _, route_sig) = eng.live_causal_route();
    let route_hops = route_path.len().saturating_sub(1);

    let onset_tuples = if mode == "both" || mode == "onset" {
        summary.frozen_multi_cue_tuples()
    } else {
        vec![]
    };
    let golden_tuples = if mode == "both" || mode == "golden" {
        golden_opt.as_ref().map(|g| g.unlabeled_recurrence_tuples()).unwrap_or_default()
    } else {
        vec![]
    };

    // Real 404-node G(3) three-band crystal response (acoustic cortex / Galois torsion / 26-pole monopole!)
    let c3 = measure_crystal_three_bands(&eng.graph, &frames, scale_sq, CAUSAL_FLOOR_24BIT);

    if summary.active_frame_count == 0 {
        // Already-settled rule (Astra-Workshop-Questions.md): quiet advances the clock WITHOUT a commit!
        eng.clock.advance(0);
        let quiet_kind = if summary.raw_silent_frame_count == total_frames {
            "raw_silence"
        } else {
            "below_floor_room"
        };
        return (
            format!(
                "listen mode={} bits={} rate={} status_before={} active_frames=0 silent_frames={} below_floor_frames={} onset_before=0/0(max=0) golden_before=0/0(max=0) k1=[] golden=[-] crystal_raw=0,0,0 crystal_bp=0,0,0 crystal_dom={} crystal_sites={}/{} q29_route_hops={} pole402_ok=1 committed=0 stage5_entries={} clock_ticks={} epoch={}",
                mode, bits, rate, quiet_kind, summary.raw_silent_frame_count, below_floor_frames,
                c3.dominant_band, c3.active_cortex_sites, c3.active_monopole_sites,
                route_hops, eng.stage5.holographic_record_count(), eng.clock.total_ticks, eng.epoch
            ),
            false,
        );
    }

    let (o_hit, o_max, o_ok) = probe_unlabeled_group(eng, route_sig, &onset_tuples);
    let (g_hit, g_max, g_ok) = probe_unlabeled_group(eng, route_sig, &golden_tuples);
    let total_before_hits = o_hit + g_hit;
    let max_prior = o_max.max(g_max);
    let status_before = if total_before_hits == 0 {
        "novel"
    } else if max_prior >= 2 && total_before_hits >= 2 {
        "established"
    } else {
        "familiar"
    };

    let mut committed = 0usize;
    committed += commit_unlabeled_group(eng, route_sig, &onset_tuples);
    committed += commit_unlabeled_group(eng, route_sig, &golden_tuples);
    let k1_str: String = summary.onset_rle4.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
    let g_str: String = match &golden_opt {
        Some(gs) => format!("{},{}:{},{}:{},{}:{},{}", gs.early_top2.0, gs.early_top2.1, gs.late_top2.0, gs.late_top2.1, gs.tot_top2.0, gs.tot_top2.1, gs.shift_pair.0, gs.shift_pair.1),
        None => "-".into(),
    };
    (
        format!(
            "listen mode={} bits={} rate={} status_before={} active_frames={} silent_frames={} below_floor_frames={} onset_before={}/{}(max={}) golden_before={}/{}(max={}) k1=[{}] golden=[{}] crystal_raw={},{},{} crystal_bp={},{},{} crystal_dom={} crystal_sites={}/{} q29_route_hops={} pole402_ok={} committed={} stage5_entries={} epoch={}",
            mode, bits, rate, status_before, summary.active_frame_count, summary.raw_silent_frame_count,
            below_floor_frames, o_hit, onset_tuples.len(), o_max, g_hit, golden_tuples.len(), g_max,
            k1_str, g_str,
            c3.band_acoustic, c3.band_torsion, c3.band_monopole,
            c3.acoustic_bp, c3.torsion_bp, c3.monopole_bp, c3.dominant_band,
            c3.active_cortex_sites, c3.active_monopole_sites,
            route_hops, if o_ok && g_ok { 1 } else { 0 }, committed,
            eng.stage5.holographic_record_count(), eng.epoch
        ),
        committed > 0,
    )
}
