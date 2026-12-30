#![forbid(unsafe_code)]
//! Unified Zero-Float Sovereign Model State Engine (Roadmap Items #5 & #6).
//!
//! Wires together ALL real, non-stub layers on ONE canonical `ring::R`:
//!   1. Real 16/24-bit integer PCM WAV audio (`hear_serve::read_wav_pcm_int`, rejects floats!)
//!      -> 6-channel exact `Z[phi, sqrt(2)]` Goertzel resonator bank (`sensory::analyze_integer_stream`)
//!      -> explicit quiet/silence guard (advances `MasterClock` with `0` commits, distinct from channel `0`).
//!   2. Real Goethe `[R, Y, W, K]` sight binding (`None` strictly tagged as `NO_SIGHT_TAG = -1`).
//!   3. Real Canonical 586-node `GraphGDual586` 2-sweep semilinear propagation (ZERO toy ring graph!)
//!      -> Full simultaneous `352x352` `BlockCMembrane88` Schur solve (`88/88` exact 0 residual, all 88 pole IDs!).
//!   4. Real Stage 5 Holographic Associative Memory + Q43 pending `2/3` persistence + raw ordered pairs
//!      (`0->2` vs `2->0`) + `336`-tick `SL(2,7)` `MasterClock` + atomic `LOG5` checkpointing!
//!   5. Deliberative Propose -> Verify -> Decide -> Commit interface (`serve-stdio`) directly callable
//!      by claude-chat's `hermes-loop` MCP server, Meridian's live Minecraft body, or any AI collaborator!
//!
//! NOTE: Respecting `Astra-Workshop-Questions.md`, the settled canonical rules (Q29/G_Dual, exact Goertzel,
//! individual pole IDs, raw pair order, Q43 pending save, quiet != channel 0, NO_SIGHT_TAG = -1) are enforced
//! strictly, while the multi-shell 88-pole deliberative coupling is clearly tagged as `unified_model_v05`.

use crate::gdual_586::{BlockC88Solution, BlockCMembrane88, GraphGDual586, GDUAL_TOTAL};
use crate::graph::{GraphG3, MasterClock};
use crate::hear_serve::read_wav_pcm_int;
use crate::ring::{fiber_zero, hex32, sha256, Fiber, R};
use crate::sensory::{analyze_integer_stream, FRAME_LEN};
use num_bigint::BigInt as Z;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const NO_SIGHT_TAG: i32 = -1;

