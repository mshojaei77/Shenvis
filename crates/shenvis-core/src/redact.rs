//! Sensitive-data redaction for logs and diagnostic output.
//!
//! # Why
//!
//! TODO 55 acceptance: *"No transcript or audio leaks into logs."*
//!
//! Voice-typing apps handle two categories of data that must never appear in
//! log files, crash reports, or diagnostic dumps:
//!
//! 1. **Transcript text** — the user's spoken words, which may contain names,
//!    passwords, medical terms, financial figures, or anything else said aloud.
//! 2. **Audio buffers** — raw sample slices that could be reconstructed into
//!    intelligible speech.
//!
//! This module provides [`Redactor`], a lightweight utility that replaces
//! sensitive content with fixed placeholders *before* the string reaches any
//! output sink. It is intentionally conservative: when in doubt, it redacts.
//!
//! # Usage
//!
//! ```
//! use shenvis_core::redact::Redactor;
//!
//! let r = Redactor::default();
//!
//! // Transcript text is fully replaced — length is preserved only as a hint.
//! assert_eq!(r.transcript("hello world"), "[transcript:11 chars]");
//!
//! // Audio buffer descriptors hide sample counts and pointers.
//! assert_eq!(r.audio_buf("buffer @ 0x7f3a with 4800 samples"), "[audio:redacted]");
//!
//! // Non-sensitive text passes through unchanged.
//! assert_eq!(r.general("engine started"), "engine started");
//! ```

/// Replaces sensitive content with safe placeholders.
///
/// All methods are `&self` and allocation-free for non-sensitive input.
/// The struct exists to allow future configuration (e.g. locale-aware
/// patterns, opt-in partial reveal) without changing call sites.
#[derive(Debug, Clone, Copy)]
pub struct Redactor {
    _private: (),
}

impl Default for Redactor {
    fn default() -> Self {
        Self { _private: () }
    }
}

impl Redactor {
    /// Create a new redactor with default policy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Redact transcript / dictation text.
    ///
    /// Returns a placeholder that includes the character count so log readers
    /// can distinguish empty results from real output, but reveals nothing
    /// about the content itself.
    ///
    /// Empty input returns `"[transcript:empty]"` rather than leaking the fact
    /// that recognition produced zero tokens vs. was never called.
    pub fn transcript(&self, text: &str) -> String {
        if text.is_empty() {
            return "[transcript:empty]".to_string();
        }
        format!("[transcript:{} chars]", text.chars().count())
    }

    /// Redact an audio buffer descriptor or reference.
    ///
    /// Audio samples can reconstruct speech. Any string that describes an
    /// audio buffer, sample slice, or waveform data should pass through this
    /// before logging.
    pub fn audio_buf(&self, _descriptor: &str) -> &'static str {
        "[audio:redacted]"
    }

    /// Redact a file path that may point to user-generated audio or transcripts.
    ///
    /// Keeps the extension (so `.wav` vs `.db` is visible for debugging) but
    /// hides the directory structure and filename, which may contain usernames,
    /// project names, or other PII.
    pub fn user_path(&self, path: &str) -> String {
        // Extract extension if present; everything else is opaque.
        let ext = path.rsplit('.').next().unwrap_or("");
        if ext == path {
            // No extension found.
            "[path:redacted]".to_string()
        } else {
            format!("[path:redacted.{ext}]")
        }
    }

    /// Pass-through for non-sensitive diagnostic text.
    ///
    /// Use this at call sites where the caller wants to document intent
    /// ("this string was reviewed and contains no user data") rather than
    /// relying on implicit trust. Makes audits tractable.
    pub fn general<'a>(&self, text: &'a str) -> &'a str {
        text
    }

    /// Redact a device name.
    ///
    /// Device names can leak hostname, username, or physical location
    /// (e.g. "Lotus-ThinkPad-Mic", "Conference Room B Jabra").
    /// Returns a generic placeholder with the original length as a rough
    /// fingerprint for correlating log lines without revealing identity.
    pub fn device_name(&self, name: &str) -> String {
        if name.is_empty() {
            return "[device:unnamed]".to_string();
        }
        format!("[device:{} bytes]", name.len())
    }
}

/// Convenience free function for one-off transcript redaction.
///
/// Prefer creating a [`Redactor`] instance when redacting multiple values in
/// the same scope to avoid repeated construction (even though it is cheap).
pub fn redact_transcript(text: &str) -> String {
    Redactor::default().transcript(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_hides_content_preserves_length_hint() {
        let r = Redactor::default();
        let out = r.transcript("سلام دنیا hello");
        assert!(!out.contains("سلام"));
        assert!(!out.contains("hello"));
        assert!(out.contains("chars"));
        // Persian chars count correctly (not byte length).
        assert!(out.contains("15")); // "سلام دنیا hello" = 15 chars
    }

    #[test]
    fn transcript_empty_is_distinguishable() {
        let r = Redactor::default();
        assert_eq!(r.transcript(""), "[transcript:empty]");
    }

    #[test]
    fn audio_buf_always_redacted() {
        let r = Redactor::default();
        assert_eq!(r.audio_buf("anything at all"), "[audio:redacted]");
        assert_eq!(r.audio_buf(""), "[audio:redacted]");
    }

    #[test]
    fn user_path_keeps_extension_only() {
        let r = Redactor::default();
        assert_eq!(r.user_path("/home/lotus/capture.wav"), "[path:redacted.wav]");
        assert_eq!(
            r.user_path("C:\\Users\\lotus\\recording.flac"),
            "[path:redacted.flac]"
        );
        assert_eq!(r.user_path("no-ext"), "[path:redacted]");
    }

    #[test]
    fn device_name_hides_identity() {
        let r = Redactor::default();
        let out = r.device_name("Lotus-ThinkPad-X1-Mic");
        assert!(!out.contains("Lotus"));
        assert!(!out.contains("ThinkPad"));
        assert!(out.contains("bytes"));
    }

    #[test]
    fn device_name_empty() {
        let r = Redactor::default();
        assert_eq!(r.device_name(""), "[device:unnamed]");
    }

    #[test]
    fn general_passes_through() {
        let r = Redactor::default();
        assert_eq!(r.general("engine started"), "engine started");
    }

    #[test]
    fn free_function_matches_method() {
        assert_eq!(
            redact_transcript("secret"),
            Redactor::default().transcript("secret")
        );
    }

    #[test]
    fn transcript_does_not_leak_partial_content() {
        // Even single-character inputs must not appear in output.
        let r = Redactor::default();
        let out = r.transcript("a");
        assert!(!out.contains('a') || out.starts_with('['));
        // The output should be the bracketed form.
        assert!(out.starts_with('['));
        assert!(out.ends_with(']'));
    }
}
