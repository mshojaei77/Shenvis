//! ONNX Runtime session wrapper for the Shenava `full_io` exports (TODO 95).
//!
//! Feature-gated behind `shenava` because it links ONNX Runtime. Everything
//! else in this module tree (fbank, CTC, layout, partial policy) is pure Rust
//! and compiles in default CI.
//!
//! Graph contract (verified against the fp16 `full_io` exports):
//!
//! | direction | name                      | dtype   | shape                |
//! |-----------|---------------------------|---------|----------------------|
//! | in        | `processed_signal`        | float16 | `[1, 80, 2005]`      |
//! | in        | `processed_signal_length` | int64   | `[1]` (usable frames)|
//! | out       | `logits`                  | float16 | `[1, steps, 1025]`   |
//! | out       | `encoded_lengths`         | int64   | `[1]` (usable steps) |
//!
//! CPU only for now: `ort` rc.10 ships statically linked CPU binaries, while
//! GPU execution providers need separately shipped provider libraries.

use std::path::Path;

use half::f16;
use ort::session::{builder::GraphOptimizationLevel, RunOptions, Session};
use ort::value::Tensor;

use super::ctc::{greedy_argmax, Vocabulary};
use super::fbank::{Features, FIXED_FRAMES, N_MELS};

pub const INPUT_SIGNAL: &str = "processed_signal";
pub const INPUT_LENGTH: &str = "processed_signal_length";

#[derive(Debug, thiserror::Error)]
pub enum OnnxError {
    #[error("onnx runtime error: {0}")]
    Runtime(String),
    #[error("unexpected graph i/o: {0}")]
    Graph(String),
}

impl From<ort::Error> for OnnxError {
    fn from(e: ort::Error) -> Self {
        OnnxError::Runtime(e.to_string())
    }
}

/// One inference result: the usable logits window plus its class count.
#[derive(Debug, Clone)]
pub struct Logits {
    /// `steps * classes` values, row-major (already trimmed to usable steps).
    pub values: Vec<f32>,
    pub steps: usize,
    pub classes: usize,
}

/// Trim the graph's outputs to the usable logits window.
///
/// Written as a macro rather than a function so it does not have to name
/// `ort`'s lifetime-parametrised output type, which differs between rc builds.
macro_rules! logits_from_outputs {
    ($outputs:expr) => {{
        let outputs = $outputs;
        let (enc_shape, enc) = outputs["encoded_lengths"]
            .try_extract_tensor::<i64>()
            .map_err(|e| OnnxError::Graph(format!("encoded_lengths: {e}")))?;
        if enc.is_empty() {
            return Err(OnnxError::Graph(format!(
                "encoded_lengths is empty (shape {:?})",
                enc_shape.as_ref()
            )));
        }
        let usable_steps = enc[0].max(0) as usize;

        let (shape, logits) = outputs["logits"]
            .try_extract_tensor::<f16>()
            .map_err(|e| OnnxError::Graph(format!("logits: {e}")))?;
        let dims = &**shape;
        if dims.len() != 3 {
            return Err(OnnxError::Graph(format!("logits rank {} != 3", dims.len())));
        }
        let steps_total = dims[1] as usize;
        let classes = dims[2] as usize;
        let steps = usable_steps.min(steps_total);

        let mut values = Vec::with_capacity(steps * classes);
        for v in &logits[..steps * classes] {
            values.push(v.to_f32());
        }
        Logits {
            values,
            steps,
            classes,
        }
    }};
}

/// A loaded Shenava CTC graph. Inference needs `&mut self`
/// (`ort::Session::run` takes `&mut self`), which structurally enforces
/// **one inference in flight** per session.
pub struct ShenavaSession {
    session: Session,
    intra_threads: usize,
}

impl ShenavaSession {
    /// Load a model from an embedded (self-contained) ONNX file, CPU only.
    pub fn load(onnx: impl AsRef<Path>, intra_threads: usize) -> Result<Self, OnnxError> {
        let threads = intra_threads.max(1);
        let session = Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_intra_threads(threads)?
            .commit_from_file(onnx.as_ref())?;

        let has = |names: &[ort::session::Input], want: &str| names.iter().any(|i| i.name == want);
        if !has(&session.inputs, INPUT_SIGNAL) || !has(&session.inputs, INPUT_LENGTH) {
            let got: Vec<&str> = session.inputs.iter().map(|i| i.name.as_str()).collect();
            return Err(OnnxError::Graph(format!(
                "expected inputs [{INPUT_SIGNAL}, {INPUT_LENGTH}], got {got:?}"
            )));
        }
        Ok(Self {
            session,
            intra_threads: threads,
        })
    }

    pub fn intra_threads(&self) -> usize {
        self.intra_threads
    }

    /// Build the graph's two input tensors from a feature block.
    fn inputs(features: &Features) -> Result<(Tensor<f16>, Tensor<i64>), OnnxError> {
        let channel_major = features.to_channel_major();
        let fp16: Vec<f16> = channel_major.iter().map(|v| f16::from_f32(*v)).collect();
        let signal = Tensor::from_array(([1usize, N_MELS, FIXED_FRAMES], fp16.into_boxed_slice()))?;
        let length = Tensor::from_array((
            [1usize],
            vec![features.usable_frames as i64].into_boxed_slice(),
        ))?;
        Ok((signal, length))
    }

    /// Run one utterance's features through the graph.
    ///
    /// Features are transposed to the model's mel-major `[1, 80, 2005]` layout
    /// and cast to fp16 here; the returned logits are already trimmed to
    /// `encoded_lengths` so callers cannot decode padding.
    pub fn infer(&mut self, features: &Features) -> Result<Logits, OnnxError> {
        let (signal, length) = Self::inputs(features)?;
        let outputs = self.session.run(ort::inputs![
            INPUT_SIGNAL => signal,
            INPUT_LENGTH => length,
        ])?;
        Ok(logits_from_outputs!(&outputs))
    }

    /// Same as [`ShenavaSession::infer`], but under a [`RunOptions`] so another
    /// thread can [`RunOptions::terminate`] the decode.
    ///
    /// A terminated run returns `Err(OnnxError::Runtime(..))`; callers treat
    /// that as "no result", not as a user-visible failure.
    pub fn infer_with(
        &mut self,
        features: &Features,
        run_options: &RunOptions,
    ) -> Result<Logits, OnnxError> {
        let (signal, length) = Self::inputs(features)?;
        let outputs = self.session.run_with_options(
            ort::inputs![
                INPUT_SIGNAL => signal,
                INPUT_LENGTH => length,
            ],
            run_options,
        )?;
        Ok(logits_from_outputs!(&outputs))
    }

    /// Convenience: features → logits → greedy CTC → raw transcript.
    pub fn transcribe(
        &mut self,
        features: &Features,
        vocab: &Vocabulary,
    ) -> Result<String, OnnxError> {
        let logits = self.infer(features)?;
        let ids = greedy_argmax(&logits.values, logits.steps, logits.classes);
        Ok(vocab.decode_ids(&ids))
    }
}

impl std::fmt::Debug for ShenavaSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShenavaSession")
            .field("intra_threads", &self.intra_threads)
            .finish_non_exhaustive()
    }
}
