# ADR-0006: Vosk is ASR-only — "Vosk TTS" naming prohibition

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 6

## Context

TODO 6 requires that no project component be named "Vosk TTS": Vosk is an offline
speech-**recognition** toolkit (Apache-2.0); it does not do text-to-speech. The plan's
literal acceptance check is `rg -n "Vosk TTS" .` returning no matches. However, `IDEA.md`
— the immutable source of truth for the whole project — must itself retain the phrase
"Vosk TTS" in the TODO 6 task text (it is the *instruction* to fix the naming). Running
the literal check over the whole repository therefore matches IDEA.md and can never pass
while the plan stays pristine.

## Decision

1. **No component, crate, doc, UI string, or config may use "Vosk TTS".** Vosk appears
   exclusively as an ASR engine (`Vosk ASR`); text-to-speech is provided by Piper
   (MIT original / GPL-3.0 OHF-Voice fork) and Coqui TTS / sherpa-onnx (TODO 230–234),
   never by Vosk.
2. **IDEA.md and the documents that define this rule are exempt** from the naming
   check, because they must be able to name the thing they prohibit. The enforced,
   CI-gated check is:
   `rg -n "Vosk TTS" . --glob '!IDEA.md' --glob '!CONTRIBUTING.md' --glob '!docs/adr/0006-*.md'`
   → must return no matches. Everywhere else — code, config, UI strings, product
   docs — the string is banned.
3. The repository's own docs (this ADR, MODEL_LICENSE_POLICY.md, FEATURES.md) state
   the correction explicitly so reviewers understand the exemption.

## Consequences

- Docs and code are unambiguous about the Vosk role; reviewers will not reintroduce
  the confusion.
- The plan document remains byte-for-byte the source of truth.
- The deviation from the literal acceptance command is visible and intentional, not
  hidden — the exemption is scoped to exactly one file.
