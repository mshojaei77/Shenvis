//! Shenvis audio crate — the realtime audio chain (TODOs 50–80).
//!
//! CPAL data callback → bounded lock-free SPSC ring buffer → audio worker:
//! downmix → resample → pre-roll ring → VAD → endpoint state machine.
//!
//! Callback isolation (ADR-0002): the CPAL callback only converts frames and
//! pushes into the ring buffer — no allocation, no blocking, no logging.

pub mod capture;
pub mod convert;
pub mod endpoint;
pub mod preroll;
pub mod resample;
pub mod ring;
pub mod vad;

#[cfg(feature = "silero")]
pub mod silero;

pub use preroll::PreRoll;
pub use vad::{EnergyVad, SpeechGate, Vad, VadError, FRAME_MS, FRAME_SAMPLES};

#[cfg(feature = "silero")]
pub use silero::SileroVad;
