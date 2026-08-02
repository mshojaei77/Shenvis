Build a Persian-First Local Voice-Typing Desktop App 
 
**Working name:** Shenvis / Persian-first desktop dictation  
**Primary platform:** Windows, macOS, Linux desktop  
**Default mode:** local-only, offline, no account, no telemetry, unlimited core dictation

## Architecture locked for this plan

- **Desktop shell:** Tauri 2 + React + TypeScript.
- **Core runtime:** Rust workspace.
- **Audio:** CPAL → bounded ring buffer → optional RNNoise/WebRTC processing → Rubato resampling → Silero VAD → endpointing.
- **Persian ASR:** pluggable engines. Shenava is an optional Persian-first engine, but its current model licence is non-commercial; Vosk Persian and whisper.cpp provide permissive/commercially safer alternatives depending on their selected model licences.
- **TTS:** Piper or Coqui/sherpa-onnx. Vosk is ASR, not TTS.
- **Persian text:** immutable raw transcript → Unicode/spacing/ZWNJ normalisation → punctuation → optional correction/tone/translation.
- **Local AI:** llama.cpp, disabled unless the user installs a local model.
- **Insertion:** clipboard-first Unicode paste with native OS fallbacks.
- **Storage:** SQLite locally; secrets in the operating-system keyring.
- **Extensibility:** supervised out-of-process JSON-RPC plugins; WASI experiment for text-only transforms.
- **Business model:** free/open-source unlimited core; optional donations, support, enterprise packaging, and sponsored development. No artificial word limit.
- **Sync:** local-only default; user-owned folder sync or optional self-hosted encrypted plugin. No vendor cloud dependency.

