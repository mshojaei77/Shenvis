//! AtlasStudio core crate.
//!
//! Owns the dictation session state machine, the app status snapshot, the
//! typed event surface that flows Rust -> frontend, and user settings.
//! Business logic lives here and in the domain crates — never in `desktop`
//! or the webview (architecture ADR-0001).

pub mod events;
pub mod redact;
pub mod session;
pub mod settings;
pub mod status;
