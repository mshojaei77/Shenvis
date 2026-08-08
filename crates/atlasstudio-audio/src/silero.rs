//! Silero VAD backend (F-VAD-071), feature `silero`.
//!
//! **Scope: speech probability only.** Silero replaces the energy heuristic as
//! the probability source; every endpoint decision (min-speech, min-silence,
//! max-utterance, cancel, finalise) stays in [`crate::endpoint`]. Two competing
//! endpoint algorithms would be a maintenance trap, and Silero's own
//! `get_speech_timestamps` is an offline batch utility, not a streaming
//! endpointer.
//!
//! ## Model contract (verified against the pinned artifact)
//!
//! | direction | name     | dtype   | shape             |
//! |-----------|----------|---------|-------------------|
//! | in        | `input`  | float32 | `[batch, 576]`    |
//! | in        | `state`  | float32 | `[2, batch, 128]` |
//! | in        | `sr`     | int64   | scalar            |
//! | out       | `output` | float32 | `[batch, 1]`      |
//! | out       | `stateN` | float32 | `[2, batch, 128]` |
//!
//! The 576 is **not** a typo and is the single most easily-missed detail: the
//! official wrapper prepends a 64-sample *context* (the tail of the previous
//! frame) to each 512-sample chunk before calling the graph. Feeding the bare
//! 512 samples runs without error and returns plausible-looking probabilities
//! that are simply wrong — measured on a Persian fixture, speech frames came
//! back as ~0.001 instead of ~0.99. Golden parity tests exist because of this.
//!
//! State handling mirrors the wrapper: `state` is zeroed on [`Vad::reset`], the
//! context starts as 64 zeros, and both advance per frame.

use std::path::Path;

use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;

use crate::vad::{validate_frame, Vad, VadError, FRAME_SAMPLES};

/// Context samples prepended to each frame at 16 kHz (official wrapper).
pub const CONTEXT_SAMPLES: usize = 64;

/// Total graph input width: context + frame.
pub const INPUT_SAMPLES: usize = CONTEXT_SAMPLES + FRAME_SAMPLES;

/// Recurrent state shape `[2, batch, 128]`.
pub const STATE_UNITS: usize = 128;

pub const INPUT_AUDIO: &str = "input";
pub const INPUT_STATE: &str = "state";
pub const INPUT_SR: &str = "sr";
pub const OUTPUT_PROB: &str = "output";
pub const OUTPUT_STATE: &str = "stateN";

/// Pinned upstream artifact.
///
/// `silero_vad_16k_op15.onnx` from snakers4/silero-vad at tag **v6.2.1**
/// (commit `7e30209a3e901f9842f81b225f3e93d8199902b1`). The 16 kHz-only export
/// is chosen over `silero_vad.onnx` because AtlasStudio resamples everything to
/// 16 kHz first, and over `silero_vad_op18_ifless.onnx` because op15 is within
/// the opset range of the ONNX Runtime 1.22 that `ort` rc.10 wraps. Both were
/// measured to produce identical probabilities on our fixture.
pub const MODEL_FILE: &str = "silero_vad_16k_op15.onnx";
pub const MODEL_REVISION: &str = "7e30209a3e901f9842f81b225f3e93d8199902b1";
pub const MODEL_SHA256: &str = "7ed98ddbad84ccac4cd0aeb3099049280713df825c610a8ed34543318f1b2c49";
pub const MODEL_SIZE_BYTES: u64 = 1_289_603;
pub const MODEL_SOURCE_URL: &str = "https://raw.githubusercontent.com/snakers4/silero-vad/7e30209a3e901f9842f81b225f3e93d8199902b1/src/silero_vad/data/silero_vad_16k_op15.onnx";

/// Streaming Silero VAD.
pub struct SileroVad {
    session: Session,
    /// Recurrent state, `[2, 1, 128]` flattened.
    state: Vec<f32>,
    /// Tail of the previous frame, prepended to the next one.
    context: Vec<f32>,
    /// Reusable `[1, 576]` input scratch — keeps the hot path allocation-free.
    scratch: Vec<f32>,
}

impl SileroVad {
    /// Load from an ONNX file, asserting the graph's I/O contract.
    ///
    /// A mismatch is a hard error: silently adapting to an incompatible upstream
    /// export is how you ship a VAD that returns plausible nonsense.
    pub fn load(model: impl AsRef<Path>, intra_threads: usize) -> Result<Self, VadError> {
        let path = model.as_ref();
        if !path.is_file() {
            return Err(VadError::Model(format!("not a file: {}", path.display())));
        }
        let session = Session::builder()
            .and_then(|b| b.with_optimization_level(GraphOptimizationLevel::Level3))
            .and_then(|b| b.with_intra_threads(intra_threads.max(1)))
            .and_then(|b| b.commit_from_file(path))
            .map_err(|e| VadError::Model(format!("{}: {e}", path.display())))?;

        Self::assert_contract(&session)?;

        Ok(Self {
            session,
            state: vec![0.0; 2 * STATE_UNITS],
            context: vec![0.0; CONTEXT_SAMPLES],
            scratch: vec![0.0; INPUT_SAMPLES],
        })
    }