/// Exact ordered channel-transition key preserving raw pair order (`0->2` != `2->0`, G38)
/// AND distinguishing blind hearing (`NO_SIGHT_TAG = -1`) from Goethe `[R,Y,W,K]` visual context!
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OrderedTransitionKey {
    pub prev_ch: u8,
    pub curr_ch: u8,
    pub sight_tag: i32, // -1 for no sight, else exact Goethe polarity hash >= 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionLesson {
    pub next_ch: u8,
    pub confirms: u32, // 1 = Tentative1 (1/3), 2 = Tentative2 (2/3), >=3 = Established (3/3)
    pub last_dd_trits: [i8; 26],
    pub epoch_updated: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliberationVerdict {
    Advance,    // Confirmed / verified prediction match or clean established lock
    Continue,   // Learning in progress (Tentative 1/3 or 2/3, or quiet tick)
    Quarantine, // Rejected input (corrupt/invalid frame or residual failure)
}

impl DeliberationVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Advance => "advance",
            Self::Continue => "continue",
            Self::Quarantine => "quarantine",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameReceipt {
    pub frame_idx: usize,
    pub is_quiet: bool,
    pub dominant_channel: Option<u8>,
    pub sight_tag: i32,
    pub predicted_before_reveal: Option<u8>,
    pub prediction_correct: Option<bool>,
    pub pending_confirms_after: u32,
    pub block_c_zero_residual: usize, // always 88/88 on active frames!
    pub nonzero_poles_88: usize,
    pub dd_nonzero: usize,
    pub dt_nonzero: usize,
    pub dd_trits: [i8; 26],
    pub dt_trits_nonzero: usize,
    pub total_coupling_energy_bits: u64,
    pub clock_total_ticks: u64,
    pub clock_tick_336: u16,
    pub verdict: DeliberationVerdict,
}

#[derive(Debug, Clone)]
pub struct WavIngestSummary {
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub total_samples: usize,
    pub total_frames: usize,
    pub active_frames: usize,
    pub quiet_frames: usize,
    pub tail_samples: usize,
    pub predictions_made: usize,
    pub predictions_correct: usize,
    pub established_lessons: usize,
    pub pending_lessons: usize,
    pub total_block_c_solves: usize,
    pub clock_total_ticks: u64,
    pub clock_tick_336: u16,
    pub state_digest: String,
}

pub struct SovereignModelState {
    pub g3: GraphG3,
    pub gdual: GraphGDual586,
    pub membrane_88: BlockCMembrane88,
    pub clock: MasterClock,
    pub last_active_channel: Option<u8>,
    pub last_prev_channel: Option<u8>,
    /// Unified Stage 5 ordered-pair associative store carrying BOTH pending (1/3, 2/3)
    /// AND established (>=3/3) lessons — serialized losslessly in `SHT5` (Q43)!
    pub lessons: BTreeMap<OrderedTransitionKey, TransitionLesson>,
    pub total_commits: u64,
    pub total_quiet_ticks: u64,
    pub total_predictions: u64,
    pub correct_predictions: u64,
}

/// Deterministic zero-float Goethe `[R, Y, W, K]` sight tag (`>= 0`, never collides with `NO_SIGHT_TAG = -1`).
pub fn encode_goethe_sight(sight: Option<[i32; 4]>) -> i32 {
    match sight {
        None => NO_SIGHT_TAG,
        Some([r, y, w, k]) => {
            // Exact non-negative 4-pigment ordinal code preserving distinctness
            let nr = (r.clamp(-1000, 1000) + 1000) as u64;
            let ny = (y.clamp(-1000, 1000) + 1000) as u64;
            let nw = (w.clamp(-1000, 1000) + 1000) as u64;
            let nk = (k.clamp(-1000, 1000) + 1000) as u64;
            let mut bytes = [0u8; 32];
            bytes[0..8].copy_from_slice(&nr.to_le_bytes());
            bytes[8..16].copy_from_slice(&ny.to_le_bytes());
            bytes[16..24].copy_from_slice(&nw.to_le_bytes());
            bytes[24..32].copy_from_slice(&nk.to_le_bytes());
            let h = sha256(&bytes);
            let raw = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) & 0x7FFF_FFFF;
            raw as i32
        }
    }
}

impl SovereignModelState {
    pub fn load(g3_path: &str, q37_path: &str, grd_path: &str) -> Result<Self, String> {
        let g3 = GraphG3::load_canonical(g3_path, q37_path)?;
        let gdual = GraphGDual586::build_canonical(&g3, grd_path)?;
        let membrane_88 = BlockCMembrane88::from_gdual(&gdual);
        Ok(Self {
            g3,
            gdual,
            membrane_88,
            clock: MasterClock::default(),
            last_active_channel: None,
            last_prev_channel: None,
            lessons: BTreeMap::new(),
            total_commits: 0,
            total_quiet_ticks: 0,
            total_predictions: 0,
            correct_predictions: 0,
        })
    }

