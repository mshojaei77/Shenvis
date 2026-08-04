//! Partial transcript stabilisation (TODO 110).
//!
//! Streaming recognisers (Shenava's whole-buffer re-decode included) can
//! rewrite text anywhere in a sentence between partial hypotheses. If each
//! partial is shown verbatim, the transcript visibly flickers even when the
//! beginning was already correct.
//!
//! [`PartialStabilizer`] keeps a **confirmed prefix** that, once emitted, is
//! never rewritten, and lets only the trailing (uncertain) region change. When
//! a new hypothesis conflicts with the confirmed prefix it is held — not shown
//! — until the revision persists across several hypotheses, at which point it
//! is accepted as a genuine correction. The result: consecutive partials share
//! the confirmed prefix, and only the uncertain suffix moves.

/// Locks a stable prefix of a streaming ASR transcript.
///
/// See the module docs for the algorithm. This is engine-agnostic: any
/// `AsrEngine::partial_result` can be fed through it before emission.
#[derive(Debug, Default)]
pub struct PartialStabilizer {
    /// Last full word list we showed to the UI.
    shown: Vec<String>,
    /// Locked prefix of `shown` that must not be rewritten.
    confirmed: Vec<String>,
    /// Consecutive hypotheses that conflicted with the confirmed prefix.
    holds: u32,
    /// After this many consecutive conflicts, accept the revision anyway.
    max_holds: u32,
}

impl PartialStabilizer {
    /// A stabiliser that accepts a genuine revision after it persists across
    /// three consecutive hypotheses.
    pub fn new() -> Self {
        Self {
            shown: Vec::new(),
            confirmed: Vec::new(),
            holds: 0,
            max_holds: 3,
        }
    }

    /// Reset to a fresh utterance (no confirmed prefix, nothing shown).
    pub fn reset(&mut self) {
        self.shown.clear();
        self.confirmed.clear();
        self.holds = 0;
    }

    /// Feed a raw engine hypothesis and get back the text to display, or
    /// `None` if nothing visible changed (which callers should treat as "reuse
    /// the previous partial").
    pub fn stabilize(&mut self, hypothesis: &str) -> Option<String> {
        let words: Vec<String> = hypothesis
            .split_whitespace()
            .map(str::to_string)
            .collect();

        // An empty hypothesis cannot confirm or extend anything; keep whatever
        // was shown rather than regressing the display.
        if words.is_empty() {
            return None;
        }

        // First hypothesis: nothing confirmed yet; show it, keeping only the
        // last word uncertain so a one-word tail revision does not flicker.
        if self.shown.is_empty() {
            let uncertain = words.len().saturating_sub(1);
            self.confirmed = words[..uncertain].to_vec();
            self.shown = words;
            return Some(self.shown.join(" "));
        }

        let lcp = self.lcp(&self.shown, &words);
        let confirmed_ok =
            words.len() >= self.confirmed.len() && lcp >= self.confirmed.len();

        if confirmed_ok {
            // The confirmed prefix is intact (and possibly extended): only the
            // suffix may move. Promote newly-agreed words into `confirmed`.
            self.holds = 0;
            let new_confirmed = lcp.max(self.confirmed.len()).min(words.len());
            self.confirmed = words[..new_confirmed].to_vec();
            let old_shown_text = self.shown.join(" ");
            self.shown = words;
            let out = self.shown.join(" ");
            if out == old_shown_text {
                return None;
            }
            return Some(out);
        }

        // The engine revised a word inside the confirmed prefix. Hold — do not
        // rewrite text we already committed to — until it persists.
        self.holds += 1;
        if self.holds < self.max_holds {
            return None;
        }

        // Persistent conflict: accept the revision, shrinking the confirmed
        // prefix to whatever both sides still agree on.
        self.holds = 0;
        self.confirmed = words[..lcp].to_vec();
        let old_shown_text = self.shown.join(" ");
        self.shown = words;
        let out = self.shown.join(" ");
        if out == old_shown_text {
            return None;
        }
        Some(out)
    }

