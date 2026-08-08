//! AtlasStudio audio crate — the realtime audio chain (TODOs 50–80).
//!
//! CPAL data callback → bounded lock-free SPSC ring buffer → audio worker:
//! downmix → resample → pre-roll ring → VAD → endpoint state machine.
//!
//! Recording (CLI `record`, desktop mic test) reuses the same capture callback
//! and drains on a worker thread: see [`recorder`] and [`record`].
//!
//! Callback isolation (ADR-0002): the CPAL callback only converts frames and
//! pushes into the ring buffer — no allocation, no blocking, no logging, and no
//! file encoding.

pub mod capture;
pub mod convert;
pub mod endpoint;
pub mod gain;
pub mod playback;
pub mod preroll;
pub mod record;
pub mod recorder;
pub mod resample;
pub mod ring;
pub mod vad;

#[cfg(feature = "silero")]
pub mod silero;

pub use gain::{GainMode, InputGain};
pub use playback::{play_file, PlaybackError, TempRecording};
pub use preroll::PreRoll;
pub use record::{
    RecordingError, RecordingSession, RecordingSink, RecordingSummary, WavRecordingSink,
};
pub use recorder::{record_from_device, RecordingOptions};
pub use vad::{EnergyVad, SpeechGate, Vad, VadError, FRAME_MS, FRAME_SAMPLES};

#[cfg(feature = "silero")]
pub use silero::SileroVad;