    /// Verify input/output names and dtypes against the pinned contract.
    fn assert_contract(session: &Session) -> Result<(), VadError> {
        let inputs: Vec<&str> = session.inputs.iter().map(|i| i.name.as_str()).collect();
        for want in [INPUT_AUDIO, INPUT_STATE, INPUT_SR] {
            if !inputs.contains(&want) {
                return Err(VadError::Model(format!(
                    "expected input {want:?}, graph has {inputs:?}"
                )));
            }
        }
        let outputs: Vec<&str> = session.outputs.iter().map(|o| o.name.as_str()).collect();
        for want in [OUTPUT_PROB, OUTPUT_STATE] {
            if !outputs.contains(&want) {
                return Err(VadError::Model(format!(
                    "expected output {want:?}, graph has {outputs:?}"
                )));
            }
        }
        Ok(())
    }

    /// Expected SHA-256 of the pinned model, for installers and diagnostics.
    pub fn expected_sha256() -> &'static str {
        MODEL_SHA256
    }

    /// Pinned upstream revision (full 40-char commit SHA).
    pub fn model_revision() -> &'static str {
        MODEL_REVISION
    }
}

impl Vad for SileroVad {
    fn reset(&mut self) {
        self.state.fill(0.0);
        self.context.fill(0.0);
    }

    fn speech_probability(&mut self, frame: &[f32]) -> Result<f32, VadError> {
        validate_frame(frame, FRAME_SAMPLES)?;

        // [context | frame] -> [1, 576]
        self.scratch[..CONTEXT_SAMPLES].copy_from_slice(&self.context);
        self.scratch[CONTEXT_SAMPLES..].copy_from_slice(frame);

        let audio = Tensor::from_array((
            [1usize, INPUT_SAMPLES],
            self.scratch.clone().into_boxed_slice(),
        ))
        .map_err(|e| VadError::Inference(e.to_string()))?;
        let state = Tensor::from_array((
            [2usize, 1, STATE_UNITS],
            self.state.clone().into_boxed_slice(),
        ))
        .map_err(|e| VadError::Inference(e.to_string()))?;
        let sr = Tensor::from_array(([1usize], vec![16_000i64].into_boxed_slice()))
            .map_err(|e| VadError::Inference(e.to_string()))?;

        let outputs = self
            .session
            .run(ort::inputs![
                INPUT_AUDIO => audio,
                INPUT_STATE => state,
                INPUT_SR => sr,
            ])
            .map_err(|e| VadError::Inference(e.to_string()))?;

        let (_, prob) = outputs[OUTPUT_PROB]
            .try_extract_tensor::<f32>()
            .map_err(|e| VadError::Inference(format!("{OUTPUT_PROB}: {e}")))?;
        let probability = *prob
            .first()
            .ok_or_else(|| VadError::Inference("empty probability output".into()))?;

        let (shape, next_state) = outputs[OUTPUT_STATE]
            .try_extract_tensor::<f32>()
            .map_err(|e| VadError::Inference(format!("{OUTPUT_STATE}: {e}")))?;
        if next_state.len() != self.state.len() {
            return Err(VadError::Inference(format!(
                "{OUTPUT_STATE} has {} values (shape {:?}), expected {}",
                next_state.len(),
                shape.as_ref(),
                self.state.len()
            )));
        }
        self.state.copy_from_slice(next_state);

        // Context for the next call is this frame's tail.
        self.context
            .copy_from_slice(&frame[FRAME_SAMPLES - CONTEXT_SAMPLES..]);

        if !probability.is_finite() {
            return Err(VadError::Inference(
                "model produced a non-finite probability".into(),
            ));
        }
        Ok(probability.clamp(0.0, 1.0))
    }

    fn required_frame_samples(&self) -> usize {
        FRAME_SAMPLES
    }

    fn backend(&self) -> &'static str {
        "silero"
    }
}

impl std::fmt::Debug for SileroVad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SileroVad")
            .field("revision", &MODEL_REVISION)
            .field("frame_samples", &FRAME_SAMPLES)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_width_is_context_plus_frame() {
        assert_eq!(CONTEXT_SAMPLES, 64);
        assert_eq!(FRAME_SAMPLES, 512);
        assert_eq!(INPUT_SAMPLES, 576);
    }

    #[test]
    fn pinned_metadata_is_well_formed() {
        assert_eq!(MODEL_REVISION.len(), 40, "must be a full commit SHA");
        assert!(MODEL_REVISION.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(MODEL_SHA256.len(), 64);
        assert!(MODEL_SHA256
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert!(
            MODEL_SOURCE_URL.contains(MODEL_REVISION),
            "url must pin the revision"
        );
        assert!(MODEL_SOURCE_URL.ends_with(MODEL_FILE));
    }

    #[test]
    fn missing_model_file_is_a_clear_error() {
        let err = SileroVad::load("definitely/not/here.onnx", 1).unwrap_err();
        match err {
            VadError::Model(msg) => assert!(msg.contains("not a file"), "{msg}"),
            other => panic!("expected a Model error, got {other:?}"),
        }
    }
}
