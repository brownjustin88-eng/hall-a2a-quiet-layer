//! K04, D04, Q43-Q46: Full-Key Read/Write Stage 5 Associative Memory,
//! Exact Guarded S=729 + BigInt Rational Momentum, and Atomic Versioned Checkpoints
//! with SHA-256 integrity verification and torn-write rollback.

use crate::gemini_stage5::{link_a_to_b, pack_stage5_key, shortlex_reduce, unlink_a_to_b, Biquad128, BoundConcept, Vec2Bq};
use crate::ring::{fiber_read_bytes, fiber_write_bytes, sha256, Fiber};
use crate::graph::MasterClock;
use num_bigint::BigInt as Z;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Full-key Stage 5 lookup address (K04 + D04):
///   - `lag_tuple`: adaptive history [y_{t-L}, ..., y_{t-1}] (phase-invariant!)
///   - `route_sig`: SHA-256 of live G(3) transported fiber + Block C boundary state + H3 operator
///                  (causally binds Stage 5 memory to the physical graph & path!)
///   - `momentum_sign`: quantized optimizer momentum sign in {-1, 0, +1} (Q44)
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stage5Key {
    pub lag_tuple: Vec<i64>,
    pub route_sig: [u8; 32],
    pub momentum_sign: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage5Record {
    /// Pole-402 forward-transported geometric wave packet!
    /// Prediction is NOT read from a plaintext integer — it MUST be physically reverse-transported
    /// through live G(3) and decoded from exact fiber coordinates (e_1 -> +7, e_1+e_4 -> +49)!
    pub transported_pole402_fiber: Fiber,
    pub coxeter_word: Vec<u8>, // H_3 ShortLex word in {0, 1, 2}*
    pub confirms: u32,
    pub epoch_committed: u64,
    // Metadata (NOT primary hash key — solves Q29 phase-confirmation mismatch!)
    pub phase_mod42: u8,
    pub ps13: i64,
    pub ps7: i64,
    pub f47: u8,
}


/// Full-weight Stage 5 Holographic lookup key (supports full [-364, 364] balanced-ternary weights
/// and sensory context, bound to canonical ShortLex word and live Q29 causal route_sig).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HolographicKey {
    /// Build Plan v2 Fix 5 (Spec(Z) 1440 L7587) + Astra 28 Dec: the lesson is FOUND by
    /// (lag_tuple, momentum_sign) alone. Candidate word, H3 ID, route, phase live in the record,
    /// so a changed candidate lands in the same bucket and shows up as a collision (lag growth).
    pub lag_tuple: Vec<i16>,
    pub momentum_sign: i8,
}

/// 7-bit sentinel: sensory word uses generators outside H3's {0,1,2} (no stated S3..S7 map).
pub const H3_ID_NONE: u8 = 0x7F;

/// Exact 120-way H3 ID of a word in {0,1,2}*: index of its group element in handshake.rs's
/// ShortLex h3_dictionary(). Same composition order as the dictionary BFS.
pub fn h3_id_of_word(word: &[u8]) -> u8 {
    use crate::handshake::{h3_dictionary, h3_reflect, simple_root, Basis3};
    use std::sync::OnceLock;
    static DICT: OnceLock<BTreeMap<Basis3, u8>> = OnceLock::new();
    if word.iter().any(|&g| g > 2) {
        return H3_ID_NONE;
    }
    let dict = DICT.get_or_init(|| {
        h3_dictionary().into_iter().enumerate().map(|(i, (b, _))| (b, i as u8)).collect()
    });
    let mut basis: Basis3 = std::array::from_fn(simple_root);
    for &g in word {
        basis = std::array::from_fn(|j| h3_reflect(&basis[j], g));
    }
    *dict.get(&basis).expect("H3 element must be in the 120-element dictionary")
}

