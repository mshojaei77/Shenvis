# Shenvis Roadmap

**Version 1.0. Status: ratified (TODO 25).**

Semver discipline (TODO 25 learning): a milestone ships only when its **entry and
exit criteria** are met. Feature work is tracked by immutable `F-*` IDs
(`docs/FEATURES.md`); each release notes the F-IDs it adds. Within a milestone, TODOs
are implemented in numeric order; dependencies never jump ahead of their prerequisites.

A completed TODO is **deleted** from IDEA.md rather than annotated, so any TODO number
still cited here is by definition open. Retired work is referenced by its F-ID.

| Milestone | Entry criteria (start when) | Exit criteria (done when) | Primary F-IDs |
|---|---|---|---|
| **0.1 — Audio foundation** | Toolchain installed (TODO 11); Tauri scaffold builds (TODO 12); workspace crates exist (TODO 13) | Capture stream + ring buffer + downmix + resample + gain + device handling pass their acceptance tests; microphone test + recorder + fixtures + diagnostics work; memory bounded on 20-min capture; lint gates green (TODOs 12–27, 46–70) | F-BASE-012…, F-AUD-046… |
| **0.2 — Persian local dictation** | 0.1 exit | Silero VAD segments speech; endpoint state machine passes transition tests; Shenava (non-commercial build) / Vosk / whisper.cpp adapters transcribe Persian fixtures; raw→normalised text pipeline passes golden tests (Yeh/Kaf, ZWNJ, whitespace); preview shows partial + final; quality-bar cells meet pass bars for the default engine | F-VAD-071…, F-ASR-091…, F-NLP-126… |
| **0.3 — System-wide typing** | 0.2 exit | Tray with 5 actions; window-close keeps process alive; single-instance; push-to-talk + toggle + cancel + undo hotkeys with conflict errors; auto-start; overlay with 4 positions + multi-monitor; clipboard-first paste with restore; Windows/macOS/X11 adapters + Wayland copy-only fallback; secure-field policy; panic shortcut | F-DESKTOP-028…, F-INS-171… |
| **0.4 — Daily-driver UX** | 0.3 exit | Themes + locale (RTL/LTR) + UI scale; searchable settings; per-app profiles; history CRUD + FTS5 search + retention + private-session; dictionaries + snippets + punctuation + formatting commands; exports (txt/md/json/SRT/VTT); model manager (download, checksum, uninstall, rollback, recommendation) | F-UI-041…, F-UX-199…, F-MODEL-239… |
| **0.5 — Intelligence** | 0.4 exit | Local grammar/tone/correction via llama.cpp with constrained JSON + protected tokens + timeout fallback; code mode, math mode, translation mode; Piper/Coqui read-back + voice controls; diarisation interface; a11y hardening pass | F-AI-148…, F-TTS-230…, F-A11Y-224… |
| **0.6 — Hands-free** | 0.5 exit | openWakeWord backend + Persian wake word + enrolment + false-trigger protection + privacy indicator; sleep/wake commands; no-speech timeout; barge-in; endpoint regression fixtures | F-WAKE-081… |
| **0.7 — Ecosystem** | 0.6 exit | CLI subcommands; loopback HTTP API (default off); JSON-RPC plugin runner + manifest + permission prompts; WASI experiment; developer API docs; self-hosted encrypted sync plugin experiment; companion protocol design | F-PLUGIN-251…, F-CLI-256, F-API-257… |
| **1.0 — Stable** | 0.7 exit | `pnpm release:gate` (TODO 286) passes on Windows, macOS, X11 Linux, and documented Wayland configurations: performance budgets met (`docs/PERFORMANCE_BUDGETS.md`), offline socket suite green (TODO 293), no-telemetry enforced, a11y checklist no-critical-failures (TODO 272), Persian quality bar met (`docs/PERSIAN_QUALITY_BAR.md`, per-stratum via TODO 290), upgrades + recovery + backups tested, signing/notarisation/packages + SBOM + checksums published, security policy live (TODO 281) | F-TEST-259…, F-REL-274… |

## Versioning policy

- `0.x`: any release may add features (new F-IDs) and change behaviour; breaking
  changes are announced in release notes with migration guidance.
- `1.0`: semver promise begins — feature IDs become stable contracts; new features
  bump the minor version; nothing user-visible is removed without a major bump and a
  deprecation window.
- Release channels: stable / beta / nightly are selected by the user, never changed
  automatically (TODO 280).

## How milestones are tracked

- TODO state lives in the repo issues + `docs/FEATURES.md` (regenerated from IDEA.md).
- Each milestone's exit is verified by its "Expected visible result" acceptance tests
  — a milestone with an unrun acceptance check is not done (definition of done,
  IDEA.md).
