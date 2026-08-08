# AtlasStudio

Offline-first local AI studio for voice, vision, and language workflows on Windows, macOS, and Linux.

AtlasStudio is a local-first desktop AI studio with a multilingual voice-typing core and an
extensible model runtime. It converts spoken Persian and English to text without sending
audio or transcripts to any server. Models run entirely on your machine; the app never
phones home.

> **⚠️ Early alpha (0.2).** Expect rough edges, missing features, and breaking changes.
> Not ready for production use.

## Screenshots

The desktop UI is still changing during the 0.2 alpha, so release screenshots are
maintained with release notes rather than committed as unstable product assets.
The current screens are Dictation, History, Models, Settings, and Diagnostics;
run `pnpm tauri dev` to preview them locally.

## Privacy contract

AtlasStudio makes three guarantees:

1. **No network calls during dictation.** Audio capture, VAD, ASR, and text insertion
   are fully offline. Model downloads are explicit, user-initiated, and checksum-verified.
2. **No telemetry.** No analytics, no crash reporting, no usage tracking. Logs contain
   only operational metadata — never transcript text, clipboard content, or audio data.
3. **No cloud fallback.** If a model is missing or broken, the app fails locally with a
   clear error. There is no silent cloud path.

See [`docs/PRODUCT_CONTRACT.md`](docs/PRODUCT_CONTRACT.md) for the full specification.

## Supported platforms

| Platform | Minimum version | Architectures | Text insertion |
|---|---|---|---|
| **Windows** | Windows 10 1809+ (64-bit) | x86_64 | Clipboard → SendInput fallback |
| **macOS** | macOS 10.15 Catalina+ | x86_64, arm64 | Clipboard → CGEvent (Accessibility permission required) |
| **Linux (X11)** | Ubuntu 22.04+, Fedora 38+, Debian 12+, Arch | x86_64, aarch64 | Clipboard + X11 key simulation |
| **Linux (Wayland)** | Same distros, compositor-dependent | x86_64, aarch64 | Portal-based or copy-only fallback |

Wayland text injection depends on compositor support (GNOME/KDE portals). When no
approved method exists, AtlasStudio copies to clipboard with an instruction overlay so no
dictation is lost. See [`docs/SUPPORT_MATRIX.md`](docs/SUPPORT_MATRIX.md) for details.

## Installation

### From release binaries

Download the installer for your platform from the [releases page](../../releases).
Verify the SHA-256 checksum against the published hash before installing.

### Prerequisites

- **Windows:** WebView2 runtime (Evergreen, pre-installed on Windows 10 1809+)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Linux (X11):** `webkit2gtk-4.1`, GTK3, libsoup3, librsvg, AppIndicator
- **Linux (Wayland):** Same as X11 + `xdg-desktop-portal`

After installation, launch AtlasStudio and download the **Shenava Koochik** model from the
Models screen. No developer tools or internet connection are needed after the model is
installed.

## Development

### Requirements

- Rust 1.81+
- Node.js 20+ and pnpm 9+
- Platform-specific Tauri prerequisites ([Tauri docs](https://tauri.app/start/prerequisites/))

### Setup

```bash
pnpm install
pnpm tauri dev
```

### Build

```bash
pnpm tauri build
```

Release artifacts are produced in `crates/atlasstudio-desktop/target/release/bundle/`.

### Test and lint

```bash
# Rust
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo fmt --check
cargo deny check  # install cargo-deny separately; it is not vendored here

# Frontend
pnpm typecheck
pnpm lint
pnpm audit
```

All checks must pass before merging. CI runs the same commands on Windows, macOS, and
Linux. `cargo-deny-0.20.2` and `cargo-deny.tar.gz` are intentionally not committed or
vendored: cargo-deny is a development-time dependency, not an application runtime
dependency. The checked-in `deny.toml` is the reproducible policy consumed by the
installed tool.

## Architecture

AtlasStudio is a Tauri 2 application with a Rust workspace backend and React frontend.

```
crates/
├── atlasstudio-core       # Shared types, error handling, config
├── atlasstudio-audio      # CPAL capture, ring buffer, resampling, VAD
├── atlasstudio-asr        # ONNX Runtime inference, model loading
├── atlasstudio-nlp        # Post-processing, punctuation, normalisation
├── atlasstudio-storage    # SQLite history, settings, crash recovery
├── atlasstudio-platform   # OS-specific insertion, permissions, hotkeys
├── atlasstudio-plugins    # Tauri plugin glue (IPC, events)
├── atlasstudio-cli        # CLI for evaluation, fixtures, diagnostics
└── atlasstudio-desktop    # Tauri app entry point, tray, windows
src/
├── features/          # Feature-sliced React components
└── lib/               # Shared utilities, typed IPC bindings
```

Audio flows through a lock-free ring buffer from CPAL → Silero VAD → Shenava ASR →
text insertion. All processing is single-threaded per utterance to avoid contention.
The frontend receives events via Tauri's typed event system and renders overlays,
settings, and diagnostics.

## Model licence warning

AtlasStudio ships **no models**. You download them separately from the Models screen.

The default recommended model, **Shenava Koochik**, is licensed under
**CC-BY-NC-SA 4.0** (non-commercial). Commercial use requires a separate licence from
the model author. Other available models may have different terms.

**You are responsible for verifying that your model usage complies with its licence.**
AtlasStudio displays the licence for each model before download but does not enforce
restrictions at runtime. See [`docs/MODEL_LICENSE_POLICY.md`](docs/MODEL_LICENSE_POLICY.md)
for the full policy.

## Repository naming note

This repository may be checked out locally as `AtlasStudio`. The product name is **AtlasStudio**;
all crates use the `atlasstudio-*` prefix and the npm package is `atlasstudio`. The local
folder name has no effect on builds, releases, or functionality.

## Documentation

- [`docs/PRODUCT_CONTRACT.md`](docs/PRODUCT_CONTRACT.md) — privacy and behaviour guarantees
- [`docs/SUPPORT_MATRIX.md`](docs/SUPPORT_MATRIX.md) — platform support details
- [`docs/MODEL_LICENSE_POLICY.md`](docs/MODEL_LICENSE_POLICY.md) — model licensing rules
- [`docs/FEATURES.md`](docs/FEATURES.md) — feature registry with acceptance tests
- [`docs/PERSIAN_QUALITY_BAR.md`](docs/PERSIAN_QUALITY_BAR.md) — quality targets and metrics
- [`docs/PERFORMANCE_BUDGETS.md`](docs/PERFORMANCE_BUDGETS.md) — latency and resource limits
- [`docs/adr/`](docs/adr/) — architecture decision records

## Licence

AtlasStudio source code is licensed under **GPL-3.0-or-later**. Models are licensed
separately — see the model licence warning above.