/// Complete Stage 5 Holographic Memory Record:
/// Stores Gemini's full BoundConcept (64-bit Stage5Word + canonical ShortLex word +
/// coupled Torus A + retained Torus B) PLUS the Q29 pole-402 transported fiber.
/// Per Codex & Gemini Part 6A, exact symplectic recall requires ALL THREE (word, coupled_a, visual_b).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolographicStage5Entry {
    pub concept: BoundConcept,
    /// Full sensory word (S0..S7 letters) as observed, kept whole next to the H3 ID.
    pub sensory_word: Vec<u8>,
    /// 120-way H3 ID (0..=119) or H3_ID_NONE.
    pub h3_id: u8,
    /// Live Q29 causal route signature at commit time.
    pub route_sig: [u8; 32],
    pub transported_pole402_fiber: Fiber,
    pub confirms: u32,
    pub epoch_committed: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stage5Memory {
    pub entries: BTreeMap<Stage5Key, Stage5Record>,
    pub holographic_entries: BTreeMap<HolographicKey, Vec<HolographicStage5Entry>>,
    pub read_hits: u64,
    pub read_misses: u64,
    pub write_commits: u64,
}

impl Stage5Memory {
    pub fn commit(&mut self, key: Stage5Key, rec: Stage5Record) {
        self.entries.insert(key, rec);
        self.write_commits += 1;
    }

    pub fn lookup(&mut self, key: &Stage5Key) -> Option<&Stage5Record> {
        let hit = self.entries.get(key);
        if hit.is_some() {
            self.read_hits += 1;
        } else {
            self.read_misses += 1;
        }
        hit
    }

    pub fn remove(&mut self, key: &Stage5Key) -> Option<Stage5Record> {
        self.entries.remove(key)
    }

    /// Commit a full [-364, 364] weight + action trit into the key's multi-entry bucket using
    /// Gemini's exact symplectic linking L_{A -> B}. A repeat of the same candidate (same canonical
    /// sensory word, route and decoded lesson) adds a confirm; a different candidate is kept beside it.
    #[allow(clippy::too_many_arguments)]
    pub fn commit_holographic_weight(
        &mut self,
        key: HolographicKey,
        sensory_word: &[u8],
        route_sig: [u8; 32],
        weight: i16,
        action_trit: i8,
        stair_trit: i8,
        visual_b: Vec2Bq,
        transported_pole402_fiber: Fiber,
        theta42: u8,
        confirms: u32,
        epoch_committed: u64,
    ) -> Result<u64, String> {
        if !(-364..=364).contains(&weight) {
            return Err(format!("weight {} out of [-364, 364]", weight));
        }
        if !(-1..=1).contains(&action_trit) {
            return Err(format!("action_trit {} out of [-1, 1]", action_trit));
        }
        let canonical = shortlex_reduce(sensory_word);
        let h3_id = h3_id_of_word(&canonical);
        let psi_a = Vec2Bq {
            x: Biquad128::new(weight as i128, action_trit as i128, 1, 1),
            y: Biquad128::new((weight as i128) * (action_trit as i128), stair_trit as i128, 0, 1),
        };
        let (coupled_a, kept_b) = link_a_to_b(psi_a, visual_b);
        let stage5_key = pack_stage5_key(&canonical, coupled_a, theta42 % 42, 0x0);
        let bucket = self.holographic_entries.entry(key).or_default();
        if let Some(e) = bucket.iter_mut().find(|e| {
            e.sensory_word == sensory_word
                && e.concept.shortlex_word == canonical
                && e.route_sig == route_sig
                && Self::verify_entry(e) == Some((weight, action_trit, e.concept.stage5_key))
        }) {
            e.confirms = e.confirms.saturating_add(confirms);
            self.write_commits += 1;
            return Ok(e.concept.stage5_key);
        }
        bucket.push(HolographicStage5Entry {
            concept: BoundConcept { stage5_key, shortlex_word: canonical, coupled_a, visual_b: kept_b },
            sensory_word: sensory_word.to_vec(),
            h3_id,
            route_sig,
            transported_pole402_fiber,
            confirms,
            epoch_committed,
        });
        self.write_commits += 1;
        Ok(stage5_key)
    }

    /// Exact integrity check of one record via L_{A -> B}^{-1}; None on any mismatch.
    pub fn verify_entry(entry: &HolographicStage5Entry) -> Option<(i16, i8, u64)> {
        let theta42 = ((entry.concept.stage5_key >> 16) & 0x3F) as u8;
        let e_shed_flag = (entry.concept.stage5_key & 0xF) as u8;
        let expected = pack_stage5_key(&entry.concept.shortlex_word, entry.concept.coupled_a, theta42, e_shed_flag);
        if entry.concept.stage5_key != expected || entry.h3_id != h3_id_of_word(&entry.concept.shortlex_word) {
            return None;
        }
        let a = unlink_a_to_b(entry.concept.coupled_a, entry.concept.visual_b);
        if a.x.c != 1 || a.x.d != 1 || a.y.d != 1 {
            return None;
        }
        let (w, act) = (a.x.a, a.x.b);
        if !(-364..=364).contains(&w) || !(-1..=1).contains(&act) || a.y.a != w * act {
            return None;
        }
        Some((w as i16, act as i8, entry.concept.stage5_key))
    }

