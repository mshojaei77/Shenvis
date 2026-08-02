# ADR-0003: Pluggable ASR engines with licence separation

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 19 (required ADR), 91–104 (engine trait + adapters)

## Context

Persian ASR has no single permissive winner: Shenava is the strongest open streaming
family but its models are **CC-BY-NC-4.0 (non-commercial)**; Vosk (Apache-2.0) and
whisper.cpp (MIT) are commercially safe; sherpa-onnx (Apache-2.0) is a common runtime;
faster-whisper (MIT) is a Python/CTranslate2 option. Users differ in hardware and licence
tolerance. No single engine can be the whole story.

## Decision

Define a **pluggable ASR engine trait** (TODO 91) with capabilities (streaming, partials,
word timestamps, language ID, hotwords, GPU, quantisation, diarisation, translation —
TODO 92) implemented by adapters: Shenava (licence-gated), Vosk, whisper.cpp,
sherpa-onnx, faster-whisper (experimental sidecar). One active model by default with
deterministic teardown (TODO 93). Heavy or Python-only engines run in **supervised
sidecar processes** so a model crash cannot terminate the UI (TODO 94). Model weights are
separately downloaded, licence-gated, and checksum-verified (see `MODEL_LICENSE_POLICY.md`
and TODOs 239–244); commercial builds exclude Shenava from the catalogue.

## Consequences

- Engine quality is compared on a shared Persian evaluation corpus (TODO 125 comparison
  screen), not by marketing claims.
- Per-app engine profiles are possible (TODO 119) because switching is cheap and safe.
- The ASR trait is the integration seam for future engines; adding one is additive.
- Licence policy is enforced in the model manager (warning badges, download gating),
  not just in docs.
