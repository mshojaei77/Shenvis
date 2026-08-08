# AtlasStudio — Model Licence Policy

**Version 1.0. Status: ratified (TODOs 4–5).**

## Purpose

AtlasStudio ships code and consumes models. These are different legal objects with different
licence regimes, and the project tracks them separately (REUSE / software bill-of-materials
practice, TODO 4):

- **Code** (AtlasStudio and its Rust/JS dependencies): governed by AtlasStudio's GPL-3.0-or-later licence
  and by each dependency's licence, enforced mechanically by `cargo-deny` (deny.toml
  allow-list) and `pnpm audit`.
- **Models, datasets, and voices** (downloadable assets): governed by *their own*
  licences, recorded in signed manifests, enforced by the model manager. They are
  separately downloaded, never baked into the AtlasStudio binary, and never redistributed as
  part of the AtlasStudio repository without explicit permission.

The two regimes never bleed into each other: GPL copyleft applies to code; a model's
licence applies to the model. This is also the REUSE principle of per-file/per-asset
licence tracking — every asset in the repo carries or references a licence declaration.

## Mandatory fields for every downloadable model

The model manager (F-MODEL-239) refuses to register any model whose manifest lacks all of:

| Field | Meaning | Required |
|---|---|---|
| `id` | Stable model identifier (e.g. `shenava-koochik-v1.0`) | yes |
| `name` | Human-readable name | yes |
| `licence` | SPDX identifier or named licence (e.g. `CC-BY-NC-4.0`, `Apache-2.0`, `MIT`) | yes |
| `commercial_use` | `permitted` / `not-permitted` / `conditional` (with condition text) — derived from the licence, never assumed | yes |
| `source_url` | Canonical download origin (Hugging Face repo, official page) | yes |
| `checksum` | SHA-256 of the packaged asset | yes |
| `size_bytes` | Exact packaged size in bytes | yes |
| `redistribution` | `permitted` / `with-attribution` / `not-permitted` — may AtlasStudio redistribute this file in its release artifacts? | yes |
| `vendor` | Publisher/author (e.g. Reza Sayar / Reza2kn) | yes |
| `version` | Model version string | yes |
| `format` | `ggml`, `onnx`, `ct2`, `pt`, `wav`/voice pack, etc. | yes |

Manifests are signed (F-MODEL-240): the checksum is verified before a model is loaded,
and a mismatch aborts installation. The registry also stores `installed_at`, `used_by`
and `previous_version` for rollback (F-MODEL-244).

## Registry (verified 2026-08-02)

Engine/model licences verified against upstream sources on this date. Any licence change
upstream must be re-verified at release time (F-REL-278 SBOM gate).