    /// Best verified record in the bucket for this live route: most confirms, then earliest epoch.
    pub fn get_holographic_entry(&self, key: &HolographicKey, route_sig: &[u8; 32]) -> Option<&HolographicStage5Entry> {
        self.holographic_entries.get(key)?.iter()
            .filter(|e| &e.route_sig == route_sig && Self::verify_entry(e).is_some())
            .max_by(|a, b| a.confirms.cmp(&b.confirms).then(b.epoch_committed.cmp(&a.epoch_committed)))
    }

    /// Order-preserving lookup: matches exact raw `sensory_word` alongside `route_sig` so distinct
    /// ordered pairs (`0->2` vs `2->0`, or `[1,1]` vs `[]`) NEVER collide even when sharing a reduced word!
    pub fn get_holographic_entry_ordered(
        &self,
        key: &HolographicKey,
        route_sig: &[u8; 32],
        raw_word: &[u8],
    ) -> Option<&HolographicStage5Entry> {
        self.holographic_entries.get(key)?.iter()
            .filter(|e| &e.route_sig == route_sig && e.sensory_word.as_slice() == raw_word && Self::verify_entry(e).is_some())
            .max_by(|a, b| a.confirms.cmp(&b.confirms).then(b.epoch_committed.cmp(&a.epoch_committed)))
    }

    /// Recall the best verified lesson for (lag_tuple, momentum_sign) on the live route.
    /// Returns None on miss or integrity mismatch, never a default.
    pub fn recall_holographic_weight(&mut self, key: &HolographicKey, route_sig: &[u8; 32]) -> Option<(i16, i8, u64)> {
        let hit = self.get_holographic_entry(key, route_sig).and_then(Self::verify_entry);
        if hit.is_some() { self.read_hits += 1 } else { self.read_misses += 1 }
        hit
    }

    /// Order-preserving recall: matches exact raw `sensory_word` + `route_sig` + symplectic unlink.
    pub fn recall_holographic_weight_ordered(
        &mut self,
        key: &HolographicKey,
        route_sig: &[u8; 32],
        raw_word: &[u8],
    ) -> Option<(i16, i8, u64)> {
        let hit = self.get_holographic_entry_ordered(key, route_sig, raw_word).and_then(Self::verify_entry);
        if hit.is_some() { self.read_hits += 1 } else { self.read_misses += 1 }
        hit
    }

    /// Collision signal for adaptive lag growth (Build Plan v2 Fix 7): the bucket holds more than
    /// one distinct candidate (raw ordered word, reduced word, or decoded lesson) for the same lag key.
    pub fn bucket_conflict(&self, key: &HolographicKey) -> bool {
        let Some(bucket) = self.holographic_entries.get(key) else { return false };
        let mut seen = std::collections::BTreeSet::new();
        for e in bucket {
            seen.insert((e.sensory_word.clone(), e.concept.shortlex_word.clone(), Self::verify_entry(e).map(|(w, a, _)| (w, a))));
        }
        seen.len() > 1
    }

    pub fn holographic_record_count(&self) -> usize {
        self.holographic_entries.values().map(|b| b.len()).sum()
    }
}

/// Q45-Q46: Exact zero-float rational momentum m' = (9*m + d)/10.
/// Keeps BOTH the fast S=729 scaled fixed-point guard AND exact BigInt numerator M_T / 10^T
/// so boundary half-integer ties are ALWAYS 100% bit-exact (zero float drift!).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactMomentum {
    pub scaled_729: i64,       // fast S=729 guard (6 fractional trits)
    pub exact_num: Z,          // M_T such that m_T = M_T / 10^steps
    pub steps: u32,
    pub fallback_triggers: u64,
}

