#![forbid(unsafe_code)]
//! Live Sovereign Body <-> `shtuka-unified` Zero-Float Sensorimotor Bridge.
//!
//! Connects Meridian's pure-Rust Minecraft 26.4.1 body (`meridian-sovereign-body` `/studio/orla_sense.json`
//! Goethe 4-pigment `[R, Y, W, K]` retinal readout + `ClientboundSound` note-block chime periods)
//! directly into `SovereignModelState` (canonical 586-node `G_Dual` + `352x352` Block C + Stage 5 `SHT5`)
//! with ZERO floating-point operations!
//!
//! Offline-safe by default: does NOT open sockets or mutate Minecraft unless explicitly driven.

use crate::model_state::{FrameReceipt, SovereignModelState};
use crate::sensory::FRAME_LEN;

/// Exact integer snapshot parsed from `meridian-sovereign-body`'s `/studio/orla_sense.json`
/// plus optional heard Minecraft `ClientboundSound` chime period (in exact integer Goertzel period
/// `10, 8, 6, 5, 4, 3`, or `None` for quiet!).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodySenseTick {
    pub tick_id: usize,
    pub sight_rywk: Option<[i32; 4]>, // [R, Y, W, K] integer pixel counts or None (NO_SIGHT_TAG = -1)
    pub chime_period: Option<u8>,     // exact period in {10, 8, 6, 5, 4, 3} or None (quiet)
}

/// Exact integer waveform generator for a heard Minecraft note-block chime period (ZERO floats!).
/// Maps discrete harmonic period classes to exact integer 120-sample waveforms cleanly resolved
/// by the 6-channel `Z[phi, sqrt(2)]` Goertzel bank:
///   period 10 -> ch 0 (phi)
///   period  8 -> ch 1 (sqrt(2))
///   period  6 -> ch 2 (1)
///   period  5 -> ch 3 (phi - 1)
///   period  4 -> ch 4 (0)
///   period  3 -> ch 5 (-1)
pub fn synthesize_exact_chime_pcm(period: Option<u8>) -> [i32; FRAME_LEN] {
    let mut out = [0i32; FRAME_LEN];
    match period {
        None => out,
        Some(10) => {
            let p = [640, 520, 200, -200, -520, -640, -520, -200, 200, 520];
            for i in 0..FRAME_LEN { out[i] = p[i % 10]; }
            out
        }
        Some(8) => {
            let p = [1000, 707, 0, -707, -1000, -707, 0, 707];
            for i in 0..FRAME_LEN { out[i] = p[i % 8]; }
            out
        }
        Some(6) => {
            let p = [1000, 500, -500, -1000, -500, 500];
            for i in 0..FRAME_LEN { out[i] = p[i % 6]; }
            out
        }
        Some(5) => {
            let p = [1000, 309, -809, -809, 309];
            for i in 0..FRAME_LEN { out[i] = p[i % 5]; }
            out
        }
        Some(4) => {
            let p = [1000, 0, -1000, 0];
            for i in 0..FRAME_LEN { out[i] = p[i % 4]; }
            out
        }
        Some(3) => {
            let p = [1000, -500, -500];
            for i in 0..FRAME_LEN { out[i] = p[i % 3]; }
            out
        }
        Some(_) => out,
    }
}

/// Zero-dependency exact integer parser for `meridian-sovereign-body` `/studio/orla_sense.json`
/// expecting integer fields `"r"`, `"y"`, `"w"`, `"k"` (or `"goethe":[r,y,w,k]`).
pub fn parse_orla_sense_rywk(json: &str) -> Result<[i32; 4], String> {
    let extract = |key: &str| -> Result<i32, String> {
        let pat = format!("\"{}\"", key);
        let p = json.find(&pat).ok_or_else(|| format!("missing {}", pat))?;
        let after = &json[p + pat.len()..];
        let colon = after.find(':').ok_or("missing :")?;
        let rest = after[colon + 1..].trim_start();
        let end = rest
            .find(|c: char| !(c == '-' || c.is_ascii_digit()))
            .unwrap_or(rest.len());
        rest[..end].parse::<i32>().map_err(|e| format!("bad {}: {}", key, e))
    };
    if let (Ok(r), Ok(y), Ok(w), Ok(k)) = (extract("r"), extract("y"), extract("w"), extract("k")) {
        return Ok([r, y, w, k]);
    }
    for array_key in ["\"pigment_rywk\"", "\"goethe\""] {
        if let Some(p) = json.find(array_key) {
            let after = &json[p + array_key.len()..];
            let lb = after.find('[').ok_or("missing [")?;
            let rb = after[lb..].find(']').ok_or("missing ]")? + lb;
            let nums: Vec<i32> = after[lb + 1..rb]
                .split(',')
                .map(|s| s.trim().parse::<i32>().map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?;
            if nums.len() == 4 {
                return Ok([nums[0], nums[1], nums[2], nums[3]]);
            }
        }
    }
    Err("could not parse Goethe [R,Y,W,K] from orla_sense JSON".into())
}

/// Drive one live sovereign-body sensory tick through `SovereignModelState` (`G_Dual` + `352x352` Block C + Stage 5).
pub fn step_body_sense_tick(model: &mut SovereignModelState, tick: &BodySenseTick) -> FrameReceipt {
    let pcm = synthesize_exact_chime_pcm(tick.chime_period);
    model.step_pcm_frame(tick.tick_id, &pcm, tick.sight_rywk, 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensory::analyze_integer_stream;

    #[test]
    fn test_all_6_chime_periods_resolve_cleanly_zero_float() {
        let cases: [(u8, usize); 6] = [(10, 0), (8, 1), (6, 2), (5, 3), (4, 4), (3, 5)];
        for (period, expected_ch) in cases {
            let pcm = synthesize_exact_chime_pcm(Some(period));
            let sig = analyze_integer_stream(&pcm);
            assert_eq!(sig.dominant_channel, expected_ch, "period {} must map to ch {}", period, expected_ch);
        }
    }

    #[test]
    fn test_parse_orla_sense_json() {
        let s1 = r#"{"schema":"orla-sense/0.1","r":421,"y":198,"w":84,"k":312}"#;
        assert_eq!(parse_orla_sense_rywk(s1).unwrap(), [421, 198, 84, 312]);
        let s2 = r#"{"goethe":[10,20,30,40]}"#;
        assert_eq!(parse_orla_sense_rywk(s2).unwrap(), [10, 20, 30, 40]);
        let s3 = r#"{"spec":"orla-sense-zero-float/0.1","sight_tag":-1,"pigment_rywk":[12,34,56,78]}"#;
        assert_eq!(parse_orla_sense_rywk(s3).unwrap(), [12, 34, 56, 78]);
    }
}