| Asset | Type | Licence | Commercial use | Redistribution by AtlasStudio |
|---|---|---|---|---|
| AtlasStudio application code | code | GPL-3.0-or-later | n/a (our own) | yes (source) |
| Tauri 2 (+ plugins) | code | MIT OR Apache-2.0 | permitted | permitted |
| cpal | code | Apache-2.0 OR MIT | permitted | permitted |
| ringbuf | code | MIT OR Apache-2.0 | permitted | permitted |
| rubato | code | MIT (verify at first lock) | permitted | permitted |
| RNNoise | code | BSD-3-Clause | permitted | permitted |
| WebRTC audio processing | code | BSD-3-Clause | permitted | permitted |
| Silero VAD | model+code | MIT | permitted | permitted |
| **Shenava Koochik v1.0** | model | **CC-BY-NC-4.0** | **not permitted** | **not permitted** |
| **Shenava Rizeh v1.0** | model | **CC-BY-NC-4.0** | **not permitted** | **not permitted** |
| **Shenava Rizeh-Pizeh v1.0** | model | **CC-BY-NC-4.0** | **not permitted** | **not permitted** |
| Vosk toolkit | code | Apache-2.0 | permitted | permitted |
| Vosk models (incl. Persian) | model | Apache-2.0 | permitted | permitted |
| whisper.cpp | code | MIT | permitted | permitted |
| Whisper models (OpenAI) | model | MIT | permitted | permitted |
| faster-whisper | code | MIT | permitted | permitted |
| sherpa-onnx | code | Apache-2.0 | permitted | permitted |
| openWakeWord | code | Apache-2.0 | permitted | permitted |
| Smart Turn (pipecat-ai) | model | BSD-2-Clause | permitted | permitted |
| Piper (original, rhasspy) | code | MIT | permitted | permitted |
| Piper 1 GPL (OHF-Voice fork) | code | GPL-3.0 (compatible with AtlasStudio's GPL-3.0-or-later) | permitted | permitted |
| Piper voices (per voice MODEL_CARD) | voice | varies — many non-commercial | varies | only with permission; otherwise user-installed |
| Coqui TTS | code | MPL-2.0 | permitted | permitted |
| llama.cpp | code | MIT | permitted | permitted |
| hazm | code | MIT | permitted | permitted |
| DadmaTools | code | Apache-2.0 | permitted | permitted |
| keyring-rs | code | MIT OR Apache-2.0 | permitted | permitted |
| rusqlite / SQLite | code | MIT / Public Domain | permitted | permitted |
| cargo-deny | code | MIT OR Apache-2.0 | permitted | permitted |
| Wasmtime | code | Apache-2.0 WITH LLVM-exception | permitted | permitted |

Rules for the registry:

1. **Nothing is assumed.** A licence shown above was confirmed against the upstream
   repository or model card on the date noted. Anything marked *verify at first lock*
   is checked by `cargo deny check` before the first release.
2. **A model with `commercial_use: not-permitted` is never bundled** in any AtlasStudio
   distribution, free or commercial, and never downloaded by default.
3. **A model with `redistribution: not-permitted` is user-installed only**: AtlasStudio shows
   the source URL and lets the user download it themselves; AtlasStudio does not proxy it.
4. **Datasets** follow the same manifest rules as models, plus a `consent` field
   (F-ASR-122): every evaluation clip records provenance, licence, and consent.

## Shenava: optional, non-commercial, licence-gated

**Status: OPTIONAL ENGINE — NON-COMMERCIAL LICENCE.**

Shenava 1.0 (Reza Sayar / Reza2kn) is the strongest open Persian streaming ASR family and
AtlasStudio implements a first-class adapter for it (F-ASR-095). Its three export sizes are:

| Model | Size tier | Licence (verified on HF model cards) |
|---|---|---|
| Shenava-Koochik-v1.0 | small | CC-BY-NC-4.0 |
| Shenava-Rizeh-v1.0 | medium | CC-BY-NC-4.0 |
| Shenava-Rizeh-Pizeh-v1.0 | large | CC-BY-NC-4.0 |

Consequences, enforced in code:

1. **No Shenava weights are bundled** in any AtlasStudio distribution — free, nightly, or
   commercial — unless a separate commercial licence is obtained from the author.
2. The **model manager shows a licence warning** whenever a Shenava model is offered:
   a persistent "Non-commercial licence (CC-BY-NC-4.0)" badge, the licence text link,
   and an explicit acknowledgement checkbox before download. The warning reappears on
   every app update if the licence status changes (F-MODEL-243).
3. **Commercial builds exclude Shenava** from the model catalogue entirely; the adapter
   code remains, but the catalogue entry is filtered out and the download endpoint is
   unreachable. Non-commercial builds list it normally.
4. Engine comparisons (F-ASR-125) display the licence and commercial-use status of every
   engine side by side so users can make an informed choice.

This policy keeps Shenava excellent-but-restricted, Vosk and whisper.cpp as the
permissive/commercially safe defaults, and the project's own obligations unambiguous.

## Enforcement summary

| Layer | Tool | Checks |
|---|---|---|
| Rust dependencies | `cargo deny check` (TODO 20) | licence allow-list, advisories, no unknown git deps |
| JS dependencies | `pnpm audit` (TODO 21) | advisory scan, frozen lockfile |
| Models/voices/datasets | signed manifests + model manager (TODOs 239–244) | required fields, SHA-256, commercial status, redistribution |
| Release | CycloneDX SBOM (TODO 278) | per-release licence + provenance record |
