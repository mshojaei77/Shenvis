//! AtlasStudio NLP crate — the Persian-first text pipeline (TODO 126–145).
//!
//! Stage order (architecture: immutable raw -> normalise -> punctuation):
//!   1. RawTranscript is immutable once created (TODO 126).
//!   2. normalise: yeh/kaf, whitespace, digits, ZWNJ policy (127–132).
//!   3. snippets: voice-expansion table (F-NLP-162).
//!   4. fillers: filler-word and repeated-word cleanup (143–144).
//!   5. punctuation: commands + auto terminal punctuation (139–141).
//!
//! Everything is pure, deterministic, and unit-tested with Persian fixtures.

pub mod fillers;
pub mod normalise;
pub mod pipeline;
pub mod punctuation;
pub mod raw;
pub mod snippets;

pub use pipeline::TextPipeline;
pub use raw::RawTranscript;
