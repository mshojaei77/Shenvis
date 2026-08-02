//! Shenvis storage crate: SQLite history (TODO 165+) and model registry.

pub mod history;
pub mod registry;

pub use history::{HistoryError, HistoryStore, TranscriptRecord};
