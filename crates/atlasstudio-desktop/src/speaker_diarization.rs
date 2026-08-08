//! Local speaker labelling for long sessions.
//!
//! The audio worker already gives us bounded speech utterances from VAD. This
//! module turns each completed utterance into a 3D-Speaker embedding and
//! performs conservative online clustering. It deliberately keeps embeddings,
//! not raw audio, between utterances, so a long session does not grow an
//! in-memory recording.

use std::path::{Path, PathBuf};

use kaldi_native_fbank::{
    fbank::{FbankComputer, FbankOptions},
    online::{FeatureComputer, OnlineFeature},
};
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;

pub const SPEAKER_MODEL_ENV: &str = "ATLASSTUDIO_SPEAKER_EMBEDDING_MODEL";
pub const SPEAKER_MODEL_DIR: &str = "speaker-embedding";
pub const SPEAKER_MODEL_FILE: &str = "3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx";
pub const SAMPLE_RATE: f32 = 16_000.0;
pub const MEL_BINS: usize = 80;
pub const MIN_EMBEDDING_SAMPLES: usize = SAMPLE_RATE as usize * 3 / 4;
pub const MAX_SPEAKERS: usize = 8;
pub const MATCH_THRESHOLD: f32 = 0.60;

#[derive(Debug, thiserror::Error)]
pub enum SpeakerError {
    #[error("speaker embedding model is not installed at {0}")]
    MissingModel(String),
    #[error("speaker embedding model could not be loaded: {0}")]
    Load(String),
    #[error("speaker embedding feature extraction failed: {0}")]
    Features(String),
    #[error("speaker embedding inference failed: {0}")]
    Inference(String),
}

struct SpeakerCluster {
    label: String,
    centroid: Vec<f32>,
    samples: u32,
}

/// Stateful, conservative diarization across VAD-delimited utterances.
pub struct SpeakerDiarizer {
    session: Session,
    input_name: String,
    output_name: String,
    clusters: Vec<SpeakerCluster>,
}

pub fn resolve_model_path(override_path: Option<&str>, models_root: &Path) -> PathBuf {
    match override_path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => models_root.join(SPEAKER_MODEL_DIR).join(SPEAKER_MODEL_FILE),
    }
}

pub fn speaker_model_path(models_root: &Path) -> PathBuf {
    resolve_model_path(
        std::env::var(SPEAKER_MODEL_ENV).ok().as_deref(),
        models_root,
    )
}

impl SpeakerDiarizer {
    pub fn load(path: &Path, threads: usize) -> Result<Self, SpeakerError> {
        if !path.is_file() {
            return Err(SpeakerError::MissingModel(path.display().to_string()));
        }
        let session = Session::builder()
            .and_then(|builder| builder.with_optimization_level(GraphOptimizationLevel::Level3))
            .and_then(|builder| builder.with_intra_threads(threads.max(1)))
            .and_then(|builder| builder.commit_from_file(path))
            .map_err(|error| SpeakerError::Load(format!("{}: {error}", path.display())))?;

        if session.inputs.len() != 1 || session.outputs.len() != 1 {
            return Err(SpeakerError::Load(format!(
                "expected one input and one output, got {} and {}",
                session.inputs.len(),
                session.outputs.len()
            )));
        }
        let input_name = session.inputs[0].name.clone();
        let output_name = session.outputs[0].name.clone();

        Ok(Self {
            session,
            input_name,
            output_name,
            clusters: Vec::new(),
        })
    }

    /// Assign an utterance to a stable `Speaker N` label.
    ///
    /// Short utterances are intentionally left unlabeled: forcing a noisy
    /// embedding into a cluster is worse than showing an explicit unlabeled
    /// speaker in a dialog transcript.
    pub fn assign(&mut self, samples: &[f32]) -> Result<Option<String>, SpeakerError> {
        if samples.len() < MIN_EMBEDDING_SAMPLES {
            return Ok(None);
        }
        let (features, frames) = extract_features(samples)?;
        let input = Tensor::from_array(([1usize, frames, MEL_BINS], features.into_boxed_slice()))
            .map_err(|error| SpeakerError::Inference(error.to_string()))?;
        let outputs = self
            .session
            .run(ort::inputs![self.input_name.as_str() => input])
            .map_err(|error| SpeakerError::Inference(error.to_string()))?;
        let (_, values) = outputs[self.output_name.as_str()]
            .try_extract_tensor::<f32>()
            .map_err(|error| SpeakerError::Inference(error.to_string()))?;
        let mut embedding = values.to_vec();
        normalize(&mut embedding);
        if embedding.iter().all(|v| *v == 0.0) {
            return Ok(None);
        }

        let best = self
            .clusters
            .iter()
            .enumerate()
            .map(|(index, cluster)| (index, cosine(&embedding, &cluster.centroid)))
            .max_by(|a, b| a.1.total_cmp(&b.1));

        if let Some((index, score)) = best {
            if score >= MATCH_THRESHOLD {
                let cluster = &mut self.clusters[index];
                let weight = cluster.samples as f32;
                for (centroid, value) in cluster.centroid.iter_mut().zip(embedding) {
                    *centroid = (*centroid * weight + value) / (weight + 1.0);
                }
                normalize(&mut cluster.centroid);
                cluster.samples = cluster.samples.saturating_add(1);
                return Ok(Some(cluster.label.clone()));
            }
        }

        if self.clusters.len() >= MAX_SPEAKERS {
            return Ok(None);
        }
        let label = format!("Speaker {}", self.clusters.len() + 1);
        self.clusters.push(SpeakerCluster {
            label: label.clone(),
            centroid: embedding,
            samples: 1,
        });
        Ok(Some(label))
    }

