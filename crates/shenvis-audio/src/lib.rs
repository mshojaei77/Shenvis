//! Shenvis audio crate — the realtime audio chain (TODOs 50–80).
//!
//! CPAL data callback → bounded lock-free SPSC ring buffer → audio worker:
//! downmix → resample → VAD → endpoint state machine.
//!
//! Callback isolation (ADR-0002): the CPAL callback only converts frames and
//! pushes into the ring buffer — no allocation, no blocking, no logging.

pub mod capture;
pub mod convert;
pub mod endpoint;
pub mod resample;
pub mod ring;
pub mod vad;