    /// Longest common prefix length (in words) of two slices.
    fn lcp(&self, a: &[String], b: &[String]) -> usize {
        a.iter()
            .zip(b.iter())
            .take_while(|(x, y)| x == y)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Consecutive partials always share the confirmed prefix.
    #[test]
    fn suffix_can_change_but_confirmed_prefix_is_stable() {
        let mut s = PartialStabilizer::new();
        let first = s.stabilize("سلام دنیا زیبا").unwrap();
        assert_eq!(first, "سلام دنیا زیبا");
        // Next hypothesis grows the sentence.
        let second = s.stabilize("سلام دنیا زیبا و درخشان").unwrap();
        assert!(second.starts_with("سلام دنیا زیبا"));
        assert_eq!(second, "سلام دنیا زیبا و درخشان");
        // Confirmed prefix ("سلام دنیا زیبا") must not be rewritten by the tail.
        let third = s.stabilize("سلام دنیا زیبا درخشان").unwrap();
        assert_eq!(third, "سلام دنیا زیبا درخشان");
    }

    /// A purely intra-sentence revision whose prefix is still confirmed does
    /// not change the confirmed part.
    #[test]
    fn confirmed_prefix_never_rewritten_by_suffix_changes() {
        let mut s = PartialStabilizer::new();
        let _ = s.stabilize("من به خانه میروم");
        // The engine refines the tail (last word flips) — the prefix is intact.
        let next = s.stabilize("من به خانه می روم").unwrap();
        assert!(next.starts_with("من به خانه"));
        assert_eq!(next, "من به خانه می روم");
    }

    /// A revision inside the confirmed prefix is held (no change shown) until
    /// it persists across several hypotheses.
    #[test]
    fn conflict_inside_confirmed_prefix_is_held_then_released() {
        let mut s = PartialStabilizer::new();
        s.max_holds = 3;
        let _ = s.stabilize("a b c d");
        // "b" -> "x" revises a confirmed word. Held: no change emitted.
        for _ in 0..2 {
            assert!(s.stabilize("a x c d").is_none(), "should hold the revision");
        }
        // Third consecutive conflicting hypothesis -> accept the correction.
        let released = s.stabilize("a x c d").expect("released after max_holds");
        assert_eq!(released, "a x c d");
    }

    /// After a release, the new consensus becomes the confirmed prefix.
    #[test]
    fn released_revision_forms_new_confirmed_prefix() {
        let mut s = PartialStabilizer::new();
        s.max_holds = 1;
        let _ = s.stabilize("a b c");
        // Single persistent conflict releases immediately and locks "a".
        let released = s.stabilize("a x c").unwrap();
        assert_eq!(released, "a x c");
        // Now "a" is confirmed; "x"/"c" are the uncertain suffix.
        let next = s.stabilize("a x y").unwrap();
        assert!(next.starts_with("a "));
        assert_eq!(next, "a x y");
    }

    /// An unchanged hypothesis produces no event.
    #[test]
    fn unchanged_hypothesis_is_suppressed() {
        let mut s = PartialStabilizer::new();
        let _ = s.stabilize("hello world");
        assert!(s.stabilize("hello world").is_none());
    }

    /// Empty hypotheses never regress the shown transcript.
    #[test]
    fn empty_hypothesis_keeps_previous_shown() {
        let mut s = PartialStabilizer::new();
        let _ = s.stabilize("keep me");
        assert!(s.stabilize("").is_none());
        assert!(s.stabilize("   ").is_none());
    }

    /// Reset clears state for a fresh utterance.
    #[test]
    fn reset_clears_state() {
        let mut s = PartialStabilizer::new();
        let _ = s.stabilize("first utterance");
        s.reset();
        assert!(s.shown.is_empty());
        assert!(s.confirmed.is_empty());
        assert_eq!(s.stabilize("brand new").unwrap(), "brand new");
    }
}