impl Default for ExactMomentum {
    fn default() -> Self {
        Self {
            scaled_729: 0,
            exact_num: Z::from(0),
            steps: 0,
            fallback_triggers: 0,
        }
    }
}

fn round_half_even_i64(num: i64, den: i64) -> i64 {
    let q = num / den;
    let r = (num % den).abs();
    let two_r = r * 2;
    if two_r < den {
        q
    } else if two_r > den {
        if num >= 0 { q + 1 } else { q - 1 }
    } else {
        // Exact tie: round to even
        if q % 2 == 0 { q } else if num >= 0 { q + 1 } else { q - 1 }
    }
}

fn round_half_even_big(num: &Z, den: &Z) -> i64 {
    let q = num / den;
    let mut r = num % den;
    let zero = Z::from(0);
    if r < zero {
        r = -r;
    }
    let two_r = &r * 2;
    let res = if two_r < *den {
        q
    } else if two_r > *den {
        if *num >= zero { q + 1 } else { q - 1 }
    } else {
        if (&q % 2) == zero { q } else if *num >= zero { q + 1 } else { q - 1 }
    };
    // Result is bounded by [-1, +1] for d in {-1, 0, +1}
    if res > Z::from(0) { 1 } else if res < Z::from(0) { -1 } else { 0 }
}

impl ExactMomentum {
    pub fn update(&mut self, d: i64) -> i64 {
        // Fast S=729 update: r' = round_even((9*r + 729*d)/10)
        self.scaled_729 = round_half_even_i64(9 * self.scaled_729 + 729 * d, 10);
        // Exact rational update: M_{t+1} = 9 * M_t + d * 10^t, den = 10^{t+1}
        let ten_pow_t = Z::from(10).pow(self.steps);
        self.exact_num = &self.exact_num * 9 + &ten_pow_t * d;
        self.steps += 1;

        // Guard zone check: within 2/729 of +-0.5 (i.e. |scaled_729| in [362..=367]) triggers exact BigInt tie-breaker
        let abs_s = self.scaled_729.abs();
        if (362..=367).contains(&abs_s) {
            self.fallback_triggers += 1;
            let den = Z::from(10).pow(self.steps);
            round_half_even_big(&self.exact_num, &den)
        } else {
            round_half_even_i64(self.scaled_729, 729)
        }
    }

    pub fn sign(&self) -> i8 {
        let zero = Z::from(0);
        if self.exact_num > zero {
            1
        } else if self.exact_num < zero {
            -1
        } else {
            0
        }
    }

    pub fn clear(&mut self) {
        self.scaled_729 = 0;
        self.exact_num = Z::from(0);
        self.steps = 0;
    }
}

/// Tentative (1/3 or 2/3) pending candidate persisted across cold restart under Q43!
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRecord {
    pub target_inc: i64,
    pub confirms: u32,
    pub coxeter_word: Vec<u8>,
}

/// Atomic versioned checkpoint (Q43): tmp -> fsync -> atomic rename, SHA-256 trailer,
/// torn-write detection, sequence deduplication, and full pending 2/3 state persistence (`LOG5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineCheckpoint {
    pub magic: [u8; 4],
    pub epoch: u64,
    pub last_applied_seq: u64,
    pub clock: MasterClock,
    pub current_lag: usize,
    pub quarantine_count: u64,
    pub stage5: Stage5Memory,
    pub momentum: ExactMomentum,
    pub replay_buffer: Vec<([i64; 2], i64)>,
    pub history: Vec<i64>,
    pub pending: BTreeMap<Stage5Key, PendingRecord>,
}

const CKPT_MAGIC_V4: [u8; 4] = *b"LOG4"; // Legacy LOG4 (loads cleanly with empty pending)
const CKPT_MAGIC: [u8; 4] = *b"LOG5";    // LOG5: Q43 full pending 2/3 candidate persistence