---
## TODO 1 — Write the one-page product contract
* First go to [https://choosealicense.com/licenses/gpl-3.0/](https://choosealicense.com/licenses/gpl-3.0/) and learn the practical meaning of copyleft desktop-app licensing, then create `docs/PRODUCT_CONTRACT.md` stating: local/offline by default, no telemetry, Persian-first, source available under GPL-3.0-or-later, core dictation unlimited, and no account required.
* Expected visible result: open the file and confirm all six principles appear; run `rg "offline|telemetry|Persian|GPL|unlimited|account" docs/PRODUCT_CONTRACT.md`.

## TODO 2 — Resolve the cloud-sync contradiction
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn data-minimisation and privacy-by-design principles, then replace mandatory cloud sync with three explicit modes: local-only default, user-chosen folder sync, and optional self-hosted end-to-end encrypted sync plugin; document that no vendor cloud is contacted.
* Expected visible result: run `rg "local-only|folder sync|self-hosted" docs/PRODUCT_CONTRACT.md` and verify all three modes are documented.

## TODO 3 — Resolve the free-tier contradiction
* First go to [https://choosealicense.com/licenses/gpl-3.0/](https://choosealicense.com/licenses/gpl-3.0/) and learn how open-source products can fund development without feature-hostage, then remove word limits and paid-unlimited gating from the core product; define optional donations, paid support, enterprise packaging, and sponsored model hosting as funding mechanisms.
* Expected visible result: open `docs/BUSINESS_MODEL.md` and verify the core app remains unlimited and free.

## TODO 4 — Separate code licences from model licences
* First go to [https://reuse.software/tutorial/](https://reuse.software/tutorial/) and learn software bill-of-materials and per-file/per-asset licence tracking, then create `docs/MODEL_LICENSE_POLICY.md`; require every downloadable model to record licence, commercial-use status, source URL, checksum, size, and redistribution permission.
* Expected visible result: run `rg "commercial|checksum|redistribution" docs/MODEL_LICENSE_POLICY.md`.

## TODO 5 — Mark Shenava as an optional non-commercial engine
* First go to [https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning](https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning) and learn the Shenava family, exports, and model-card licence constraints, then add Shenava integration to the architecture but do not bundle its weights in commercial distributions unless a separate licence is obtained; expose a licence warning in the model manager.
* Expected visible result: run `rg "Shenava" docs/MODEL_LICENSE_POLICY.md` and inspect the recorded `CC-BY-NC-4.0` restriction.

## TODO 6 — Correct the Vosk TTS assumption
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn that Vosk is an offline automatic speech-recognition toolkit, then rename every planned `Vosk TTS` component to `Vosk ASR`; choose Piper or Coqui/sherpa-onnx for text-to-speech.
* Expected visible result: run `rg -n "Vosk TTS" .` and confirm it returns no matches.

## TODO 7 — Define supported operating-system versions
* First go to [https://v2.tauri.app/start/prerequisites/](https://v2.tauri.app/start/prerequisites/) and learn Tauri desktop prerequisites and platform-specific dependencies, then write the minimum supported Windows, macOS, X11 Linux, and Wayland Linux versions; explicitly label Wayland text injection as compositor-dependent.
* Expected visible result: open `docs/SUPPORT_MATRIX.md` and verify four platform rows and a Wayland caveat.

## TODO 8 — Define measurable performance budgets
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn benchmark-driven latency and regression thresholds, then set budgets for microphone-to-preview, end-of-speech-to-final-text, paste completion, idle RAM, active CPU, and battery mode; record separate targets for low, mid, and high hardware tiers.
* Expected visible result: run `rg "p50|p95|RAM|CPU" docs/PERFORMANCE_BUDGETS.md`.

## TODO 9 — Define the Persian quality bar
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn why Persian ASR must be tested across standard speech, accents, spontaneous speech, and age groups, then create a test matrix covering formal Persian, colloquial Persian, code-switching, noisy rooms, children, older speakers, and at least six regional accents.
* Expected visible result: run `rg "colloquial|code-switch|accent|children" docs/PERSIAN_QUALITY_BAR.md`.

## TODO 10 — Create the 200-plus feature registry
* First go to [https://semver.org/](https://semver.org/) and learn how stable feature identifiers support release planning, then create `docs/FEATURES.md` with immutable IDs such as `F-ASR-001`; map every feature to phase, owner, platform, model dependency, privacy risk, and acceptance test.
* Expected visible result: run `rg -c "^\| F-" docs/FEATURES.md` and ensure the count is at least 220.

## TODO 11 — Install the toolchains
* First go to [https://v2.tauri.app/start/prerequisites/](https://v2.tauri.app/start/prerequisites/) and learn the OS-specific Rust, Node.js, WebView, and build dependencies required by Tauri, then install stable Rust, pnpm, Node LTS, and the platform build tools on one Windows, one macOS, and one Linux development machine.
* Expected visible result: run `rustc --version && cargo --version && node --version && pnpm --version` on each machine.

## TODO 12 — Create the Tauri application
* First go to [https://v2.tauri.app/start/](https://v2.tauri.app/start/) and learn Tauri 2 project scaffolding with a React and TypeScript frontend, then scaffold `voice-typing` with Tauri 2, React, TypeScript, and Vite; use `pnpm` as the only JavaScript package manager.
* Expected visible result: run `pnpm tauri dev` and see an empty desktop window.

## TODO 13 — Create the Rust workspace
* First go to [https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html) and learn Cargo workspaces and shared dependency configuration, then split Rust code into `desktop`, `core`, `audio`, `asr`, `nlp`, `storage`, `platform`, `plugins`, and `cli` crates.
* Expected visible result: run `cargo metadata --no-deps` and confirm every crate is listed.

## TODO 14 — Create frontend feature folders
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn typed React component and state organisation, then create `src/features/dictation`, `models`, `history`, `settings`, `onboarding`, and `diagnostics`; prohibit business logic inside presentational components.
* Expected visible result: run `find src/features -maxdepth 1 -type d` or inspect the folders in the editor.

## TODO 15 — Add strict TypeScript
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn strict null checks, typed event handlers, and safe component props, then enable `strict`, `noUncheckedIndexedAccess`, and `exactOptionalPropertyTypes` in `tsconfig.json`; fix all scaffold errors.
* Expected visible result: run `pnpm tsc --noEmit` and get exit code 0.

## TODO 16 — Add Rust formatting and lint gates
* First go to [https://doc.rust-lang.org/clippy/](https://doc.rust-lang.org/clippy/) and learn rustfmt and Clippy as learning and correctness tools, then add `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` scripts.
* Expected visible result: run both commands and get zero warnings.

## TODO 17 — Add frontend lint gates
* First go to [https://vite.dev/guide/](https://vite.dev/guide/) and learn Vite project scripts and modern frontend validation, then configure ESLint for TypeScript and React hooks; add a formatting check without changing runtime code.
* Expected visible result: run `pnpm lint` and get exit code 0.

## TODO 18 — Adopt conventional commits
* First go to [https://www.conventionalcommits.org/en/v1.0.0/](https://www.conventionalcommits.org/en/v1.0.0/) and learn machine-readable commit intent and release-note generation, then add `CONTRIBUTING.md` examples for `feat:`, `fix:`, `perf:`, `docs:`, and breaking changes.
* Expected visible result: run `rg "feat:|fix:|perf:" CONTRIBUTING.md`.

## TODO 19 — Add a decision log
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn how the Tauri frontend, IPC boundary, and Rust process relate, then create `docs/adr/` and write ADRs for Tauri, Rust audio ownership, pluggable ASR, local-only defaults, and clipboard-first insertion.
* Expected visible result: run `ls docs/adr` and verify at least five ADR files.

## TODO 20 — Add dependency licence checks
* First go to [https://github.com/EmbarkStudios/cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and learn Cargo advisory, licence, duplicate, and source checks, then install cargo-deny; create `deny.toml` with an explicit licence allow-list and a ban on unknown git dependencies.
* Expected visible result: run `cargo deny check` and get exit code 0.

## TODO 21 — Add JavaScript dependency auditing
* First go to [https://vite.dev/guide/](https://vite.dev/guide/) and learn package-lock integrity and dependency update discipline, then commit `pnpm-lock.yaml`, disable install scripts by default where possible, and add `pnpm audit` to the weekly workflow.
* Expected visible result: run `pnpm install --frozen-lockfile` successfully.

## TODO 22 — Create a cross-platform CI matrix
* First go to [https://docs.github.com/actions/writing-workflows/choosing-what-your-workflow-does/running-variations-of-jobs-in-a-workflow](https://docs.github.com/actions/writing-workflows/choosing-what-your-workflow-does/running-variations-of-jobs-in-a-workflow) and learn GitHub Actions matrix jobs across operating systems, then add Windows, macOS, and Ubuntu jobs that run frontend checks, Rust checks, and a minimal Tauri build.
* Expected visible result: push a branch and see three green CI jobs.

## TODO 23 — Build release artifacts in CI
* First go to [https://github.com/tauri-apps/tauri-action](https://github.com/tauri-apps/tauri-action) and learn the official Tauri GitHub Action, then configure tagged builds to create Windows, macOS, and Linux draft release artifacts without publishing automatically.
* Expected visible result: push a test tag and verify a draft release contains artifacts for all three OS families.

## TODO 24 — Create issue and pull-request templates
* First go to [https://www.conventionalcommits.org/en/v1.0.0/](https://www.conventionalcommits.org/en/v1.0.0/) and learn reproducible bug reports and small reviewable changes, then add templates for bug, performance regression, Persian transcription error, feature request, and model licence review.
* Expected visible result: open GitHub’s new-issue page and verify all templates appear.

## TODO 25 — Create a public roadmap
* First go to [https://semver.org/](https://semver.org/) and learn semantic versions and release scope, then define milestones `0.1 audio`, `0.2 Persian dictation`, `0.3 global paste`, `0.4 model manager`, `0.5 accessibility`, `1.0 stable`.
* Expected visible result: open `ROADMAP.md` and verify every milestone has entry and exit criteria.

## TODO 26 — Create typed Tauri commands
* First go to [https://v2.tauri.app/develop/calling-rust/](https://v2.tauri.app/develop/calling-rust/) and learn typed frontend-to-Rust command invocation, then add a `get_app_status` command returning version, platform, engine state, and privacy mode.
* Expected visible result: run the app, invoke the command from the dev console, and see a typed JSON object.

## TODO 27 — Create typed Rust-to-frontend events
* First go to [https://v2.tauri.app/develop/calling-frontend/](https://v2.tauri.app/develop/calling-frontend/) and learn event emission from Rust into the webview, then emit `dictation-state-changed`, `partial-transcript`, `final-transcript`, and `error` events.
* Expected visible result: run `pnpm tauri dev`, start the mock engine, and see events in the UI log.

## TODO 28 — Create the tray icon
* First go to [https://v2.tauri.app/learn/system-tray/](https://v2.tauri.app/learn/system-tray/) and learn Tauri tray creation, menus, and click events, then add a tray icon with Start dictation, Pause, Open, Settings, and Quit.
* Expected visible result: launch the app and verify all five tray actions work.

## TODO 29 — Keep the app alive when the window closes
* First go to [https://v2.tauri.app/learn/system-tray/](https://v2.tauri.app/learn/system-tray/) and learn background tray-app lifecycle, then intercept window close, hide the window, and keep audio services stopped unless a dictation mode is active.
* Expected visible result: close the window and verify the tray remains while Task Manager/Activity Monitor shows one process.

## TODO 30 — Add single-instance protection
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn desktop process lifecycle and deep-link activation, then prevent two app instances; focus the existing window when the executable is launched twice.
* Expected visible result: double-launch the app and verify only one process and one window exist.

## TODO 31 — Add global shortcut registration
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn registering and unregistering system-wide shortcuts, then register a default push-to-talk shortcut and show a conflict error instead of silently failing.
* Expected visible result: press the shortcut outside the app and see the listening overlay.

## TODO 32 — Add editable shortcut capture
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn shortcut parsing and platform modifier differences, then build a shortcut recorder that accepts keyboard combinations, rejects reserved keys, and saves the result.
* Expected visible result: change the shortcut, restart the app, and verify the new combination works.

## TODO 33 — Add push-to-talk key-down handling
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn press and release semantics for global shortcuts, then start capture on key-down and stop/finalise on key-up; protect against repeated key events.
* Expected visible result: hold the shortcut for three seconds, release it, and see exactly one transcript.

## TODO 34 — Add toggle dictation mode
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn stateful global shortcut actions, then use a second configurable shortcut to toggle capture on and off.
* Expected visible result: press once to start and once to stop; verify the tray state changes both times.

## TODO 35 — Add cancel-dictation shortcut
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn safe interruption of background work, then register Escape or a configurable global cancel action that discards the active utterance.
* Expected visible result: speak, cancel, and confirm no text is pasted or added to history.

## TODO 36 — Add undo-last-dictation shortcut
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn reversible text insertion workflows, then store the exact last inserted text and issue an app-appropriate undo only when the target window is unchanged.
* Expected visible result: dictate into a text editor, invoke undo, and verify only the last insertion disappears.

## TODO 37 — Add auto-start setting
* First go to [https://v2.tauri.app/plugin/autostart/](https://v2.tauri.app/plugin/autostart/) and learn cross-platform launch-at-login behaviour, then add a disabled-by-default auto-start toggle and show its actual OS registration state.
* Expected visible result: enable it, reboot or log out/in, and confirm the tray starts without opening the main window.

## TODO 38 — Add a compact listening overlay
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn multi-window desktop UI and focus-safe overlays, then create a click-through-capable small overlay showing listening, processing, error, and success states without stealing text-field focus.
* Expected visible result: start dictation in another app and confirm the overlay appears while the caret stays active.

## TODO 39 — Add overlay positioning
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn display geometry and persisted window positions, then support bottom-centre, top-centre, near-caret where available, and custom monitor positions.
* Expected visible result: change positions and verify the overlay reappears in the saved location after restart.

## TODO 40 — Add multi-monitor support
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn monitor enumeration and scale factors, then place the overlay on the monitor containing the active window and handle mixed DPI.
* Expected visible result: move a text editor between monitors and verify the overlay follows on the next dictation.

## TODO 41 — Add dark and light themes
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn theme state and system preference handling, then implement system, light, and dark modes with no flash during startup.
* Expected visible result: switch OS theme and verify system mode updates immediately.

## TODO 42 — Add high-contrast mode
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn contrast requirements and non-colour status cues, then provide a high-contrast theme using borders, labels, and shapes in addition to colour.
* Expected visible result: run a contrast checker and verify listening/error states remain distinguishable in grayscale.

## TODO 43 — Add UI scale controls
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn text resizing and layout reflow, then support 80%–200% app scaling without clipped controls or horizontal overflow.
* Expected visible result: set 200% scale and keyboard-navigate every settings page.

## TODO 44 — Add Persian-first locale selection
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn the HTML `dir` attribute and RTL inheritance, then default to Persian when the OS locale is Persian; support Persian and English UI packs with correct direction switching.
* Expected visible result: switch locale and inspect that `<html dir>` changes between `rtl` and `ltr`.

## TODO 45 — Add searchable settings
* First go to [https://sqlite.org/fts5.html](https://sqlite.org/fts5.html) and learn full-text search concepts for local settings discovery, then index setting titles, aliases, and help keywords; include Persian and English synonyms.
* Expected visible result: search `نیم‌فاصله`, `hotkey`, and `مدل`; verify the correct settings are highlighted.

## TODO 46 — Enumerate microphone devices
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn audio hosts, input devices, and supported stream configurations, then list microphones with stable internal IDs, friendly names, channel counts, and sample rates.
* Expected visible result: open Audio settings and verify all OS microphones appear.

## TODO 47 — Select the default microphone
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn default input-device discovery, then use the OS default microphone until the user chooses another device.
* Expected visible result: change the OS default device and restart; verify the app follows it.

## TODO 48 — Persist a preferred microphone
* First go to [https://v2.tauri.app/plugin/store/](https://v2.tauri.app/plugin/store/) and learn small local settings persistence, then save the chosen microphone ID and fall back cleanly when it disappears.
* Expected visible result: unplug the chosen microphone and verify a visible fallback warning appears.

## TODO 49 — Request microphone permission
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn platform audio permissions and failure states, then implement guided permission prompts for Windows, macOS, and Linux portals without retry loops.
* Expected visible result: deny permission and verify the app shows exact recovery steps instead of crashing.

## TODO 50 — Build the capture stream
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn real-time input callbacks and sample-format conversion, then capture mono floating-point frames without allocating or logging inside the callback.
* Expected visible result: run the audio diagnostics page and see a live input level meter.

## TODO 51 — Add a lock-free audio ring buffer
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn ownership, concurrency, and bounded memory, then move callback frames into a bounded ring buffer consumed by the processing thread; define overflow metrics.
* Expected visible result: run a 20-minute capture and confirm memory stays bounded.

## TODO 52 — Convert stereo to mono
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn channel layouts and sample averaging, then downmix multi-channel input deterministically while avoiding clipping.
* Expected visible result: feed a stereo fixture and run `cargo test -p audio downmix`.

## TODO 53 — Resample to model rate
* First go to [https://github.com/HEnquist/rubato](https://github.com/HEnquist/rubato) and learn chunked real-time sample-rate conversion, then resample arbitrary device rates to 16 kHz for ASR and 48 kHz for RNNoise when enabled.
* Expected visible result: run `cargo test -p audio resample` and verify expected output lengths.

## TODO 54 — Normalise sample amplitude safely
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn numeric conversion and clipping protection, then convert integer device samples to normalised floats and clamp invalid values.
* Expected visible result: run property tests over i16, u16, and f32 input ranges.

## TODO 55 — Add input gain control
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn digital gain and headroom, then offer automatic, neutral, and manual gain modes; show clipping warnings.
* Expected visible result: raise gain while speaking loudly and verify the clipping indicator appears.

## TODO 56 — Add silence-floor calibration
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn speech probability thresholds and environment calibration, then record two seconds of room tone during optional setup and derive a conservative initial noise floor.
* Expected visible result: run calibration in a quiet and noisy room and compare the displayed thresholds.

## TODO 57 — Add a pre-roll buffer
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn avoiding clipped first phonemes around VAD triggers, then retain 300–700 ms of audio before detected speech and prepend it to each utterance.
* Expected visible result: say a word beginning immediately after hotkey press and verify the first syllable is preserved.

## TODO 58 — Add a post-roll buffer
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn protecting final phonemes before endpoint finalisation, then retain configurable trailing audio after speech probability drops.
* Expected visible result: say a word ending in a quiet consonant and verify it is not truncated.

## TODO 59 — Add RNNoise suppression
* First go to [https://github.com/xiph/rnnoise](https://github.com/xiph/rnnoise) and learn frame-based neural noise suppression, then make noise suppression optional; process 48 kHz frames before resampling to ASR rate; expose bypass and strength presets.
* Expected visible result: run an A/B recording with fan noise and play both versions locally.

## TODO 60 — Add echo cancellation adapter
* First go to [https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/) and learn WebRTC audio-processing modules and render-reference requirements, then create an optional AEC interface that activates only when system-output reference audio is available.
* Expected visible result: play TTS while recording and verify the diagnostics page reports AEC active or explicitly unavailable.

## TODO 61 — Add automatic gain control adapter
* First go to [https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/) and learn automatic gain control trade-offs, then add optional AGC with conservative defaults and a bypass for studio microphones.
* Expected visible result: compare waveform peaks before and after AGC in the built-in recorder.

## TODO 62 — Add high-pass filtering
* First go to [https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/) and learn removing low-frequency rumble before speech recognition, then add an optional speech-oriented high-pass filter and benchmark its CPU cost.
* Expected visible result: record keyboard desk bumps and verify reduced low-frequency energy in diagnostics.

## TODO 63 — Add audio device hot-plug handling
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn device removal and stream reconstruction, then detect device disconnects, stop safely, choose fallback input, and notify the user.
* Expected visible result: unplug a USB microphone during dictation and verify recovery without app restart.

## TODO 64 — Add sample-clock drift handling
* First go to [https://github.com/HEnquist/rubato](https://github.com/HEnquist/rubato) and learn adaptive resampling ratios, then measure long-session buffer drift and adjust the resampling ratio gradually instead of dropping frames.
* Expected visible result: run a 30-minute synthetic stream and verify the ring-buffer fill stays within bounds.

## TODO 65 — Add audio health metrics
* First go to [https://tokio.rs/tokio/topics/tracing](https://tokio.rs/tokio/topics/tracing) and learn structured local diagnostics, then record underruns, overruns, callback duration, peak level, sample rate, and device changes without storing speech.
* Expected visible result: open Diagnostics and verify counters update while audio content is absent.

## TODO 66 — Add a built-in microphone test
* First go to [https://docs.rs/hound/latest/hound/](https://docs.rs/hound/latest/hound/) and learn WAV writing and deterministic playback fixtures, then record five seconds to a temporary WAV, play it back, then offer Delete; never add it to history automatically.
* Expected visible result: run the test and verify the temporary file disappears after Delete.

## TODO 67 — Add the full audio recorder
* First go to [https://docs.rs/hound/latest/hound/](https://docs.rs/hound/latest/hound/) and learn streaming WAV encoding and metadata, then provide explicit record, pause, resume, stop, and save controls independent of dictation.
* Expected visible result: record one minute, save WAV, and inspect duration/sample rate with `ffprobe`.

## TODO 68 — Add long-session chunking
* First go to [https://docs.rs/hound/latest/hound/](https://docs.rs/hound/latest/hound/) and learn bounded file writes and crash-safe segment rotation, then rotate recordings and transcript state into small chunks while presenting one logical session.
* Expected visible result: record 25 minutes and verify no single in-memory audio buffer grows with session length.

## TODO 69 — Add audio fixture tooling
* First go to [https://ffmpeg.org/documentation.html](https://ffmpeg.org/documentation.html) and learn audio conversion, trimming, mixing, and resampling, then create scripts that make clean, noisy, clipped, quiet, stereo, and mismatched-rate test fixtures.
* Expected visible result: run `pnpm fixtures:audio` and verify fixtures are generated deterministically.

## TODO 70 — Add battery-friendly audio mode
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn buffer size and wake-up frequency trade-offs, then use larger buffers, disable live preview, and prefer lightweight VAD/ASR when battery saver is active.
* Expected visible result: enable battery mode and verify diagnostics show the low-power profile.

## TODO 71 — Integrate Silero VAD
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn streaming speech-probability inference and model state, then run Silero VAD locally on fixed-size frames and expose speech probability to the Rust state machine.
* Expected visible result: speak and pause; verify the live probability graph tracks speech.

## TODO 72 — Add WebRTC VAD fallback
* First go to [https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/) and learn traditional frame-level voice detection, then implement a lightweight fallback for unsupported ONNX environments.
* Expected visible result: force fallback mode and verify dictation still segments speech.

## TODO 73 — Create the endpoint state machine
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn hysteresis, minimum speech, and minimum silence, then implement Idle, Primed, Speaking, Trailing, Finalising, and Cancelled states with explicit transition tests.
* Expected visible result: run `cargo test -p audio endpoint_state`.

## TODO 74 — Tune minimum speech duration
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn rejecting clicks and brief non-speech sounds, then ignore events shorter than the configured speech duration unless push-to-talk is active.
* Expected visible result: snap fingers near the microphone and verify no utterance is created.

## TODO 75 — Tune minimum silence duration
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn latency versus premature endpoint trade-offs, then provide Fast, Balanced, and Patient silence presets with measured delays.
* Expected visible result: say a sentence with a short thinking pause and compare all three presets.

## TODO 76 — Add maximum utterance duration
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn bounded streaming segments, then finalise or roll over very long utterances without losing words.
* Expected visible result: speak or replay audio for longer than the limit and verify contiguous transcript segments.

## TODO 77 — Add punctuation-aware endpoint extension
* First go to [https://arxiv.org/abs/2603.05314](https://arxiv.org/abs/2603.05314) and learn sentence boundaries in Persian text, then extend the endpoint briefly when partial text ends in a conjunction or clearly incomplete phrase.
* Expected visible result: test fixtures ending with `و`, `که`, and `اما`; verify they are not finalised too early.

## TODO 78 — Prototype semantic turn detection
* First go to [https://github.com/pipecat-ai/smart-turn](https://github.com/pipecat-ai/smart-turn) and learn open-source native-audio turn-completion modelling, then integrate Smart Turn as an optional experimental backend behind a feature flag.
* Expected visible result: run an A/B endpoint benchmark and output false-cut and delay metrics.

## TODO 79 — Add manual endpoint sensitivity
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn user-facing threshold controls without exposing model internals, then map a simple sensitivity slider to validated threshold presets and reset options.
* Expected visible result: move the slider and verify diagnostics show the selected preset values.

## TODO 80 — Add VAD visual feedback
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn real-time state rendering without excessive re-renders, then display listening level, speech detected, trailing silence, and finalising states.
* Expected visible result: speak a phrase and visually observe all states in order.

## TODO 81 — Add wake-word engine abstraction
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn separating wake-word inference from app actions, then define a backend trait for openWakeWord and future engines; keep it disabled by default.
* Expected visible result: run unit tests with a fake backend and verify wake events route to the state machine.

## TODO 82 — Integrate openWakeWord
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn local wake-word scoring and thresholds, then run openWakeWord continuously only when hands-free mode is enabled.
* Expected visible result: enable hands-free mode, say the configured phrase, and see dictation start.

## TODO 83 — Train a Persian wake word
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn custom wake-word data generation, augmentation, training, and ONNX export, then choose a two- or three-syllable Persian phrase, collect real positives/negatives, train, and package the model separately from code.
* Expected visible result: run the wake-word evaluation script and report false accepts per hour plus miss rate.

## TODO 84 — Add wake-word enrolment
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn user-specific positive examples and threshold calibration, then let users record several local samples to calibrate sensitivity without uploading audio.
* Expected visible result: complete enrolment offline and verify the personalised threshold is stored locally.

## TODO 85 — Add wake-word false-trigger protection
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn debounce, cooldown, and confirmation signals, then require a cooldown and optional confirmation tone before opening the utterance buffer.
* Expected visible result: play TV speech for one hour and record the number of false starts.

## TODO 86 — Add sleep and wake voice commands
* First go to [https://github.com/dscripka/openWakeWord](https://github.com/dscripka/openWakeWord) and learn limited command grammar after activation, then support Persian and English phrases for stop listening and resume listening, processed locally.
* Expected visible result: say the sleep command and verify the microphone indicator changes to inactive.

## TODO 87 — Add wake-word privacy indicator
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn persistent disclosure for always-listening features, then show an unmistakable tray/overlay state whenever wake-word audio is being processed.
* Expected visible result: enable hands-free mode and verify the indicator remains visible even with the main window closed.

## TODO 88 — Add no-speech timeout
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn recovering from accidental activation, then cancel an activation when no speech follows within a configurable interval.
* Expected visible result: trigger the wake word, stay silent, and verify the app returns to idle.

## TODO 89 — Add barge-in during local TTS
* First go to [https://github.com/snakers4/silero-vad](https://github.com/snakers4/silero-vad) and learn speech detection while voice feedback is playing, then pause or duck TTS when the user starts speaking and prevent the TTS audio from becoming input.
* Expected visible result: enable read-back, interrupt it, and verify capture begins cleanly.

## TODO 90 — Build endpoint regression fixtures
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn representative spontaneous Persian pauses and accents, then create labelled fixtures with expected start/end times for short commands, long dictation, hesitations, and code-switching.
* Expected visible result: run `cargo test -p audio endpoint_fixtures` and produce a timing report.

## TODO 91 — Define the ASR engine trait
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn traits, async cancellation, and streaming result types, then define load, unload, start, push_audio, partial, finalise, cancel, capabilities, and health methods.
* Expected visible result: run unit tests against a fake engine.

## TODO 92 — Define engine capability flags
* First go to [https://semver.org/](https://semver.org/) and learn stable feature negotiation, then represent streaming, partials, word timestamps, language ID, hotwords, GPU, quantisation, diarisation, and translation as capabilities.
* Expected visible result: open Diagnostics and verify each installed engine reports a capability table.

## TODO 93 — Add engine lifecycle management
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn resource ownership and deterministic teardown, then load one active model at a time by default, cancel in-flight work safely, and release memory on switch.
* Expected visible result: switch engines repeatedly and verify process memory returns near baseline.

## TODO 94 — Add engine crash isolation
* First go to [https://v2.tauri.app/develop/sidecar/](https://v2.tauri.app/develop/sidecar/) and learn sidecar process spawning and event handling, then run heavy or Python-only engines in supervised sidecars so a model crash cannot terminate the UI.
* Expected visible result: kill the sidecar manually and verify the app reports failure and can restart it.

## TODO 95 — Create the Shenava adapter
* First go to [https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning](https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning) and learn Shenava ONNX, sherpa-onnx, and native-Rust export options, then implement the adapter first against the sherpa-onnx or tract streaming export; keep weight download separate and licence-gated.
* Expected visible result: install the model in a non-commercial build and transcribe a Persian fixture.

## TODO 96 — Benchmark Shenava model sizes
* First go to [https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning](https://huggingface.co/collections/Reza2kn/shenava-10-open-streaming-persian-asr-and-captioning) and learn the Koochik, Rizeh, and Rizeh-Pizeh trade-offs, then measure WER/CER, real-time factor, first-partial latency, RAM, and model load time on three hardware tiers.
* Expected visible result: run `pnpm bench:shenava` and generate `benchmarks/shenava.json`.

## TODO 97 — Create the Vosk adapter
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn offline streaming recogniser APIs and partial/final results, then integrate Vosk as the low-resource ASR backend with Persian and selected language models.
* Expected visible result: select Vosk Persian Small and see partial text on a CPU-only machine.

## TODO 98 — Add Vosk grammar mode
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn restricted vocabulary grammars for command recognition, then use dynamic phrase lists for punctuation, formatting, emoji, and app commands without restricting normal dictation mode.
* Expected visible result: run command-mode fixtures and verify command accuracy improves.

## TODO 99 — Benchmark Vosk Persian models
* First go to [https://alphacephei.com/vosk/models](https://alphacephei.com/vosk/models) and learn model size, licence, and published Persian model characteristics, then compare small and large Persian Vosk models on the same local corpus.
* Expected visible result: run `pnpm bench:vosk-fa` and generate an accuracy/latency table.

## TODO 100 — Create the whisper.cpp adapter
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn local multilingual Whisper inference, quantisation, and platform acceleration, then integrate whisper.cpp through a native library or supervised sidecar; support partial-window transcription.
* Expected visible result: select a quantised multilingual model and transcribe Persian offline.

## TODO 101 — Add whisper.cpp CPU profiles
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn thread counts, model sizes, and quantised weights, then create Tiny, Balanced, Accurate, and Custom presets based on benchmarked hardware.
* Expected visible result: change profiles and verify the model manager predicts RAM and disk usage.

## TODO 102 — Add whisper.cpp GPU acceleration
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn Metal, CUDA, Vulkan, and other supported backends, then detect available accelerators and use an explicit opt-in or Auto mode with fallback.
* Expected visible result: open Diagnostics and verify the selected backend matches the actual device.

## TODO 103 — Add faster-whisper experimental backend
* First go to [https://v2.tauri.app/develop/sidecar/](https://v2.tauri.app/develop/sidecar/) and learn packaging a Python/CTranslate2 sidecar, then support faster-whisper as an optional expert backend, not the default desktop dependency.
* Expected visible result: install the optional engine and complete an offline transcription test.

## TODO 104 — Add sherpa-onnx backend
* First go to [https://github.com/k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and learn streaming and non-streaming ONNX speech processing, then integrate sherpa-onnx as a common runtime for compatible ASR, VAD, and TTS models.
* Expected visible result: run one streaming ASR fixture through the sherpa backend.

## TODO 105 — Add automatic language detection
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn Whisper language identification and confidence, then detect language at utterance start, allow locking Persian, and avoid switching on very short clips.
* Expected visible result: replay Persian, English, and mixed fixtures and inspect detected-language events.

## TODO 106 — Add Persian-English code switching
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn code-switch error measurement and language-boundary problems, then keep Persian as the base language while preserving embedded English terms; add mixed-token evaluation fixtures.
* Expected visible result: run `pnpm bench:codeswitch` and inspect word-level errors.

## TODO 107 — Add language lock
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn forcing a known transcription language, then offer Persian, Auto, and per-language choices to reduce short-utterance misclassification.
* Expected visible result: lock Persian and verify English-only audio does not silently change the setting.

## TODO 108 — Add translation mode
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn speech translation versus transcription, then implement opt-in local translation only on engines that declare the capability; never replace the original transcript.
* Expected visible result: dictate Persian and verify both original and translated fields are available.

## TODO 109 — Add model-specific hotwords
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn recogniser vocabulary adaptation and its limits, then pass custom vocabulary to engines that support it and use post-correction for engines that do not.
* Expected visible result: add a rare surname and verify the capability UI explains the applied method.

## TODO 110 — Add partial transcript stabilisation
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn overlapping windows and revision of unstable tokens, then mark unstable suffixes, preserve stable prefixes, and avoid flickering the whole sentence.
* Expected visible result: speak continuously and verify only the final few words change.

## TODO 111 — Add final transcript reconciliation
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn merging partial and final hypotheses, then replace partial text atomically with the final hypothesis while preserving user edits made in preview.
* Expected visible result: edit a partial word, finalise, and verify the app prompts before overwriting that edit.

## TODO 112 — Add confidence data model
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn word and utterance confidence values, then normalise confidence outputs across engines and mark unavailable values honestly.
* Expected visible result: inspect transcript JSON and verify confidence is numeric or explicitly null.

## TODO 113 — Add alternative hypotheses
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn N-best recognition results, then show alternatives only when an engine supplies them and confidence is low.
* Expected visible result: use an ambiguous fixture and select an alternative before paste.

## TODO 114 — Add word timestamps
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn timestamped transcription output, then store optional start/end times per word and segment for exports and diarisation.
* Expected visible result: export JSON and verify monotonically increasing timestamps.

## TODO 115 — Add cancellation propagation
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn cooperative cancellation across threads and processes, then cancel decoding immediately when the user cancels or switches models.
* Expected visible result: start a long file transcription, cancel, and verify CPU usage drops promptly.

## TODO 116 — Add ASR timeout protection
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn timeouts and stuck-worker recovery, then set separate load, partial, final, and shutdown deadlines; restart failed sidecars.
* Expected visible result: inject a hanging fake engine and verify the supervisor recovers.

## TODO 117 — Add transcript de-duplication
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn overlap-window duplicate token removal, then merge adjacent chunks using timestamp and token overlap rather than naive string matching.
* Expected visible result: run overlapping fixtures and verify repeated phrases disappear.

## TODO 118 — Add hallucination guards
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn silence/noise hallucination failure modes, then reject low-speech-probability segments, repeated-token loops, and known non-speech boilerplate using conservative rules.
* Expected visible result: feed silence and music fixtures and verify no text is pasted.

## TODO 119 — Add per-app engine profiles
* First go to [https://v2.tauri.app/plugin/store/](https://v2.tauri.app/plugin/store/) and learn application-specific configuration resolution, then choose a lightweight engine for chat, a high-accuracy engine for documents, and command grammar for IDEs.
* Expected visible result: focus three configured apps and verify the active profile changes.

## TODO 120 — Add hardware auto-benchmark
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn short reproducible startup benchmarks, then measure CPU features, available memory, accelerator support, and a tiny inference sample to recommend models.
* Expected visible result: run the benchmark and verify a recommendation with reasons is displayed.

## TODO 121 — Add accuracy feedback capture
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn local-only correction feedback, then let users mark a transcript wrong and save audio only after explicit consent; support text-only corrections by default.
* Expected visible result: correct a phrase and verify no audio file exists unless the audio checkbox was enabled.

## TODO 122 — Create a local Persian evaluation set
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn balanced benchmark design and demographic caveats, then collect or reference legally usable clips across formal, colloquial, accents, noise, domains, and code switching; document consent and licences.
* Expected visible result: run the dataset validator and verify every clip has metadata and a licence.

## TODO 123 — Calculate WER and CER
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn word and character error rates for Persian ASR, then implement normalised and raw WER/CER, preserving a raw transcript for audit.
* Expected visible result: run `pnpm bench:accuracy` and generate both raw and normalised scores.

## TODO 124 — Add semantic keyword scoring
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn why names, numbers, negation, and domain terms deserve separate tracking, then measure exact preservation of critical words in addition to aggregate WER.
* Expected visible result: run the critical-keyword suite and verify a separate pass rate is reported.

## TODO 125 — Create an engine comparison screen
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn decision-support UI rather than a single unexplained score, then show licence, disk, RAM, latency, Persian score, language count, GPU support, and privacy status.
* Expected visible result: open Models and compare at least three installed engines side by side.

## TODO 126 — Create an immutable raw transcript stage
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn the difference between ASR output and normalised text, then store raw engine output separately from every later transformation.
* Expected visible result: inspect history JSON and verify `raw_text` never changes after creation.

## TODO 127 — Normalise Arabic and Persian Yeh
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn Persian character normalisation, then map Arabic Yeh variants to Persian Yeh while preserving the raw transcript.
* Expected visible result: run unit tests containing `ي`, `ى`, and `ی`.

## TODO 128 — Normalise Arabic and Persian Kaf
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn Unicode variants common in Persian text, then map Arabic Kaf to Persian Kaf in the normalised layer.
* Expected visible result: run unit tests containing `ك` and `ک`.

## TODO 129 — Normalise whitespace
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn Persian-aware spacing and Unicode whitespace, then collapse accidental repeated spaces while preserving explicit new lines and code blocks.
* Expected visible result: run the text-normalisation golden tests.

## TODO 130 — Handle ZWNJ safely
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn half-space behaviour in Persian compounds and affixes, then implement conservative rules for common prefixes/suffixes and never insert ZWNJ inside URLs, emails, or code.
* Expected visible result: test `می‌روم`, `نمی‌شود`, plural suffixes, URLs, and code identifiers.

## TODO 131 — Add user-selectable ZWNJ policy
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn Unicode direction and invisible-character usability, then offer Standard, Minimal, Preserve-ASR, and Disabled policies with examples.
* Expected visible result: switch policies and copy output into a plain-text editor to verify code points.

## TODO 132 — Normalise Persian and Latin digits
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn speech/text normalisation for numbers, then support Persian digits, Latin digits, and preserve-spoken modes; make the choice profile-specific.
* Expected visible result: dictate several numbers and verify each policy.

## TODO 133 — Format Iranian phone numbers
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn number-class detection in speech normalisation, then recognise likely Iranian mobile and landline sequences and format only above a confidence threshold.
* Expected visible result: dictate test numbers and verify ambiguous numbers remain untouched.

## TODO 134 — Format dates
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn spoken date interpretation and ambiguity, then support Solar Hijri, Gregorian, and literal-spoken modes; ask before converting ambiguous dates in preview mode.
* Expected visible result: dictate `دوم مرداد هزار و چهارصد و پنج` and inspect alternatives.

## TODO 135 — Format times
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn spoken time normalisation, then convert clear time expressions while preserving casual phrases that are not actual times.
* Expected visible result: run time-expression golden tests.

## TODO 136 — Format currency
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn spoken symbols, currencies, and locale-aware separators, then support toman, rial, dollar, euro, and user-defined currency formats.
* Expected visible result: dictate currency fixtures and inspect exact Unicode output.

## TODO 137 — Preserve URLs
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn normalising speech into web addresses, then create a command mode for dot, slash, dash, underscore, and common domain suffixes.
* Expected visible result: dictate a URL and open it manually to verify validity.

## TODO 138 — Preserve email addresses
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn speech expansion into structured addresses, then support `at`, `dot`, Persian command synonyms, and user snippets for frequent addresses.
* Expected visible result: dictate an email and validate it with a local parser.

## TODO 139 — Add Persian punctuation restoration
* First go to [https://arxiv.org/abs/2603.05314](https://arxiv.org/abs/2603.05314) and learn the PersianPunc approach and the risk of LLM over-correction, then integrate the lightweight punctuation model as an optional post-processor that only inserts punctuation.
* Expected visible result: run the Persian punctuation test set and verify words remain byte-for-byte unchanged.

## TODO 140 — Add punctuation commands
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn restricted grammar recognition for control phrases, then support Persian and English commands for comma, period, question mark, colon, semicolon, quotes, parentheses, and ellipsis.
* Expected visible result: dictate every command and verify the symbol appears without the command words.

## TODO 141 — Add smart Persian question marks
* First go to [https://arxiv.org/abs/2603.05314](https://arxiv.org/abs/2603.05314) and learn sentence-level punctuation decisions, then use Persian `؟` in Persian contexts and `?` in code/English profiles.
* Expected visible result: dictate Persian and English questions and verify the correct glyph.

## TODO 142 — Add smart comma style
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn RTL punctuation rendering, then use Persian comma `،` in Persian prose and ASCII comma in code or English profiles.
* Expected visible result: dictate mixed content and verify profile-specific punctuation.

## TODO 143 — Add filler-word removal
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn token-level transformations and false-positive avoidance, then remove configurable fillers such as `اِ`, `اوم`, `یعنی` only when detected as discourse fillers; preserve meaningful uses.
* Expected visible result: run colloquial fixtures and compare raw versus cleaned text.

## TODO 144 — Add repeated-word cleanup
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn disfluency correction without deleting emphasis, then collapse accidental immediate repetitions while preserving deliberate emphatic repetition through a strict threshold.
* Expected visible result: test `من من فکر می‌کنم` and intentional repetition fixtures.

## TODO 145 — Add false-start cleanup
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn speech repair patterns, then detect short abandoned prefixes followed by a restart and offer a preview diff instead of silently deleting in strict mode.
* Expected visible result: run repair-pattern fixtures and inspect diffs.

## TODO 146 — Add colloquial-preserve mode
* First go to [https://github.com/Dadmatech/DadmaTools](https://github.com/Dadmatech/DadmaTools) and learn Persian tokenisation and linguistic processing, then keep informal vocabulary and endings while still fixing Unicode, spacing, and punctuation.
* Expected visible result: dictate colloquial fixtures and verify words are not formalised.

## TODO 147 — Add colloquial-to-formal mode
* First go to [https://github.com/Dadmatech/DadmaTools](https://github.com/Dadmatech/DadmaTools) and learn Persian normalisation and linguistic transformations, then create an optional formalisation stage driven by rules first and a local model second.
* Expected visible result: compare raw, colloquial-clean, and formal outputs in preview.

## TODO 148 — Add Persian spelling correction
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn local model inference and constrained rewriting, then implement conservative correction with an edit-distance budget and highlighted diffs; never auto-apply low-confidence changes.
* Expected visible result: run typo fixtures and verify every changed token is shown.

## TODO 149 — Add grammar correction
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn local instruction models and deterministic output constraints, then send only text to a local model, require a structured response, and allow Off, Suggest, or Auto for high-confidence edits.
* Expected visible result: disconnect networking, correct a Persian paragraph, and inspect the diff.

## TODO 150 — Add formal tone
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn controlled local rewriting, then rewrite into professional Persian while preserving names, numbers, links, and facts; show the original beside the result.
* Expected visible result: run preservation tests for entities and numbers.

## TODO 151 — Add casual tone
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn style transformation with semantic preservation, then rewrite into natural conversational Persian without adding claims.
* Expected visible result: compare semantic checksum tests and manually inspect fixtures.

## TODO 152 — Add concise tone
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn compression with protected facts, then shorten dictation while protecting named entities, dates, amounts, and negation.
* Expected visible result: run protected-token tests and verify all protected items remain.

## TODO 153 — Add expansion mode
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn structured elaboration without cloud transfer, then expand short notes locally using a user-selected template and clearly label generated text.
* Expected visible result: dictate three bullets and verify an expanded draft is produced offline.

## TODO 154 — Add summarisation mode
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn local summarisation constraints, then summarise long dictation locally and retain a link to the original session.
* Expected visible result: record a five-minute fixture and verify summary plus original are both available.

## TODO 155 — Add translation mode for Persian
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn local multilingual generation and language preservation, then translate between Persian and selected languages using installed local models; keep source text and model metadata.
* Expected visible result: disable network access and translate a fixture successfully.

## TODO 156 — Add profanity controls
* First go to [https://github.com/roshan-research/hazm](https://github.com/roshan-research/hazm) and learn configurable lexical filtering, then provide Off, Mask, Replace, and Warn modes with user-editable lists; default to Off.
* Expected visible result: dictate a test term and verify all four policies.

## TODO 157 — Add medical vocabulary pack
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn domain mismatch in ASR evaluation, then ship only permissively licensed vocabulary metadata and let users add private terms locally.
* Expected visible result: enable the pack and verify terms appear in hotword/post-correction tests.

## TODO 158 — Add legal vocabulary pack
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn domain-specific terms and critical-keyword scoring, then create a Persian legal terms pack with exact-match regression tests.
* Expected visible result: run the legal keyword suite and inspect accuracy.

## TODO 159 — Add technical vocabulary pack
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn technical-domain vocabulary preservation, then include common Persian/English software terms, abbreviations, and product-name casing rules.
* Expected visible result: dictate a technical fixture and verify casing and mixed-script output.

## TODO 160 — Add custom dictionary
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn local structured storage and CRUD, then let users add phrase, spoken variants, output, language, case policy, and app scope.
* Expected visible result: add an entry, restart, and verify it still applies.

## TODO 161 — Add dictionary import and export
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn safe file selection and user-owned backups, then support versioned JSON and CSV with validation, duplicate preview, and dry-run import.
* Expected visible result: export, delete an entry, re-import, and verify exact restoration.

## TODO 162 — Add snippet expansion
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn keyed local templates, then map spoken triggers to text snippets; support placeholders such as date, clipboard, and cursor position only after explicit enablement.
* Expected visible result: say a trigger and verify the expansion appears in preview.

## TODO 163 — Add snippet collision handling
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn deterministic matching and ambiguity UI, then rank exact, app-specific, and longest-match snippets; prompt when two remain tied.
* Expected visible result: create a collision and verify no silent arbitrary choice occurs.

## TODO 164 — Add Persian emoji commands
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn small command grammars and symbol mapping, then support common Persian emoji names, aliases, and skin-tone choices.
* Expected visible result: dictate ten emoji commands and verify the expected Unicode sequences.

## TODO 165 — Add Persian formatting commands
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn voice command parsing, then support new line, new paragraph, bullet, numbered list, heading, bold, italic, quote, undo command, and literal mode.
* Expected visible result: dictate a formatted note in the built-in editor and inspect the structure.

## TODO 166 — Add literal dictation mode
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn escaping command words, then provide a temporary mode where punctuation and formatting phrases are typed as spoken.
* Expected visible result: enable Literal and say `ویرگول`; verify the word, not the symbol, appears.

## TODO 167 — Add number-sequence mode
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn digit-by-digit inverse text normalisation, then capture IDs, card fragments, postal codes, and serials without grouping them as ordinary numbers.
* Expected visible result: dictate a long digit sequence and compare exact digits.

## TODO 168 — Add math mode
* First go to [https://arxiv.org/abs/2111.03470](https://arxiv.org/abs/2111.03470) and learn spoken mathematical notation, then support basic operators, fractions, powers, roots, parentheses, Greek letter names, and LaTeX output as an optional profile.
* Expected visible result: dictate a small equation and render the resulting LaTeX locally.

## TODO 169 — Add code mode
* First go to [https://alphacephei.com/vosk/](https://alphacephei.com/vosk/) and learn restricted commands and syntax preservation, then preserve case-sensitive identifiers, indentation, punctuation, and code keywords; start with Python and JavaScript profiles.
* Expected visible result: dictate a short function in the built-in editor and run its formatter/parser.

## TODO 170 — Add mixed-direction preview
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn Unicode bidirectional text behaviour, then render Persian prose with embedded code, URLs, numbers, and English terms using bidi isolation.
* Expected visible result: open the mixed-script fixture page and verify punctuation and caret movement remain sane.

## TODO 171 — Build a platform text-insertion trait
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn cross-platform input simulation and platform limitations, then define paste_text, type_text, key_combo, focused_app, focused_window, and capability methods with native adapters.
* Expected visible result: run unit tests using a fake platform adapter.

## TODO 172 — Implement clipboard-first insertion
* First go to [https://github.com/1Password/arboard](https://github.com/1Password/arboard) and learn cross-platform clipboard text handling, then save current text clipboard content, write transcript, paste, then restore when safe.
* Expected visible result: dictate into a text editor and verify text appears while the prior clipboard returns.

## TODO 173 — Add clipboard restore delay tuning
* First go to [https://github.com/1Password/arboard](https://github.com/1Password/arboard) and learn clipboard ownership timing across applications, then use app-specific or measured restore delays and retry when the target reads clipboard slowly.
* Expected visible result: test browsers, office apps, terminals, and remote desktop clients.

## TODO 174 — Implement Windows input fallback
* First go to [https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) and learn SendInput behaviour and integrity-level restrictions, then use native Unicode input or paste shortcuts when clipboard insertion fails; show a clear limitation for elevated target apps.
* Expected visible result: test a normal editor and an elevated editor; verify the limitation is reported.

## TODO 175 — Implement macOS input adapter
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn macOS accessibility permission requirements, then request Accessibility only when global insertion is first used and provide a permission-status checker.
* Expected visible result: revoke permission and verify the app detects and explains the failure.

## TODO 176 — Implement Linux X11 adapter
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn X11 input simulation, then support clipboard paste and key simulation under X11.
* Expected visible result: run the platform integration test in an X11 session.

## TODO 177 — Implement Linux Wayland adapters
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn Wayland virtual keyboard, portal, libei, and compositor fragmentation, then detect supported protocols; prefer secure compositor-approved methods; show copy-only fallback when unavailable.
* Expected visible result: test GNOME and KDE Wayland and record the actual capability result.

## TODO 178 — Add copy-only fallback
* First go to [https://github.com/1Password/arboard](https://github.com/1Password/arboard) and learn graceful degradation, then when paste cannot be performed, copy the text and show a one-action instruction without losing the transcript.
* Expected visible result: force insertion failure and verify the transcript is on the clipboard.

## TODO 179 — Detect the focused application
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn platform window metadata and privacy boundaries, then capture only process/app identity needed for profile selection, never window text or document content.
* Expected visible result: open Diagnostics and verify only app metadata is shown.

## TODO 180 — Preserve target focus
* First go to [https://v2.tauri.app/concept/architecture/](https://v2.tauri.app/concept/architecture/) and learn non-activating overlays and focus-safe workflows, then avoid focusing the main window during hotkey dictation; restore focus if a system permission prompt interrupts.
* Expected visible result: dictate into three apps and verify the caret remains in the original field.

## TODO 181 — Add preview-before-paste mode
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn editable controlled text input and keyboard flow, then show partial and final text in a compact editor with Paste, Copy, Retry, and Discard.
* Expected visible result: enable preview mode and complete an entire dictation without touching the mouse.

## TODO 182 — Add direct-paste mode
* First go to [https://github.com/1Password/arboard](https://github.com/1Password/arboard) and learn low-friction automatic insertion, then paste automatically after finalisation when confidence and endpoint conditions pass.
* Expected visible result: dictate a short phrase and measure final-text-to-paste latency.

## TODO 183 — Add streaming preview mode
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn partial result rendering in an overlay, then show stable partial text without typing unstable partials into the target app.
* Expected visible result: speak for ten seconds and verify the target receives only the final result.

## TODO 184 — Add live typing experimental mode
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn incremental insertion and correction complexity, then type stable prefixes incrementally and correct only the unstable suffix; keep this disabled by default.
* Expected visible result: use a controlled editor fixture and verify final text exactly matches the ASR final.

## TODO 185 — Add app-specific hotkeys
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn context-sensitive shortcut resolution, then allow different shortcuts or disabled dictation per application.
* Expected visible result: configure two apps and verify each responds only to its assigned shortcut.

## TODO 186 — Add application profiles
* First go to [https://v2.tauri.app/plugin/store/](https://v2.tauri.app/plugin/store/) and learn configuration inheritance, then store engine, language, tone, punctuation, insertion, and shortcut settings per app with global fallback.
* Expected visible result: switch between configured apps and inspect the active profile badge.

## TODO 187 — Add voice cursor commands
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn safe navigation key simulation, then support move left/right/up/down, word left/right, line start/end, and document start/end in command mode.
* Expected visible result: run cursor commands in the built-in editor and verify exact caret positions.

## TODO 188 — Add voice selection commands
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn keyboard-based text selection, then support select word, line, sentence where feasible, all, and extend selection by direction.
* Expected visible result: run commands in the test editor and compare selected ranges.

## TODO 189 — Add delete commands
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn destructive command confirmation, then support delete previous word/line/selection; require confirmation for large deletions outside the built-in editor.
* Expected visible result: issue a large delete command and verify confirmation appears.

## TODO 190 — Add voice undo and redo
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn application-standard keyboard commands, then map spoken undo/redo to platform shortcuts only in explicit command mode.
* Expected visible result: edit text and verify multiple undo/redo operations.

## TODO 191 — Add voice copy, cut, and paste
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn clipboard command semantics, then implement explicit clipboard commands without reading clipboard content into history.
* Expected visible result: run commands in the built-in editor and verify clipboard behaviour.

## TODO 192 — Add voice app actions
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn command routing and explicit allow-lists, then create a small allow-listed action registry for open settings, start recorder, pause, resume, export, and model switch.
* Expected visible result: say each action in command mode and verify only registered actions run.

## TODO 193 — Add remote-desktop mode
* First go to [https://github.com/1Password/arboard](https://github.com/1Password/arboard) and learn clipboard and key timing under remote sessions, then use slower paste timing, disable focus assumptions, and provide copy-only fallback.
* Expected visible result: test through one supported remote-desktop environment and record results.

## TODO 194 — Add secure-field detection policy
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn minimising accidental entry into password fields, then where platform APIs reliably expose password-field status, block dictation; otherwise provide a global pause and warning rather than pretending detection is universal.
* Expected visible result: test the built-in secure-field fixture and verify dictation is blocked.

## TODO 195 — Add a panic privacy shortcut
* First go to [https://v2.tauri.app/plugin/global-shortcut/](https://v2.tauri.app/plugin/global-shortcut/) and learn immediate microphone and processing shutdown, then register a user-chosen shortcut that stops capture, unloads wake word, hides overlays, and clears volatile buffers.
* Expected visible result: activate dictation, press panic, and verify audio processing counters stop.

## TODO 196 — Build first-run onboarding
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn progressive disclosure and accessible step flows, then guide users through privacy, microphone, hotkey, Persian model, paste permission, and a test dictation; allow skipping optional steps.
* Expected visible result: complete onboarding with keyboard only and see a successful pasted phrase.

## TODO 197 — Show a local-only privacy proof screen
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn clear data-flow disclosure, then display each component, whether it uses network, where data is stored, and how to delete it.
* Expected visible result: open Privacy and verify every enabled component reports `Local`.

## TODO 198 — Add a network lock setting
* First go to [https://v2.tauri.app/security/](https://v2.tauri.app/security/) and learn capability minimisation and explicit network boundaries, then provide an app-level offline lock that disables model downloads, update checks, and sync plugins after setup.
* Expected visible result: enable the lock and verify network-dependent buttons become unavailable.

## TODO 199 — Create the main one-button interface
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn state-driven primary actions, then make Start/Stop the dominant action while moving advanced controls into secondary surfaces.
* Expected visible result: launch the app and verify dictation is possible without opening Settings.

## TODO 200 — Create an advanced mode
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn progressive disclosure for expert controls, then hide engine thresholds, thread counts, VAD parameters, and developer tools until Advanced mode is enabled.
* Expected visible result: toggle Advanced and verify expert controls appear without changing current values.

## TODO 201 — Add tray state icons
* First go to [https://v2.tauri.app/learn/system-tray/](https://v2.tauri.app/learn/system-tray/) and learn dynamic tray icons and accessible menu labels, then use distinct idle, listening, processing, paused, wake-word, and error states.
* Expected visible result: cycle through mock states and verify icon plus menu text changes.

## TODO 202 — Add feedback sounds
* First go to [https://github.com/OHF-Voice/piper1-gpl](https://github.com/OHF-Voice/piper1-gpl) and learn short local audio feedback and user control, then ship optional start, stop, success, error, and cancel sounds with independent volume and a silent mode.
* Expected visible result: toggle each sound and verify no sound plays when silent mode is active.

## TODO 203 — Add haptic-compatible event hooks
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn extensible event contracts, then emit local events that a future mobile companion or accessibility plugin can translate into haptics.
* Expected visible result: run the event inspector and verify documented payloads.

## TODO 204 — Create the transcript preview editor
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn RTL editing and mixed-direction content, then support Persian RTL, inline English, keyboard shortcuts, diff highlights, confidence marks, and paste actions.
* Expected visible result: load mixed-script fixtures and edit them without caret jumps.

## TODO 205 — Add confidence highlighting
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn non-colour-only uncertainty presentation, then mark uncertain spans with underline plus accessible labels; allow hiding all confidence UI.
* Expected visible result: use a low-confidence fixture and inspect screen-reader output.

## TODO 206 — Add alternatives popover
* First go to [https://www.w3.org/WAI/ARIA/apg/](https://www.w3.org/WAI/ARIA/apg/) and learn accessible listbox and selection patterns, then show N-best alternatives in a keyboard-navigable popover anchored to uncertain text.
* Expected visible result: open alternatives, choose one with arrows and Enter, and verify replacement.

## TODO 207 — Add a recent-dictations panel
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn local CRUD and pagination, then show time, app, mode, language, engine, and a short preview; keep audio absent unless explicitly saved.
* Expected visible result: create 100 entries and verify paginated loading.

## TODO 208 — Add dictation search
* First go to [https://sqlite.org/fts5.html](https://sqlite.org/fts5.html) and learn local full-text search, then index normalised text, tags, app, and optional notes using SQLite FTS5.
* Expected visible result: search a Persian phrase and verify matching highlights.

## TODO 209 — Add history retention controls
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn scheduled deletion and storage policies, then offer disabled history, session-only, 1 day, 7 days, 30 days, and forever; default conservatively.
* Expected visible result: set one-day retention, inject old fixtures, and run cleanup.

## TODO 210 — Add delete-one and delete-all
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn transactional deletion, then delete transcript, derived text, optional audio, indexes, and metadata atomically.
* Expected visible result: delete an entry and verify no database or file reference remains.

## TODO 211 — Add private-session mode
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn ephemeral processing and volatile state, then disable history, logs containing text, clipboard restoration cache persistence, and feedback capture for the session.
* Expected visible result: enable private mode, dictate, restart, and verify no entry exists.

## TODO 212 — Create the SQLite schema
* First go to [https://github.com/rusqlite/rusqlite](https://github.com/rusqlite/rusqlite) and learn SQLite access from Rust and schema design, then add migrations for settings, profiles, models, dictionaries, snippets, sessions, transcripts, words, and audit-safe diagnostics.
* Expected visible result: run migrations on a new database and inspect tables.

## TODO 213 — Enable WAL and safe pragmas
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn WAL, foreign keys, busy timeout, and integrity checks, then configure WAL for small local transactions, enable foreign keys, and run periodic integrity checks.
* Expected visible result: run `sqlite3 app.db 'PRAGMA journal_mode; PRAGMA foreign_keys; PRAGMA integrity_check;'`.

## TODO 214 — Encrypt sensitive secrets with OS keyring
* First go to [https://github.com/open-source-cooperative/keyring-rs](https://github.com/open-source-cooperative/keyring-rs) and learn native secure stores across desktop platforms, then store sync credentials, signing-independent user secrets, and encryption keys in the OS credential store, not SQLite.
* Expected visible result: run keyring integration tests on each OS.

## TODO 215 — Add settings export
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn user-selected local file exports, then export non-secret settings, profiles, dictionary, snippets, and UI preferences to versioned JSON.
* Expected visible result: export, reset the app, import, and compare settings.

## TODO 216 — Add settings import preview
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn safe schema validation and conflict resolution, then validate version, show changes, exclude secrets, and let users choose replace or merge.
* Expected visible result: import a conflicting fixture and verify the preview lists every change.

## TODO 217 — Export plain text transcripts
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn safe local file writes, then export selected sessions as UTF-8 `.txt` with correct Persian text and line endings.
* Expected visible result: open the file in editors on all three OSes.

## TODO 218 — Export Markdown transcripts
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn structured text export, then export headings, timestamps, speakers, and metadata according to user-selected options.
* Expected visible result: render the Markdown and verify RTL text remains readable.

## TODO 219 — Export JSON transcripts
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn machine-readable versioned schemas, then include raw, normalised, final, timestamps, confidence, engine metadata, and transformations.
* Expected visible result: validate the export against a committed JSON Schema.

## TODO 220 — Export SRT and VTT
* First go to [https://ffmpeg.org/documentation.html](https://ffmpeg.org/documentation.html) and learn subtitle timestamps and formatting, then convert timestamped sessions into SRT and WebVTT with segment-length controls.
* Expected visible result: open both files in a media player with a fixture recording.

## TODO 221 — Add timestamp display controls
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn timecode formatting, then support elapsed, wall clock, hidden, segment-only, and word-level views where available.
* Expected visible result: switch modes and verify exports follow the selected option.

## TODO 222 — Add speaker diarisation interface
* First go to [https://github.com/k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and learn offline speaker diarisation capabilities and model dependencies, then define diarisation as an optional post-process for recordings, not a promise for live one-person dictation.
* Expected visible result: run a two-speaker fixture and display speaker labels when the engine supports it.

## TODO 223 — Add manual speaker correction
* First go to [https://react.dev/learn/typescript](https://react.dev/learn/typescript) and learn editable structured transcript labels, then allow merge, split, rename, and recolour speaker tracks without altering raw timing.
* Expected visible result: correct a diarisation fixture and export JSON.

## TODO 224 — Add screen-reader labels
* First go to [https://www.w3.org/WAI/ARIA/apg/](https://www.w3.org/WAI/ARIA/apg/) and learn accessible names, descriptions, live regions, and status messages, then label every control and announce listening/processing/final/error states without repeating partial text excessively.
* Expected visible result: test with NVDA, VoiceOver, and Orca.

## TODO 225 — Add complete keyboard navigation
* First go to [https://www.w3.org/WAI/ARIA/apg/](https://www.w3.org/WAI/ARIA/apg/) and learn focus order, roving tabindex, dialogs, and escape behaviour, then make every flow usable without a mouse and add visible focus rings.
* Expected visible result: complete onboarding, settings, model install, dictation, edit, and export using keyboard only.

## TODO 226 — Add reduced-motion support
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn respecting motion preferences, then disable waveform animation, overlay movement, and celebratory transitions when reduced motion is requested.
* Expected visible result: enable OS reduced motion and verify animations stop.

## TODO 227 — Add colour-blind-safe diagnostics
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn redundant visual encodings, then use labels, shapes, and patterns in graphs rather than relying on green/red.
* Expected visible result: view diagnostics in grayscale and identify every state.

## TODO 228 — Add in-app help search
* First go to [https://sqlite.org/fts5.html](https://sqlite.org/fts5.html) and learn local searchable documentation, then bundle concise help pages in Persian and English and index them locally.
* Expected visible result: search `مجوز میکروفن` and open the correct recovery guide.

## TODO 229 — Add issue-report bundle
* First go to [https://tokio.rs/tokio/topics/tracing](https://tokio.rs/tokio/topics/tracing) and learn structured logs and reproducible diagnostics, then generate a user-reviewed ZIP containing versions, settings summary, redacted logs, and benchmark results; exclude audio and transcripts by default.
* Expected visible result: create a bundle and inspect every file before sharing.

## TODO 230 — Integrate Persian Piper TTS
* First go to [https://github.com/OHF-Voice/piper1-gpl](https://github.com/OHF-Voice/piper1-gpl) and learn local neural text-to-speech inference and voice models, then add Piper-compatible Persian voices when their licences permit redistribution; otherwise let users install them manually.
* Expected visible result: use Read Back on a Persian sentence with networking disabled.

## TODO 231 — Add Coqui TTS fallback
* First go to [https://github.com/coqui-ai/TTS](https://github.com/coqui-ai/TTS) and learn local TTS model loading and inference, then support Coqui-based Persian voices as an optional sidecar backend.
* Expected visible result: select a Coqui voice and synthesise a local test sentence.

## TODO 232 — Add voice read-back
* First go to [https://github.com/OHF-Voice/piper1-gpl](https://github.com/OHF-Voice/piper1-gpl) and learn TTS playback controls, then read final text before paste, after paste, or on demand; default to Off.
* Expected visible result: enable before-paste read-back and confirm Paste waits for approval.

## TODO 233 — Add selectable TTS voices
* First go to [https://github.com/OHF-Voice/piper1-gpl](https://github.com/OHF-Voice/piper1-gpl) and learn voice metadata and model management, then show language, speaker, licence, size, sample rate, and demo text for each installed voice.
* Expected visible result: switch voices and replay the same fixture.

## TODO 234 — Add TTS speed and volume
* First go to [https://github.com/OHF-Voice/piper1-gpl](https://github.com/OHF-Voice/piper1-gpl) and learn safe audio post-processing controls, then support bounded speaking rate and volume with Reset defaults.
* Expected visible result: change both and verify no clipping in diagnostics.

## TODO 235 — Add local LLM runtime
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn local GGUF model loading, context limits, and hardware acceleration, then integrate llama.cpp behind a text-processing service with strict timeouts and cancellation.
* Expected visible result: load a small model and run a structured local rewrite offline.

## TODO 236 — Add constrained JSON output for rewriting
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn grammar-constrained decoding, then require `{text, changes, protected_tokens, warnings}` and reject malformed output.
* Expected visible result: run malformed-model fixtures and verify the original text remains safe.

## TODO 237 — Add protected-token enforcement
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn post-generation validation, then protect names, numbers, URLs, emails, code spans, negations, and user dictionary entries across rewrites.
* Expected visible result: run the preservation suite and require 100% protected-token retention.

## TODO 238 — Add AI processing timeout fallback
* First go to [https://github.com/ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) and learn latency budgets and graceful degradation, then skip optional rewriting when it exceeds the user’s latency budget and offer the raw cleaned transcript immediately.
* Expected visible result: force a slow model and verify paste still completes with a warning.

## TODO 239 — Add model download manager
* First go to [https://huggingface.co/docs/huggingface_hub/index](https://huggingface.co/docs/huggingface_hub/index) and learn local model acquisition, cache paths, and resumable downloads, then download only after user action; show source, licence, size, checksum, progress, pause, resume, and cancel.
* Expected visible result: start a model download, pause, restart the app, and resume.

## TODO 240 — Verify model checksums
* First go to [https://docs.rs/sha2/latest/sha2/](https://docs.rs/sha2/latest/sha2/) and learn SHA-256 integrity verification, then store expected checksums in signed model manifests and reject mismatches before loading.
* Expected visible result: alter a downloaded byte and verify installation fails.

## TODO 241 — Add model disk-space checks
* First go to [https://v2.tauri.app/plugin/file-system/](https://v2.tauri.app/plugin/file-system/) and learn filesystem metadata and scoped access, then calculate download plus unpacking space and keep a safety margin.
* Expected visible result: simulate low disk space and verify download cannot start.

## TODO 242 — Add model uninstall
* First go to [https://v2.tauri.app/plugin/file-system/](https://v2.tauri.app/plugin/file-system/) and learn safe deletion and reference tracking, then prevent deletion of the active model, remove cached files, and update the registry atomically.
* Expected visible result: uninstall an inactive model and verify disk space is reclaimed.

## TODO 243 — Add model update notifications
* First go to [https://v2.tauri.app/plugin/updater/](https://v2.tauri.app/plugin/updater/) and learn separating app updates from model updates, then check manifests only when networking is allowed; show changelog, licence changes, and benchmark status before update.
* Expected visible result: publish a test manifest and verify the notification.

## TODO 244 — Add model rollback
* First go to [https://v2.tauri.app/plugin/file-system/](https://v2.tauri.app/plugin/file-system/) and learn versioned asset management, then keep one previous version until the new model passes a smoke test.
* Expected visible result: install a deliberately failing model and verify automatic rollback.

## TODO 245 — Add automatic model recommendation
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn hardware-aware choices based on measured data, then recommend a Persian Fast, Balanced, and Accurate setup using local benchmark results, not marketing labels.
* Expected visible result: run on two hardware profiles and verify recommendations differ.

## TODO 246 — Add CPU thread controls
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn threading and contention, then offer Auto and bounded manual thread counts; avoid starving the UI and audio callback.
* Expected visible result: change threads during benchmark and verify audio health remains clean.

## TODO 247 — Add GPU backend controls
* First go to [https://onnxruntime.ai/docs/execution-providers/](https://onnxruntime.ai/docs/execution-providers/) and learn ONNX Runtime execution providers, then detect and expose supported providers such as CUDA, DirectML, CoreML, or CPU only where actually compiled.
* Expected visible result: open Diagnostics and run a one-utterance provider smoke test.

## TODO 248 — Add quantised model support
* First go to [https://github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) and learn model quantisation size/latency trade-offs, then support validated quantised variants and label accuracy changes as measured, not assumed.
* Expected visible result: compare two variants on the local benchmark corpus.

## TODO 249 — Add model warm-up
* First go to [https://onnxruntime.ai/docs/](https://onnxruntime.ai/docs/) and learn initial inference costs and session reuse, then warm the selected ASR/VAD/NLP models after explicit startup or first use without opening the microphone.
* Expected visible result: measure first-utterance latency before and after warm-up.

## TODO 250 — Add memory-pressure handling
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn bounded caches and resource release, then monitor model allocations, unload optional LLM/TTS models under pressure, and keep core dictation available.
* Expected visible result: run the memory stress test and verify the app degrades gracefully.

## TODO 251 — Add plugin manifest format
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn versioned contracts and capability declarations, then define plugin ID, version, permissions, commands, events, assets, licence, and compatibility range.
* Expected visible result: validate sample manifests with a JSON Schema.

## TODO 252 — Add out-of-process plugin runner
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn JSON-RPC request/response and process supervision, then run third-party plugins out of process with explicit timeouts and no inherited secrets.
* Expected visible result: crash a sample plugin and verify the app survives.

## TODO 253 — Add plugin permission prompts
* First go to [https://v2.tauri.app/security/](https://v2.tauri.app/security/) and learn least-privilege capability grants, then prompt separately for transcript access, audio access, network, filesystem, input control, and history.
* Expected visible result: install a sample plugin and deny one permission; verify the plugin receives a structured error.

## TODO 254 — Add WASI plugin experiment
* First go to [https://docs.wasmtime.dev/](https://docs.wasmtime.dev/) and learn sandboxed WebAssembly components, then prototype text-only transforms in Wasmtime with no network or filesystem by default.
* Expected visible result: run an uppercase sample plugin and inspect its denied capabilities.

## TODO 255 — Publish the developer API
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn stable API versioning and error contracts, then document local commands for start, stop, status, transcribe-file, transform-text, and list-models.
* Expected visible result: run API conformance tests against the documentation examples.

## TODO 256 — Build the CLI
* First go to [https://docs.rs/clap/latest/clap/](https://docs.rs/clap/latest/clap/) and learn typed command-line parsers and subcommands, then create `voice-typing status`, `record`, `transcribe`, `models`, `history`, `doctor`, and `benchmark`.
* Expected visible result: run `voice-typing --help` and execute every subcommand smoke test.

## TODO 257 — Add a local-only HTTP API option
* First go to [https://v2.tauri.app/security/](https://v2.tauri.app/security/) and learn loopback services and authentication, then offer an expert-mode loopback API bound to `127.0.0.1` with a random key stored in OS keyring; default Off.
* Expected visible result: enable it and verify remote hosts cannot connect.

## TODO 258 — Create the mobile companion protocol
* First go to [https://www.jsonrpc.org/specification](https://www.jsonrpc.org/specification) and learn device pairing and least-data exchange, then design but do not enable a companion protocol for hotkey, status, and optional text transfer with explicit pairing.
* Expected visible result: run protocol tests using two local mock peers.

## TODO 259 — Add no-telemetry enforcement tests
* First go to [https://www.eff.org/issues/privacy](https://www.eff.org/issues/privacy) and learn verifying absence of unintended network traffic, then run the app through dictation, history, models already installed, TTS, and local rewriting while blocking the network; fail tests on unexpected sockets.
* Expected visible result: execute `pnpm test:offline` and inspect the captured connection report.

## TODO 260 — Redact logs
* First go to [https://tokio.rs/tokio/topics/tracing](https://tokio.rs/tokio/topics/tracing) and learn structured field-level redaction, then ban raw audio, transcripts, clipboard content, paths with usernames, and secrets from normal logs.
* Expected visible result: run redaction fixtures and search the output for seeded sensitive strings.

## TODO 261 — Add rotating local logs
* First go to [https://docs.rs/tracing-appender/latest/tracing_appender/](https://docs.rs/tracing-appender/latest/tracing_appender/) and learn non-blocking file appenders and rotation, then keep small bounded logs with user-controlled retention and a Clear button.
* Expected visible result: generate many logs and verify total size stays below the configured cap.

## TODO 262 — Add crash-safe transcript recovery
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn transactions and write-ahead recovery, then checkpoint active long sessions in small text/timing chunks without storing audio unless enabled.
* Expected visible result: terminate the app during a session and verify recoverable text appears on restart.

## TODO 263 — Add database backup and restore
* First go to [https://sqlite.org/docs.html](https://sqlite.org/docs.html) and learn online backups and integrity verification, then create encrypted or user-controlled local backups with schema/version metadata.
* Expected visible result: backup, corrupt the working database, restore, and run integrity check.

## TODO 264 — Add full data deletion
* First go to [https://v2.tauri.app/plugin/file-system/](https://v2.tauri.app/plugin/file-system/) and learn enumerating application data locations, then provide one action that removes history, settings, models optionally, logs, caches, keyring entries, and auto-start registration.
* Expected visible result: run in a test profile and verify the data-directory inventory is empty.

## TODO 265 — Add unit tests for every text transform
* First go to [https://proptest-rs.github.io/proptest/intro.html](https://proptest-rs.github.io/proptest/intro.html) and learn property-based and golden testing, then test idempotence, protected-token preservation, Unicode validity, and raw-text immutability.
* Expected visible result: run `cargo test -p nlp` and get zero failures.

## TODO 266 — Add audio pipeline benchmarks
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn microbenchmarks with stable fixtures, then benchmark resampling, VAD, denoise, buffering, and encoding independently.
* Expected visible result: run `cargo bench -p audio` and save a baseline.

## TODO 267 — Add end-to-end latency benchmarks
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn measuring pipeline stages rather than one total, then timestamp hotkey, first audio, first speech, first partial, final ASR, final transform, clipboard write, and paste.
* Expected visible result: run `pnpm bench:e2e` and generate percentile charts.

## TODO 268 — Add cross-platform UI tests
* First go to [https://v2.tauri.app/develop/tests/](https://v2.tauri.app/develop/tests/) and learn Tauri frontend and WebDriver test strategy, then test onboarding, settings, model manager, preview, history, and export on supported CI platforms.
* Expected visible result: push a PR and see UI smoke tests pass.

## TODO 269 — Add platform insertion integration tests
* First go to [https://github.com/enigo-rs/enigo](https://github.com/enigo-rs/enigo) and learn real OS input simulation validation, then create small target apps for plain text, rich text, terminal, password, and mixed RTL fields.
* Expected visible result: run each platform test suite and produce a compatibility report.

## TODO 270 — Add 20-minute soak tests
* First go to [https://github.com/RustAudio/cpal](https://github.com/RustAudio/cpal) and learn long-running resource and stability validation, then run continuous capture with alternating speech/silence while measuring memory, handles, threads, and dropped frames.
* Expected visible result: execute `pnpm test:soak` and verify thresholds pass.

## TODO 271 — Add battery benchmarks
* First go to [https://bheisler.github.io/criterion.rs/book/](https://bheisler.github.io/criterion.rs/book/) and learn energy-aware performance comparison, then measure idle tray, wake-word, active dictation, and local LLM modes on laptops.
* Expected visible result: generate a battery report with recommended low-power defaults.

## TODO 272 — Add accessibility test checklist
* First go to [https://www.w3.org/WAI/WCAG22/quickref/](https://www.w3.org/WAI/WCAG22/quickref/) and learn WCAG 2.2 success criteria relevant to desktop webviews, then test keyboard, screen reader, focus, contrast, scaling, reduced motion, and error recovery for every release candidate.
* Expected visible result: complete `docs/A11Y_RELEASE_CHECKLIST.md` with no critical failures.

## TODO 273 — Add Persian human evaluation
* First go to [https://arxiv.org/abs/2505.21230](https://arxiv.org/abs/2505.21230) and learn human review beyond aggregate error rates, then have diverse consenting reviewers score correctness, punctuation, naturalness, latency, and edit effort across scenarios.
* Expected visible result: produce an anonymised evaluation report with confidence intervals.

## TODO 274 — Add release signing for Windows
* First go to [https://learn.microsoft.com/en-us/windows/msix/](https://learn.microsoft.com/en-us/windows/msix/) and learn Windows packaging and signing concepts, then produce signed installers where project resources permit; publish checksums even for unsigned nightly builds.
* Expected visible result: install a release on a clean Windows VM and verify publisher/checksum information.

## TODO 275 — Add macOS signing and notarisation
* First go to [https://developer.apple.com/documentation/security/notarizing_macos_software_before_distribution](https://developer.apple.com/documentation/security/notarizing_macos_software_before_distribution) and learn Apple code signing and notarisation workflow, then sign, notarise, staple, and test both Intel and Apple Silicon packages where supported.
* Expected visible result: run Gatekeeper assessment on a clean macOS machine.

## TODO 276 — Add Linux packages
* First go to [https://docs.appimage.org/](https://docs.appimage.org/) and learn portable Linux app packaging, then publish AppImage plus one distro-friendly package; document X11/Wayland capabilities separately.
* Expected visible result: run the package on clean supported distributions.

## TODO 277 — Add Flatpak sandbox profile
* First go to [https://docs.flatpak.org/en/latest/](https://docs.flatpak.org/en/latest/) and learn desktop portals and sandbox permissions, then prototype a Flatpak build with microphone, notifications, and required input capabilities clearly declared.
* Expected visible result: run `flatpak run` and verify supported functions plus documented limitations.

## TODO 278 — Add reproducible release checks
* First go to [https://cyclonedx.org/docs/1.6/json/](https://cyclonedx.org/docs/1.6/json/) and learn software bills of materials and release provenance, then generate CycloneDX SBOMs, dependency licences, source commit, model manifests, and SHA-256 checksums per release.
* Expected visible result: download a release and verify its checksum and SBOM contents.

## TODO 279 — Add app updates
* First go to [https://v2.tauri.app/plugin/updater/](https://v2.tauri.app/plugin/updater/) and learn signed desktop update manifests, then implement opt-in update checks, manual install, rollback guidance, and offline installer downloads.
* Expected visible result: serve a test update and complete an update on all three OSes.

## TODO 280 — Add update channels
* First go to [https://v2.tauri.app/plugin/updater/](https://v2.tauri.app/plugin/updater/) and learn stable, beta, and nightly release separation, then let users choose Stable, Beta, or Nightly; never move users automatically to a less stable channel.
* Expected visible result: switch channels and verify the correct manifest is queried.

## TODO 281 — Publish security policy
* First go to [https://github.com/EmbarkStudios/cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and learn dependency advisories and responsible disclosure, then add supported versions, private reporting instructions, response process, and model-supply-chain scope.
* Expected visible result: open `SECURITY.md` and verify all sections exist.

## TODO 282 — Publish contribution guide
* First go to [https://doc.rust-lang.org/book/](https://doc.rust-lang.org/book/) and learn small reviewable contributions and local setup, then document setup, architecture, test commands, Persian data rules, licences, issue selection, and PR expectations.
* Expected visible result: follow the guide on a clean clone and reach a passing test run.

## TODO 283 — Create good-first-issue tasks
* First go to [https://www.conventionalcommits.org/en/v1.0.0/](https://www.conventionalcommits.org/en/v1.0.0/) and learn scoping beginner contributions, then publish small tasks for docs, fixtures, UI labels, vocabulary tests, platform compatibility, and accessibility.
* Expected visible result: verify at least ten open issues carry `good first issue` and acceptance criteria.

## TODO 284 — Add translation contribution workflow
* First go to [https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir](https://developer.mozilla.org/en-US/docs/Web/HTML/Global_attributes/dir) and learn RTL localisation and message catalogues, then store UI messages in versioned locale files with placeholder validation and screenshot review.
* Expected visible result: intentionally remove a key and verify CI fails.

## TODO 285 — Add feedback/report button
* First go to [https://v2.tauri.app/plugin/dialog/](https://v2.tauri.app/plugin/dialog/) and learn user-controlled diagnostics sharing, then open a local report form, attach only user-selected diagnostics, and copy/save the report rather than silently uploading.
* Expected visible result: create a report with networking disabled and inspect the generated content.

## TODO 286 — Create the 1.0 release gate
* First go to [https://semver.org/](https://semver.org/) and learn stable compatibility guarantees, then require performance, privacy, accessibility, Persian quality, platform, upgrade, and recovery thresholds before 1.0.
* Expected visible result: run `pnpm release:gate` and produce a signed checklist report.

---

## Definition of done for every TODO

A TODO is complete only when:

- the visible result works on its intended platform;
- an automated test or repeatable manual check exists;
- errors are user-visible and actionable;
- no transcript/audio is logged accidentally;
- the feature works with networking disabled unless it is explicitly a download/update/sync feature;
- Persian and mixed Persian-English fixtures are included where relevant;
- licences for every code dependency, model, dataset, and bundled voice are recorded.

## Recommended release slices

- **0.1 — Audio foundation:** microphone, recorder, ring buffer, resampling, diagnostics.
- **0.2 — Persian local dictation:** Silero VAD, Shenava/Vosk/whisper.cpp adapters, Persian normalisation, preview.
- **0.3 — System-wide typing:** tray, global hotkeys, push-to-talk, toggle, clipboard paste, platform permissions.
- **0.4 — Daily-driver UX:** profiles, history controls, dictionaries, snippets, punctuation, exports.
- **0.5 — Intelligence:** local grammar/tone, code mode, math mode, translation, TTS read-back.
- **0.6 — Hands-free:** wake word, commands, endpoint tuning, long sessions.
- **0.7 — Ecosystem:** CLI, API, plugins, self-hosted sync experiment.
- **1.0 — Stable:** release gate passes across Windows, macOS, X11 Linux, and documented Wayland configurations.
