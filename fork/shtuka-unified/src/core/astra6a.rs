// Source contracts: Gemini 1711 Part 6A, Workshop.md lines 16-24,
// logos_mc_core v0.3.0 domains.rs G22 and learner.rs step_causal.
// Keep the two observation types separate. No implied channel -> ratio conversion.
use crate::{learner::{CausalLogosEngine,StepTrace}, sensory::*};

pub fn bind_frame(mem:&mut CrossModalEngine, pcm:&[i32;FRAME_LEN], events:&[RetinalEvent])
 -> Result<BoundConcept,u8> {
    let audio=analyze_integer_stream(pcm);
    let vision=encode_retinal_events(events);
    let key=mem.ingest_multimodal(&audio,&vision)?;
    // Same canonical word as ingest_multimodal. Use the full word for retrieval.
    let c=audio.dominant_channel as u8;
    let word=shortlex_reduce(&[c,(vision.cortex_node%8) as u8,(c+3)%8,(c+3)%8,(c+2)%8]);
    let record=mem.memory[&word].clone();
    assert_eq!(record.stage5_key,key);
    assert_eq!(mem.recall_audio_from_concept(&word),Some((audio.state_vec,vision.pigment_state)));
    Ok(record)
}

pub enum Feedback { Hold, Unknown, Scored(StepTrace) }

// Pass the sealed prediction to the observation source before receiving the pair.
// The engine alone handles confirmation, graph transport, boundary checks and commit.
pub fn ratio_tick(eng:&mut CausalLogosEngine, seq:u64, reveal:impl FnOnce(Option<i64>)->(i64,i64))->Feedback {
    assert!(seq>eng.last_applied_seq);
    let prediction=eng.predict_next(&eng.history.clone());
    let (hi,lo)=reveal(prediction);
    if hi==0 || lo==0 {return Feedback::Hold}
    let (h,l)=(i128::from(hi),i128::from(lo));
    let actual=if h>0 && l>0 && 2*h==3*l {49}
      else if h>0 && l>0 && 8*h==9*l {7}
      else {return Feedback::Unknown};
    let trace=eng.step_causal(seq,actual,None);
    assert_eq!(prediction,trace.predicted_before_reveal);
    Feedback::Scored(trace)
}
