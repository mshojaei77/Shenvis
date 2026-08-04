# Shenvis — Practical TODO

**Current stage:** working Windows developer alpha  
**Next target:** a reliable Persian daily-driver alpha (`0.2`)  
**Core loop already works:** microphone → VAD → Shenava ASR → Persian NLP → paste → history

> Keep this file limited to open, actionable work. Completed features belong in `docs/FEATURE_STATUS.md` and git history.

## P0 — Finish the 0.2 daily-driver alpha

### Product and repository cleanup

- [ ] Replace the stock Tauri `README.md` with:
  - product overview and screenshots
  - privacy/offline contract
  - supported platforms
  - install and development instructions
  - model licence warning
  - architecture and test commands
- [ ] Resolve the `Vox` folder / `shenvis` package-name mismatch:
  - rename the repository folder, or
  - document that `Vox` is only the local checkout name
- [ ] Decide whether `cargo-deny-0.20.2` and `cargo-deny.tar.gz` should remain vendored; remove them or document why they are required.

### Dictation reliability

- [ ] **#63 Audio hot-plug recovery:** recover from microphone disconnects, switch to the default device, and show an actionable warning without overwriting the saved preference.
- [ ] **#79 Endpoint presets:** add:
  - Detection: Conservative / Balanced / Sensitive
  - Pauses: Fast / Balanced / Patient
  Persist preset IDs and show resolved values in Diagnostics.
- [ ] Stabilise partial transcripts so only the uncertain suffix changes.
- [ ] Verify cancel, undo, push-to-talk, toggle mode, and direct paste in real applications.
- [ ] Add a visible fallback when insertion fails: keep the transcript and copy it to the clipboard.

### Persian quality

- [ ] **#290 Persian evaluation matrix:** create a licensed test set covering:
  - formal and colloquial Persian
  - regional accents
  - quiet and noisy rooms
  - age groups
  - Persian-English code-switching
- [ ] Report raw and normalised WER/CER for every evaluation group.
- [ ] Add critical-term scoring for names, numbers, dates, amounts, and negation.
- [ ] Benchmark Shenava Rizeh, Koochik, and Rizeh-Pizeh on the same corpus.
- [ ] Record p50/p95 first-partial and final-transcript latency on low-, mid-, and high-tier hardware.

### Models and history

- [ ] Polish the Models screen: download progress, pause/resume/cancel, verification errors, disk-space warnings, and uninstall.
- [ ] **#287 Local model import:** install a model archive from disk after manifest and checksum verification.
- [ ] Add searchable history with Persian highlighting and pagination.
- [ ] Add history retention options: Off, session-only, 1 day, 7 days, 30 days, forever.
- [ ] **#262 Crash recovery:** checkpoint active transcript text and recover it after an unexpected shutdown.

### 0.2 exit check

- [ ] Fresh Windows install can download and verify Rizeh without developer tools.
- [ ] Dictation works in Notepad, a browser, Word, Telegram Desktop, and VS Code.
- [ ] Settings and selected microphone survive a full tray-process restart.
- [ ] The app works with networking blocked after models are installed.
- [ ] No transcript, clipboard content, or audio appears in logs.
- [ ] Persian quality and latency reports are committed.

## P1 — 0.3 system integration

- [ ] **#38 Compact overlay:** non-focus-stealing listening/processing/result/error UI.
- [ ] **#39 Overlay positioning:** top, bottom, near-caret where supported, and custom position.
- [ ] **#40 Multi-monitor support:** active-window monitor selection and mixed-DPI handling.
- [ ] **#37 Auto-start:** disabled-by-default launch-at-login control.
- [ ] Add per-application profiles for model, language, hotkey, punctuation, and paste behaviour.
- [ ] **#291 Insertion conformance matrix:** test browsers, Office, terminals, Electron, Java/Swing, and remote desktop.
- [ ] **#292 Elevated-window limitation:** detect blocked Windows integrity-level insertion and explain it instead of silently failing.
- [ ] Implement and verify macOS insertion permissions and behaviour.
- [ ] Implement X11 insertion and document Wayland fallbacks and unsupported cases.

## P2 — 0.4 daily-use UX

- [ ] **#42 High-contrast mode.**
- [ ] **#43 Persistent UI scale from 80% to 200%.**
- [ ] Add persistent custom dictionaries and spoken variants.
- [ ] Add snippets with deterministic collision handling.
- [ ] Add TXT, Markdown, JSON, SRT, and VTT exports.
- [ ] **#263 Database backup and restore.**
- [ ] **#264 Full local-data deletion:** history, settings, logs, caches, keyring entries, and optional models.
- [ ] Complete keyboard-only navigation and screen-reader testing.

## P3 — Later, after Shenvis is a reliable dictation tool

### Audio and hands-free

- [ ] #59 RNNoise suppression
- [ ] #60 Echo cancellation
- [ ] #61 Automatic gain control
- [ ] #62 High-pass filtering
- [ ] #64 Sample-clock drift handling
- [ ] #67 Full recorder
- [ ] #68 Long-session chunking
- [ ] #70 Battery-friendly mode
- [ ] #78 Semantic turn detection
- [ ] #81–83 Wake-word engine and Persian wake word

### Intelligence and extensibility

- [ ] #230–232 Persian TTS and voice read-back
- [ ] #235–237 Local LLM rewriting with protected-token enforcement
- [ ] #244 Model rollback
- [ ] #245 Automatic model recommendation
- [ ] #247 GPU backend controls
- [ ] #248 Quantised models
- [ ] #251–254 Plugin system and WASI experiment
- [ ] #257 Local-only HTTP API

### Distribution

- [ ] #274 Windows signing
- [ ] #275 macOS signing and notarisation
- [ ] #276 Linux packages
- [ ] #279 App updates
- [ ] #280 Stable/Beta/Nightly channels
- [ ] #286 Final 1.0 release gate

## Required gates for changed code

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p shenvis-asr --features shenava
cargo test -p shenvis-audio --features silero
./node_modules/.bin/tsc --noEmit
./node_modules/.bin/vite build
```

Run feature-specific gates for optional backends. Do not rely on `--all-features` where native libraries such as Vosk are not installed.

## Definition of done

A task is done only when:

- the visible result works on the target platform;
- an automated test or repeatable manual check exists;
- errors are actionable;
- no transcript, clipboard content, or audio leaks into logs;
- it works offline unless networking is explicitly required;
- Persian and mixed Persian-English cases are covered where relevant;
- dependency and model licences are recorded.