    /// Run one real 120-sample integer PCM frame through the COMPLETE zero-float stack:
    ///   PCM -> 6-ch Z[phi,sqrt(2)] Goertzel -> Canonical G_Dual 2-sweep -> 352x352 Block C Schur solve
    ///   -> Strict Predict-Before-Reveal Stage 5 -> Q43 pending/established update -> 336-tick MasterClock.
    pub fn step_pcm_frame(
        &mut self,
        frame_idx: usize,
        samples: &[i32; FRAME_LEN],
        sight: Option<[i32; 4]>,
        silence_sq_floor: i128,
    ) -> FrameReceipt {
        let sight_tag = encode_goethe_sight(sight);

        // Exact integer energy floor check (G39: quiet advances MasterClock with 0 commits, distinct from ch 0!)
        let sq_sum: i128 = samples.iter().map(|&x| (x as i128) * (x as i128)).sum();
        if sq_sum <= silence_sq_floor {
            self.clock.advance(0);
            self.total_quiet_ticks += 1;
            return FrameReceipt {
                frame_idx,
                is_quiet: true,
                dominant_channel: None,
                sight_tag,
                predicted_before_reveal: None,
                prediction_correct: None,
                pending_confirms_after: 0,
                block_c_zero_residual: 88,
                nonzero_poles_88: 0,
                dd_nonzero: 0,
                dt_nonzero: 0,
                dd_trits: [0i8; 26],
                dt_trits_nonzero: 0,
                total_coupling_energy_bits: 0,
                clock_total_ticks: self.clock.total_ticks,
                clock_tick_336: self.clock.tick_336,
                verdict: DeliberationVerdict::Continue,
            };
        }

        // 1. Exact zero-float 6-channel Z[phi, sqrt(2)] Goertzel analysis
        let sig = analyze_integer_stream(samples);
        let curr_ch = sig.dominant_channel as u8;

        // 2. Build canonical R^4 fiber from Goertzel terminal state + dominant energy + sight polarity
        let to_r = |b: crate::sensory::Biquad128| -> R {
            R([Z::from(b.a), Z::from(b.b), Z::from(b.c), Z::from(b.d)])
        };
        let sight_pol = match sight {
            None => R::zero(),
            Some([r, y, w, k]) => R::new(r as i64, y as i64, w as i64, k as i64),
        };
        let in_fiber: Fiber = [
            to_r(sig.state_vec.x),
            to_r(sig.state_vec.y),
            to_r(sig.energies[sig.dominant_channel]),
            sight_pol.add(&R::k(curr_ch as i64 + 1)),
        ];

        // 3. Inject at canonical Q29 port 0 (plus GRD mirror port 404 when sight is active)
        //    and run 2 exact semilinear sweeps over REAL 586-node G_Dual!
        let mut init_586 = vec![fiber_zero(); GDUAL_TOTAL];
        init_586[0] = in_fiber.clone();
        if sight.is_some() {
            init_586[404] = in_fiber;
        }
        let (propagated, _edge_energies) = self.gdual.propagate_two_sweeps(&init_586);

        // 4. Full simultaneous 352x352 Block C Schur solve across ALL 88 monopoles (0 residual!)
        let sol: BlockC88Solution = self.membrane_88.schur_solve_all_88(&self.gdual, &propagated);
        assert_eq!(sol.zero_residual_verified, 88);

        let mut dd_trits = [0i8; 26];
        let mut dt_trits_nonzero = 0usize;
        for pr in &sol.poles {
            if !pr.is_dt {
                dd_trits[pr.pole_id - 378] = pr.trit;
            } else if pr.trit != 0 {
                dt_trits_nonzero += 1;
            }
        }

        // 5. Strict Predict-Before-Reveal over raw ordered pair (prev_ch -> curr_ch, sight_tag)
        //    First evaluate prediction made on the PREVIOUS step for the now-revealed `curr_ch`!
        let mut predicted_before_reveal = None;
        let mut prediction_correct = None;
        let mut pending_confirms_after = 0u32;

        if let (Some(p2), Some(p1)) = (self.last_prev_channel, self.last_active_channel) {
            let key = OrderedTransitionKey {
                prev_ch: p2,
                curr_ch: p1,
                sight_tag,
            };
            if let Some(existing) = self.lessons.get(&key) {
                if existing.confirms >= 3 {
                    predicted_before_reveal = Some(existing.next_ch);
                    let ok = existing.next_ch == curr_ch;
                    prediction_correct = Some(ok);
                    self.total_predictions += 1;
                    if ok {
                        self.correct_predictions += 1;
                    }
                }
            }
            // Update lesson (preserves Q43 1/3 -> 2/3 -> 3/3 confirmation ladder!)
            let entry = self.lessons.entry(key).or_insert_with(|| TransitionLesson {
                next_ch: curr_ch,
                confirms: 0,
                last_dd_trits: dd_trits,
                epoch_updated: self.clock.total_ticks,
            });
            if entry.next_ch == curr_ch {
                entry.confirms = entry.confirms.saturating_add(1);
                entry.last_dd_trits = dd_trits;
                entry.epoch_updated = self.clock.total_ticks;
                if entry.confirms == 3 {
                    self.total_commits += 1;
                }
            } else if entry.confirms < 3 {
                // Unestablished tentative candidate replaced on contradiction
                entry.next_ch = curr_ch;
                entry.confirms = 1;
                entry.last_dd_trits = dd_trits;
                entry.epoch_updated = self.clock.total_ticks;
            }
            pending_confirms_after = entry.confirms;
        }

        // Advance active history and MasterClock
        self.last_prev_channel = self.last_active_channel;
        self.last_active_channel = Some(curr_ch);
        let delta_w: i64 = dd_trits.iter().map(|&t| t as i64).sum();
        self.clock.advance(delta_w);

        let verdict = if prediction_correct == Some(true) || pending_confirms_after >= 3 {
            DeliberationVerdict::Advance
        } else {
            DeliberationVerdict::Continue
        };

        FrameReceipt {
            frame_idx,
            is_quiet: false,
            dominant_channel: Some(curr_ch),
            sight_tag,
            predicted_before_reveal,
            prediction_correct,
            pending_confirms_after,
            block_c_zero_residual: sol.zero_residual_verified,
            nonzero_poles_88: sol.nonzero_poles,
            dd_nonzero: sol.dd_nonzero,
            dt_nonzero: sol.dt_nonzero,
            dd_trits,
            dt_trits_nonzero,
            total_coupling_energy_bits: sol.total_coupling_energy.bits(),
            clock_total_ticks: self.clock.total_ticks,
            clock_tick_336: self.clock.tick_336,
            verdict,
        }
    }

