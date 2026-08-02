# ADR-0007: Shenava ONNX is the first real ASR engine, with a Rust fbank frontend

- **Status:** Accepted
- **Date:** 2026-08-03
- **TODO:** 91, 92, 95, 19 (required ADR)

## Context

The desktop app was complete except for the engine slot: `state.engine` was
`Mutex::new(None)`, so every dictation attempt returned `engine.missing`. Three
Shenava-1 ONNX models were validated on this machine with a Python harness
(`onnxruntime` 1.27 CPU, word-perfect on two Persian TTS fixtures), which
established two facts that shape this decision:

1. The published `*-ONNX-fp16` exports are **`full_io`**: the graph input is
   `processed_signal [1, 80, 2005]` float16 — a **log-mel block, not audio**.
   `sherpa-onnx`'s `from_nemo_ctc` cannot consume them, so any adapter must
   supply its own NeMo-compatible filterbank frontend.
2. The time dimension is **fixed at 2005 frames**. At a 10 ms hop that is
   ~20.03 s of usable input, which is *less* than the endpoint's 30 s default
   cap — a silent-truncation trap.

## Decision

1. **Engine:** implement `ShenavaAdapter: AsrEngine` in `shenvis-asr` behind a
   `shenava` cargo feature, using `ort` pinned to **`=2.0.0-rc.10`** (ONNX
   Runtime 1.22, statically linked CPU binaries). CPU only: GPU execution
   providers need separately shipped provider libraries.
2. **Frontend in Rust:** port the validated Python fbank
   (preemphasis 0.97 → reflect-pad 256 → symmetric `hann(400)` applied *before*
   the zero-pad to `n_fft=512` → power spectrum → 80×257 Slaney mel →
   `ln(x + 2^-24)` → fixed 2005 frames) into `shenava::fbank`.
3. **Parity is a test, not a claim.** `scripts/gen_shenava_goldens.py` emits
   golden fixtures from the Python reference (exact mel rows, aggregates, the
   greedy argmax id sequence, and the expected raw transcripts). Two test tiers:
   - **normal CI** — fbank parity, CTC decoding, model-path validation. No ONNX
     Runtime, no model download.
   - **model-enabled** — `cargo test -p shenvis-asr --features shenava
     shenava_golden` with `SHENVIS_MODELS_DIR` set; asserts the two exact raw
     Persian transcripts. Skips loudly (never silently passes) when unset.
   Runtime parity matters because `ort` rc.10 wraps ORT **1.22** while the
   reference used **1.27**; the golden transcripts are the guard.
4. **Buffering, not streaming.** Because the graph is full-utterance, the
   adapter buffers 16 kHz mono audio and transcribes at finalisation.
   `capabilities().streaming` is **false** and `partial_result()` returns `None`
   — the UI degrades honestly instead of faking partials. Throttled, cancellable
   partial inference is a later, separately tested commit.
5. **The engine declares its own limit.** `AsrEngine::max_utterance_ms()`
   (default `None`) lets a fixed-input graph report its window; the dictation
   worker clamps `EndpointConfig::max_utterance_ms` to
   `min(default, limit - 1 s)`. Overflow audio is still counted in
   `dropped_samples()` rather than discarded silently.
6. **Default model: Rizeh v1.0 (32M).** On the golden fixtures Rizeh produces
   transcripts identical to Koochik's at ~1/4 the ONNX size (59 MB vs 230 MB)
   and ~2/3 the inference time. Koochik stays selectable; the default is
   revisited when the larger evaluation corpus (TODO 96) shows a real accuracy
   advantage.
7. **Discovery, not hard-coding.** `ModelLayout` validates a model directory
   (exactly one `*_embedded.onnx` plus `tokens.json`,
   `mel_filters_slaney_80x257.json`, `preprocessor.json`) under a models root
   overridable via `SHENVIS_MODELS_DIR`. A missing model produces an actionable
   `engine.model_missing` error, not the dead-end `engine.missing`.

## Consequences

- Dictation works end-to-end on installed models; the desktop no longer ships a
  permanently empty engine slot.
- Accuracy drift in the frontend or decoder now fails a test in normal CI,
  before it can degrade transcripts.
- The `ort` pin must be lifted deliberately: an rc bump changes the ONNX Runtime
  version, so the model-enabled golden test is the gate for any upgrade.
- Utterances are capped near 19 s until overlapping chunk reconciliation exists.
  That is a real product limitation, recorded here rather than hidden.
- Shenava weights remain CC-BY-NC-4.0 and are never bundled (see
  `MODEL_LICENSE_POLICY.md`); they are downloaded into the models root.
