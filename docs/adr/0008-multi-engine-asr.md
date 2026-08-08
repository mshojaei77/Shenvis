# ADR 0008: Multi-engine ASR and English support

- Status: accepted
- Date: 2026-08-08

## Context

AtlasStudio originally loaded the Persian Shenava ONNX CTC engine directly in the
Rust process. The audio pipeline already normalizes microphone input to 16 kHz
mono samples, but the application needs English and additional model families.

Qwen3-ASR, Nemotron 3.5 ASR, and Voxtral Realtime use Python/PyTorch-family
runtimes. They are not drop-in ONNX models and should not be embedded in the
Tauri process.

## Decision

1. Keep `AsrEngine` as the stable engine boundary.
2. Persist the user's choice as `preferredEngine`; runtime engine state remains
   transient and is never serialized as `engine`.
3. Support in-process or local executable engines through dedicated adapters:
   - Shenava ONNX for Persian;
   - Vosk for low-latency streaming (optional native feature);
   - whisper.cpp through a prebuilt `whisper-cli` executable and GGML models.
4. Support transformer-family models through a loopback-only sidecar protocol.
   `scripts/asr_sidecar.py` is a reference Qwen3-ASR implementation. The Rust
   adapter sends WAV bytes to `/transcribe` and refuses to use a missing or
   unhealthy service.
5. Every adapter receives 16 kHz mono PCM WAV-equivalent audio. whisper and
   sidecar adapters explicitly serialize the accumulated samples to
   `pcm_s16le` WAV before inference.
6. Model manifests carry pinned revision, size, and SHA-256 metadata. The
   English whisper tiny/base/small manifests use the `ggerganov/whisper.cpp`
   revision `5359861c739e955e79d9a303bcbc70fb988958b1`; tiny.en was verified
   locally at 77,704,715 bytes and SHA-256
   `921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f`.

## Consequences

- English whisper transcription can run offline without a Python dependency,
  but the user must provide the platform's prebuilt `whisper-cli` binary or put
  it on `PATH`.
- Vosk remains behind an explicit Cargo feature because its Windows native DLL
  must be packaged and tested with the release bundle.
- Qwen/Nemotron/Voxtral sidecars preserve process isolation and privacy, but
  their Python dependencies and model weights are intentionally not bundled in
  the Rust application.
- Streaming semantics differ: whisper is utterance/file oriented, Vosk is
  streaming, and the sidecar protocol currently transcribes a completed WAV.
  The UI's engine selector makes this distinction explicit; low-latency live
  typing should use Vosk or a future streaming sidecar implementation.

## Verification

- `cargo build -p atlasstudio-asr --features vosk,whisper,sidecar`: pass.
- `cargo clippy --workspace --all-targets -- -D warnings`: pass.
- `cargo test --workspace`: pass.
- `pnpm run lint`, `pnpm run typecheck`, and `pnpm run build`: pass.
- A real English sample was converted with ffmpeg to 16 kHz mono WAV and
  transcribed by whisper.cpp tiny.en on Windows.
