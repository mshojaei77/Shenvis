//! AtlasStudio platform crate (F-INS-171–178): text insertion into the focused app
//! and hotkey intent mapping.
//!
//! Insertion strategy (ADR-0005): clipboard-first Unicode paste with native
//! fallbacks — save the current clipboard, write our text, synthesize the
//! paste key, restore the previous clipboard.

pub mod hotkeys;
pub mod insert;

pub use insert::{ClipboardFirstInserter, InsertionError};