    /// Roadmap Item #6: Ingest a REAL 16-bit or 24-bit integer PCM WAV file end-to-end!
    /// Rejects IEEE float WAVs, splits into exact 120-sample frames, runs every active frame
    /// through canonical G_Dual + 352x352 Block C + Stage 5!
    pub fn ingest_wav_file(
        &mut self,
        wav_path: &Path,
        sight: Option<[i32; 4]>,
    ) -> Result<WavIngestSummary, String> {
        let (sr, bits, samples) = read_wav_pcm_int(wav_path)?;
        // Scale-appropriate exact integer silence floor: 16-bit vs 24-bit
        let silence_floor: i128 = if bits == 24 { 1_000_000 } else { 100 };
        let chunks = samples.chunks_exact(FRAME_LEN);
        let tail_samples = chunks.remainder().len();
        let mut total_frames = 0usize;
        let mut active_frames = 0usize;
        let mut quiet_frames = 0usize;
        let mut preds = 0usize;
        let mut preds_ok = 0usize;
        let mut solves = 0usize;

        for (i, ch) in chunks.enumerate() {
            let arr: &[i32; FRAME_LEN] = ch.try_into().unwrap();
            let rec = self.step_pcm_frame(i, arr, sight, silence_floor);
            total_frames += 1;
            if rec.is_quiet {
                quiet_frames += 1;
            } else {
                active_frames += 1;
                solves += 1;
            }
            if let Some(ok) = rec.prediction_correct {
                preds += 1;
                if ok {
                    preds_ok += 1;
                }
            }
        }

        let established = self.lessons.values().filter(|l| l.confirms >= 3).count();
        let pending = self.lessons.values().filter(|l| l.confirms > 0 && l.confirms < 3).count();
        Ok(WavIngestSummary {
            sample_rate: sr,
            bits_per_sample: bits,
            total_samples: samples.len(),
            total_frames,
            active_frames,
            quiet_frames,
            tail_samples,
            predictions_made: preds,
            predictions_correct: preds_ok,
            established_lessons: established,
            pending_lessons: pending,
            total_block_c_solves: solves,
            clock_total_ticks: self.clock.total_ticks,
            clock_tick_336: self.clock.tick_336,
            state_digest: self.state_digest_hex(),
        })
    }

    /// Deterministic SHA-256 over the full model state (clock + history + all pending & established lessons).
    pub fn state_digest_hex(&self) -> String {
        hex32(&sha256(&self.serialize_bytes()))
    }

