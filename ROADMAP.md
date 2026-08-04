# Shenvis Roadmap

Shenvis follows [Semantic Versioning](https://semver.org/). Each milestone has clear entry criteria (what must be true before work begins) and exit criteria (what must be true to declare the milestone complete).

---

## 0.1 — Audio Foundation

**Scope:** Core audio capture, playback, and basic WAV file I/O.

### Entry Criteria
- Tauri v2 project scaffolding compiles on Windows, macOS, and Linux.
- Rust workspace with `shenvis-audio` crate exists.
- CI matrix runs frontend and Rust checks on all three platforms.

### Exit Criteria
- Microphone capture works via platform-native APIs (CoreAudio/WASAPI/PulseAudio).
- WAV read/write round-trips without data loss.
- Basic waveform visualization renders in the React frontend.
- `cargo test --workspace` passes with ≥80% line coverage on `shenvis-audio`.

---

## 0.2 — Persian Dictation

**Scope:** Offline Persian speech-to-text using an open-weight ASR model.

### Entry Criteria
- Milestone 0.1 exit criteria met.
- ASR model selected with GPL-compatible licence.
- `shenvis-asr` crate integrated with ONNX Runtime.

### Exit Criteria
- Real-time Persian transcription with <500ms latency for 30s utterances.
- Word error rate ≤15% on a curated Persian test set.
- Transcription results display in the UI with confidence scores.
- Model files are bundled or downloadable at first launch.

---

## 0.3 — Global Paste

**Scope:** System-wide hotkey triggers transcription and pastes result into any focused application.

### Entry Criteria
- Milestone 0.2 exit criteria met.
- `shenvis-platform` crate handles global hotkeys and clipboard access.
- Accessibility permissions documented for each OS.

### Exit Criteria
- Configurable global hotkey works on Windows, macOS, and Linux.
- Transcribed text is pasted into the previously focused application within 1s.
- Hotkey conflicts are detected and reported to the user.
- Tray icon provides status feedback (idle/recording/processing).

---

## 0.4 — Model Manager

**Scope:** Download, update, switch, and verify ASR models from within the app.

### Entry Criteria
- Milestone 0.3 exit criteria met.
- Model registry API designed with licence metadata.
- Secure download with checksum verification implemented.

### Exit Criteria
- Users can browse available models with licence badges.
- Models download with progress indication and resume support.
- SHA-256 integrity check runs before model activation.
- Multiple models can be installed and switched without restart.
- Licence compatibility is enforced (incompatible models blocked).

---

## 0.5 — Accessibility

**Scope:** Full keyboard navigation, screen reader support, and high-contrast theme.

### Entry Criteria
- Milestone 0.4 exit criteria met.
- Accessibility audit completed against WCAG 2.1 AA.
- Screen reader testing environment configured (NVDA/VoiceOver/Orca).

### Exit Criteria
- All interactive elements reachable via keyboard Tab/Shift+Tab.
- Screen reader announces all UI states and transcription results.
- High-contrast theme passes WCAG AAA contrast ratios.
- Reduced-motion preference respected throughout the app.
- Accessibility test suite runs in CI.

---

## 1.0 — Stable Release

**Scope:** Production-ready release with documentation, packaging, and distribution.

### Entry Criteria
- All milestones 0.1–0.5 exit criteria met.
- No known P0 or P1 bugs.
- Security audit completed (`cargo deny check` and `pnpm audit` clean).

### Exit Criteria
- Signed installers published for Windows (.msi), macOS (.dmg), and Linux (.deb/.AppImage).
- User documentation covers installation, configuration, and troubleshooting.
- Contributor guide documents build setup, testing, and PR workflow.
- CHANGELOG.md follows Keep a Changelog format.
- Performance benchmarks meet targets defined in 0.2 exit criteria.
- At least two external users have validated the release candidate.