impl EngineCheckpoint {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&CKPT_MAGIC);
        out.extend_from_slice(&self.epoch.to_le_bytes());
        out.extend_from_slice(&self.last_applied_seq.to_le_bytes());
        out.extend_from_slice(&self.clock.total_ticks.to_le_bytes());
        out.extend_from_slice(&self.clock.tick_336.to_le_bytes());
        out.push(self.clock.conductor_42);
        out.push(self.clock.subdivision_48);
        out.push(self.clock.spin_parity);
        out.extend_from_slice(&self.clock.cumulative_w.to_le_bytes());
        out.extend_from_slice(&(self.current_lag as u32).to_le_bytes());
        out.extend_from_slice(&self.quarantine_count.to_le_bytes());
        // Momentum
        out.extend_from_slice(&self.momentum.scaled_729.to_le_bytes());
        out.extend_from_slice(&self.momentum.steps.to_le_bytes());
        let mb = self.momentum.exact_num.to_signed_bytes_le();
        out.extend_from_slice(&(mb.len() as u32).to_le_bytes());
        out.extend_from_slice(&mb);
        // Replay buffer
        out.extend_from_slice(&(self.replay_buffer.len() as u32).to_le_bytes());
        for &(k, y) in &self.replay_buffer {
            out.extend_from_slice(&k[0].to_le_bytes());
            out.extend_from_slice(&k[1].to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
        }
        // Stage 5 table
        out.extend_from_slice(&(self.stage5.entries.len() as u32).to_le_bytes());
        for (k, r) in &self.stage5.entries {
            out.extend_from_slice(&(k.lag_tuple.len() as u32).to_le_bytes());
            for &v in &k.lag_tuple {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&k.route_sig);
            out.push(k.momentum_sign as u8);
            fiber_write_bytes(&r.transported_pole402_fiber, &mut out);
            out.extend_from_slice(&(r.coxeter_word.len() as u32).to_le_bytes());
            out.extend_from_slice(&r.coxeter_word);
            out.extend_from_slice(&r.confirms.to_le_bytes());
            out.extend_from_slice(&r.epoch_committed.to_le_bytes());
            out.push(r.phase_mod42);
            out.extend_from_slice(&r.ps13.to_le_bytes());
            out.extend_from_slice(&r.ps7.to_le_bytes());
            out.push(r.f47);
        }
        // Holographic Stage 5 table (word + coupled_a + visual_b + pole-402 fiber)
        out.extend_from_slice(&(self.stage5.holographic_entries.len() as u32).to_le_bytes());
        for (hk, bucket) in &self.stage5.holographic_entries {
            out.extend_from_slice(&(hk.lag_tuple.len() as u32).to_le_bytes());
            for &v in &hk.lag_tuple {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(hk.momentum_sign as u8);
            out.extend_from_slice(&(bucket.len() as u32).to_le_bytes());
            for he in bucket {
                out.extend_from_slice(&(he.sensory_word.len() as u32).to_le_bytes());
                out.extend_from_slice(&he.sensory_word);
                out.push(he.h3_id);
                out.extend_from_slice(&he.route_sig);
                he.concept.write_bytes(&mut out);
                fiber_write_bytes(&he.transported_pole402_fiber, &mut out);
                out.extend_from_slice(&he.confirms.to_le_bytes());
                out.extend_from_slice(&he.epoch_committed.to_le_bytes());
            }
        }
        // History sequence (persisted across restart!)
        out.extend_from_slice(&(self.history.len() as u32).to_le_bytes());
        for &h in &self.history {
            out.extend_from_slice(&h.to_le_bytes());
        }
        // Q43: Pending tentative candidates (persists 1/3 and 2/3 confirmations across cold restart!)
        out.extend_from_slice(&(self.pending.len() as u32).to_le_bytes());
        for (pk, pr) in &self.pending {
            out.extend_from_slice(&(pk.lag_tuple.len() as u32).to_le_bytes());
            for &v in &pk.lag_tuple {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&pk.route_sig);
            out.push(pk.momentum_sign as u8);
            out.extend_from_slice(&pr.target_inc.to_le_bytes());
            out.extend_from_slice(&pr.confirms.to_le_bytes());
            out.extend_from_slice(&(pr.coxeter_word.len() as u32).to_le_bytes());
            out.extend_from_slice(&pr.coxeter_word);
        }
        // Append SHA-256 trailer over entire payload
        let digest = sha256(&out);
        out.extend_from_slice(&digest);
        out
    }

    pub fn from_bytes(raw: &[u8]) -> Result<Self, String> {
        if raw.len() < 4 + 32 {
            return Err("torn_write: file too short".into());
        }
        let (payload, trailer) = raw.split_at(raw.len() - 32);
        let expected = sha256(payload);
        if trailer != expected {
            return Err("checksum_mismatch: torn write or corruption detected".into());
        }
        let mut s = payload;
        let magic_bytes: [u8; 4] = s[..4].try_into().unwrap();
        let has_pending = if magic_bytes == CKPT_MAGIC {
            true
        } else if magic_bytes == CKPT_MAGIC_V4 {
            false
        } else {
            return Err("bad checkpoint magic".into());
        };
        s = &s[4..];
        let read_u64 = |sl: &mut &[u8]| -> Result<u64, String> {
            if sl.len() < 8 { return Err("eof u64".into()); }
            let v = u64::from_le_bytes(sl[..8].try_into().unwrap());
            *sl = &sl[8..];
            Ok(v)
        };
        let read_i64 = |sl: &mut &[u8]| -> Result<i64, String> {
            if sl.len() < 8 { return Err("eof i64".into()); }
            let v = i64::from_le_bytes(sl[..8].try_into().unwrap());
            *sl = &sl[8..];
            Ok(v)
        };
        let read_u32 = |sl: &mut &[u8]| -> Result<u32, String> {
            if sl.len() < 4 { return Err("eof u32".into()); }
            let v = u32::from_le_bytes(sl[..4].try_into().unwrap());
            *sl = &sl[4..];
            Ok(v)
        };
        let read_u16 = |sl: &mut &[u8]| -> Result<u16, String> {
            if sl.len() < 2 { return Err("eof u16".into()); }
            let v = u16::from_le_bytes(sl[..2].try_into().unwrap());
            *sl = &sl[2..];
            Ok(v)
        };
        let read_u8 = |sl: &mut &[u8]| -> Result<u8, String> {
            if sl.is_empty() { return Err("eof u8".into()); }
            let v = sl[0];
            *sl = &sl[1..];
            Ok(v)
        };

        let epoch = read_u64(&mut s)?;
        let last_applied_seq = read_u64(&mut s)?;
        let clock = MasterClock {
            total_ticks: read_u64(&mut s)?,
            tick_336: read_u16(&mut s)?,
            conductor_42: read_u8(&mut s)?,
            subdivision_48: read_u8(&mut s)?,
            spin_parity: read_u8(&mut s)?,
            cumulative_w: read_i64(&mut s)?,
        };
        let current_lag = read_u32(&mut s)? as usize;
        let quarantine_count = read_u64(&mut s)?;

        let scaled_729 = read_i64(&mut s)?;
        let steps = read_u32(&mut s)?;
        let mlen = read_u32(&mut s)? as usize;
        if s.len() < mlen { return Err("eof momentum".into()); }
        let exact_num = Z::from_signed_bytes_le(&s[..mlen]);
        s = &s[mlen..];
        let momentum = ExactMomentum { scaled_729, exact_num, steps, fallback_triggers: 0 };

        let rlen = read_u32(&mut s)? as usize;
        let mut replay_buffer = Vec::with_capacity(rlen);
        for _ in 0..rlen {
            let k0 = read_i64(&mut s)?;
            let k1 = read_i64(&mut s)?;
            let y = read_i64(&mut s)?;
            replay_buffer.push(([k0, k1], y));
        }

        let slen = read_u32(&mut s)? as usize;
        let mut stage5 = Stage5Memory::default();
        for _ in 0..slen {
            let l_len = read_u32(&mut s)? as usize;
            let mut lag_tuple = Vec::with_capacity(l_len);
            for _ in 0..l_len {
                lag_tuple.push(read_i64(&mut s)?);
            }
            if s.len() < 32 { return Err("eof route_sig".into()); }
            let mut route_sig = [0u8; 32];
            route_sig.copy_from_slice(&s[..32]);
            s = &s[32..];
            let momentum_sign = read_u8(&mut s)? as i8;
            let transported_pole402_fiber = fiber_read_bytes(&mut s)?;
            let w_len = read_u32(&mut s)? as usize;
            if s.len() < w_len { return Err("eof coxeter_word".into()); }
            let coxeter_word = s[..w_len].to_vec();
            s = &s[w_len..];
            let confirms = read_u32(&mut s)?;
            let epoch_committed = read_u64(&mut s)?;
            let phase_mod42 = read_u8(&mut s)?;
            let ps13 = read_i64(&mut s)?;
            let ps7 = read_i64(&mut s)?;
            let f47 = read_u8(&mut s)?;
            stage5.entries.insert(
                Stage5Key { lag_tuple, route_sig, momentum_sign },
                Stage5Record {
                    transported_pole402_fiber,
                    coxeter_word,
                    confirms,
                    epoch_committed,
                    phase_mod42,
                    ps13,
                    ps7,
                    f47,
                },
            );
        }
        let hlen = read_u32(&mut s)? as usize;
        for _ in 0..hlen {
            let l_len = read_u32(&mut s)? as usize;
            let mut lag_tuple = Vec::with_capacity(l_len);
            for _ in 0..l_len {
                lag_tuple.push(read_u16(&mut s)? as i16);
            }
            let momentum_sign = read_u8(&mut s)? as i8;
            let n = read_u32(&mut s)? as usize;
            let mut bucket = Vec::with_capacity(n);
            for _ in 0..n {
                let w_len = read_u32(&mut s)? as usize;
                if s.len() < w_len { return Err("eof holo sensory_word".into()); }
                let sensory_word = s[..w_len].to_vec();
                s = &s[w_len..];
                let h3_id = read_u8(&mut s)?;
                if s.len() < 32 { return Err("eof holo route_sig".into()); }
                let mut route_sig = [0u8; 32];
                route_sig.copy_from_slice(&s[..32]);
                s = &s[32..];
                let concept = BoundConcept::read_bytes(&mut s)?;
                let transported_pole402_fiber = fiber_read_bytes(&mut s)?;
                let confirms = read_u32(&mut s)?;
                let epoch_committed = read_u64(&mut s)?;
                bucket.push(HolographicStage5Entry {
                    concept, sensory_word, h3_id, route_sig, transported_pole402_fiber, confirms, epoch_committed,
                });
            }
            stage5.holographic_entries.insert(HolographicKey { lag_tuple, momentum_sign }, bucket);
        }
        let hist_len = read_u32(&mut s)? as usize;
        let mut history = Vec::with_capacity(hist_len);
        for _ in 0..hist_len {
            history.push(read_i64(&mut s)?);
        }
        let mut pending = BTreeMap::new();
        if has_pending {
            let p_len = read_u32(&mut s)? as usize;
            for _ in 0..p_len {
                let l_len = read_u32(&mut s)? as usize;
                let mut lag_tuple = Vec::with_capacity(l_len);
                for _ in 0..l_len {
                    lag_tuple.push(read_i64(&mut s)?);
                }
                if s.len() < 32 { return Err("eof pending route_sig".into()); }
                let mut route_sig = [0u8; 32];
                route_sig.copy_from_slice(&s[..32]);
                s = &s[32..];
                let momentum_sign = read_u8(&mut s)? as i8;
                let target_inc = read_i64(&mut s)?;
                let confirms = read_u32(&mut s)?;
                let w_len = read_u32(&mut s)? as usize;
                if s.len() < w_len { return Err("eof pending coxeter_word".into()); }
                let coxeter_word = s[..w_len].to_vec();
                s = &s[w_len..];
                pending.insert(
                    Stage5Key { lag_tuple, route_sig, momentum_sign },
                    PendingRecord { target_inc, confirms, coxeter_word },
                );
            }
        }
        if !s.is_empty() {
            return Err(format!("trailing bytes in checkpoint: {}", s.len()));
        }
        Ok(Self {
            magic: magic_bytes,
            epoch,
            last_applied_seq,
            clock,
            current_lag,
            quarantine_count,
            stage5,
            momentum,
            replay_buffer,
            history,
            pending,
        })
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
        let bytes = self.to_bytes();
        {
            let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(&bytes).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// Load `primary`; if torn/corrupted, automatically roll back to `fallback`.
    pub fn load_with_rollback(primary: &Path, fallback: &Path) -> Result<(Self, bool), String> {
        if let Ok(raw) = fs::read(primary) {
            if let Ok(ckpt) = Self::from_bytes(&raw) {
                return Ok((ckpt, false));
            }
        }
        let raw_fb = fs::read(fallback).map_err(|e| format!("rollback read failed: {}", e))?;
        let ckpt = Self::from_bytes(&raw_fb)?;
        Ok((ckpt, true))
    }
}