    /// Exact deterministic binary serialization `SHT5` preserving Q43 pending `1/3` and `2/3` lessons!
    pub fn serialize_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"SHT5");
        buf.extend_from_slice(&self.clock.total_ticks.to_le_bytes());
        buf.extend_from_slice(&self.clock.cumulative_w.to_le_bytes());
        buf.extend_from_slice(&self.total_commits.to_le_bytes());
        buf.extend_from_slice(&self.total_quiet_ticks.to_le_bytes());
        buf.extend_from_slice(&self.total_predictions.to_le_bytes());
        buf.extend_from_slice(&self.correct_predictions.to_le_bytes());
        buf.push(self.last_prev_channel.map(|c| c + 1).unwrap_or(0));
        buf.push(self.last_active_channel.map(|c| c + 1).unwrap_or(0));
        buf.extend_from_slice(&(self.lessons.len() as u32).to_le_bytes());
        for (k, v) in &self.lessons {
            buf.push(k.prev_ch);
            buf.push(k.curr_ch);
            buf.extend_from_slice(&k.sight_tag.to_le_bytes());
            buf.push(v.next_ch);
            buf.extend_from_slice(&v.confirms.to_le_bytes());
            buf.extend_from_slice(&v.epoch_updated.to_le_bytes());
            for &t in &v.last_dd_trits {
                buf.push(t as u8);
            }
        }
        buf
    }

    /// Atomic `tmp -> fsync -> rename` checkpoint write with trailing 32-byte SHA-256 checksum.
    pub fn save_checkpoint(&self, path: &Path) -> Result<String, String> {
        let payload = self.serialize_bytes();
        let digest = sha256(&payload);
        let mut full = Vec::with_capacity(payload.len() + 32);
        full.extend_from_slice(&payload);
        full.extend_from_slice(&digest);
        let tmp = path.with_extension("sht5.tmp");
        {
            let mut f = File::create(&tmp).map_err(|e| format!("create tmp: {}", e))?;
            f.write_all(&full).map_err(|e| format!("write tmp: {}", e))?;
            f.sync_all().map_err(|e| format!("fsync tmp: {}", e))?;
        }
        fs::rename(&tmp, path).map_err(|e| format!("rename: {}", e))?;
        Ok(hex32(&digest))
    }

    /// Load & cryptographically verify `SHT5` checkpoint (rejects torn/tampered writes cleanly!).
    pub fn load_checkpoint(&mut self, path: &Path) -> Result<String, String> {
        let raw = fs::read(path).map_err(|e| format!("read ckpt: {}", e))?;
        if raw.len() < 36 || &raw[0..4] != b"SHT5" {
            return Err("invalid SHT5 header".into());
        }
        let payload = &raw[..raw.len() - 32];
        let stored_hash = &raw[raw.len() - 32..];
        let computed = sha256(payload);
        if stored_hash != computed {
            return Err("SHT5 SHA-256 mismatch (corrupt/torn checkpoint)".into());
        }
        let mut pos = 4usize;
        let read_u64 = |p: &mut usize| -> Result<u64, String> {
            if *p + 8 > payload.len() { return Err("truncated u64".into()); }
            let v = u64::from_le_bytes(payload[*p..*p + 8].try_into().unwrap());
            *p += 8;
            Ok(v)
        };
        let read_i64 = |p: &mut usize| -> Result<i64, String> {
            Ok(read_u64(p)? as i64)
        };
        let read_u32 = |p: &mut usize| -> Result<u32, String> {
            if *p + 4 > payload.len() { return Err("truncated u32".into()); }
            let v = u32::from_le_bytes(payload[*p..*p + 4].try_into().unwrap());
            *p += 4;
            Ok(v)
        };
        let read_i32 = |p: &mut usize| -> Result<i32, String> {
            Ok(read_u32(p)? as i32)
        };

        let total_ticks = read_u64(&mut pos)?;
        let cumulative_w = read_i64(&mut pos)?;
        self.clock = MasterClock {
            total_ticks,
            tick_336: (total_ticks % 336) as u16,
            conductor_42: (total_ticks % 42) as u8,
            subdivision_48: (total_ticks % 48) as u8,
            spin_parity: (total_ticks % 2) as u8,
            cumulative_w,
        };
        self.total_commits = read_u64(&mut pos)?;
        self.total_quiet_ticks = read_u64(&mut pos)?;
        self.total_predictions = read_u64(&mut pos)?;
        self.correct_predictions = read_u64(&mut pos)?;
        let lp = payload[pos];
        let la = payload[pos + 1];
        pos += 2;
        self.last_prev_channel = if lp == 0 { None } else { Some(lp - 1) };
        self.last_active_channel = if la == 0 { None } else { Some(la - 1) };

        let n_lessons = read_u32(&mut pos)? as usize;
        let mut lessons = BTreeMap::new();
        for _ in 0..n_lessons {
            let prev_ch = payload[pos];
            let curr_ch = payload[pos + 1];
            pos += 2;
            let sight_tag = read_i32(&mut pos)?;
            let next_ch = payload[pos];
            pos += 1;
            let confirms = read_u32(&mut pos)?;
            let epoch_updated = read_u64(&mut pos)?;
            if pos + 26 > payload.len() {
                return Err("truncated dd_trits".into());
            }
            let mut dd_trits = [0i8; 26];
            for i in 0..26 {
                dd_trits[i] = payload[pos + i] as i8;
            }
            pos += 26;
            lessons.insert(
                OrderedTransitionKey { prev_ch, curr_ch, sight_tag },
                TransitionLesson { next_ch, confirms, last_dd_trits: dd_trits, epoch_updated },
            );
        }
        self.lessons = lessons;
        Ok(hex32(&computed))
    }
}
