//! AtlasStudio storage crate: SQLite history (F-NLP-165+), persisted settings
//! (F-UI-045) and the model registry.
//!
//! One database file serves the CLI and the desktop, so both read identical
//! settings and share transactional writes and migrations.

pub mod history;
pub mod registry;
pub mod settings;

pub use history::{HistoryError, HistoryStore, TranscriptRecord};
pub use settings::{LoadedSettings, SettingsError, SettingsOrigin, SettingsStore};