    pub fn speaker_count(&self) -> usize {
        self.clusters.len()
    }
}

fn extract_features(samples: &[f32]) -> Result<(Vec<f32>, usize), SpeakerError> {
    let mut options = FbankOptions::default();
    options.frame_opts.samp_freq = SAMPLE_RATE;
    options.frame_opts.dither = 0.0;
    options.frame_opts.snip_edges = true;
    options.mel_opts.num_bins = MEL_BINS;
    options.use_energy = false;
    let computer =
        FbankComputer::new(options).map_err(|error| SpeakerError::Features(error.to_string()))?;
    let mut online = OnlineFeature::new(FeatureComputer::Fbank(computer));
    online.accept_waveform(SAMPLE_RATE, samples);
    online.input_finished();
    let frames = online.num_frames_ready();
    if frames == 0 {
        return Err(SpeakerError::Features("no fbank frames produced".into()));
    }

    let mut features = Vec::with_capacity(frames * MEL_BINS);
    for index in 0..frames {
        let frame = online
            .get_frame(index)
            .ok_or_else(|| SpeakerError::Features("fbank frame disappeared".into()))?;
        features.extend_from_slice(frame);
    }

    // 3D-Speaker exports use global-mean feature normalization.
    for bin in 0..MEL_BINS {
        let mean = (0..frames)
            .map(|frame| features[frame * MEL_BINS + bin])
            .sum::<f32>()
            / frames as f32;
        for frame in 0..frames {
            features[frame * MEL_BINS + bin] -= mean;
        }
    }
    Ok((features, frames))
}

fn normalize(vector: &mut [f32]) {
    let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > f32::EPSILON {
        for value in vector {
            *value /= norm;
        }
    }
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_path_prefers_override() {
        let path = resolve_model_path(Some("C:\\models\\speaker.onnx"), Path::new("C:\\root"));
        assert_eq!(path, PathBuf::from("C:\\models\\speaker.onnx"));
    }

    #[test]
    fn model_path_defaults_under_models_root() {
        let path = resolve_model_path(None, Path::new("C:\\root"));
        assert!(path.ends_with(SPEAKER_MODEL_FILE));
        assert!(path.to_string_lossy().contains(SPEAKER_MODEL_DIR));
    }

    #[test]
    fn cosine_is_one_for_identical_normalized_vectors() {
        assert!((cosine(&[0.6, 0.8], &[0.6, 0.8]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn installed_embedding_model_loads_when_present() {
        let path = speaker_model_path(&atlasstudio_asr::shenava::models_root());
        if !path.is_file() {
            return;
        }
        let diarizer = SpeakerDiarizer::load(&path, 1).expect("installed speaker model loads");
        assert!(diarizer.session.inputs.len() == 1);
        assert!(diarizer.session.outputs.len() == 1);
    }

    #[test]
    fn installed_embedding_model_runs_one_bounded_utterance_when_present() {
        let path = speaker_model_path(&atlasstudio_asr::shenava::models_root());
        if !path.is_file() {
            return;
        }
        let mut diarizer = SpeakerDiarizer::load(&path, 1).expect("installed speaker model loads");
        let samples: Vec<f32> = (0..SAMPLE_RATE as usize * 2)
            .map(|i| (2.0 * std::f32::consts::PI * 220.0 * i as f32 / SAMPLE_RATE).sin() * 0.1)
            .collect();
        let label = diarizer
            .assign(&samples)
            .expect("speaker embedding inference");
        assert!(label.is_some());
        assert_eq!(diarizer.speaker_count(), 1);
    }
}
