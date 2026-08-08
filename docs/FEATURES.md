# AtlasStudio — Feature Registry

**Version 1.0. Status: generated (TODO 10).**

Immutable feature identifiers for release planning, changelogs, and the release gate.
Each row maps a feature to its phase (release slice), owner, platform, model dependency,
privacy risk, and acceptance test. IDs are **stable**: `F-<CAT>-<NNN>` where `NNN` is the
TODO number in `IDEA.md` (the source of truth), so any feature can be traced from the
registry to its acceptance test. At 1.x, adding a new feature bumps the minor version
(semver); IDs never change meaning.

Rows are generated — do not edit by hand. Regenerate with:

    python scripts/gen_features.py

The release gate (F-REL-286) requires at least 220 rows; the generator fails below that.
Phase legend: 0.1 audio foundation · 0.2 Persian dictation · 0.3 system-wide typing ·
0.4 daily-driver UX · 0.5 intelligence · 0.6 hands-free · 0.7 ecosystem · 1.0 stable.

| Feature ID | Feature | Phase | Owner | Platform | Model dependency | Privacy risk | Acceptance test |
|---|---|---:|---|---|---|---|---|
| F-BASE-012 | Create the Tauri application | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm tauri dev` and see an empty desktop window. |
| F-BASE-013 | Create the Rust workspace | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `cargo metadata --no-deps` and confirm every crate is listed. |
| F-BASE-014 | Create frontend feature folders | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `find src/features -maxdepth 1 -type d` or inspect the folders in the editor. |
| F-BASE-015 | Add strict TypeScript | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm tsc --noEmit` and get exit code 0. |
| F-BASE-016 | Add Rust formatting and lint gates | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run both commands and get zero warnings. |
| F-QA-017 | Add frontend lint gates | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm lint` and get exit code 0. |
| F-QA-018 | Adopt conventional commits | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `rg "feat:\|fix:\|perf:" CONTRIBUTING.md`. |
| F-QA-019 | Add a decision log | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `ls docs/adr` and verify at least five ADR files. |
| F-QA-020 | Add dependency licence checks | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `cargo deny check` and get exit code 0. |
| F-QA-021 | Add JavaScript dependency auditing | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm install --frozen-lockfile` successfully. |
| F-CI-022 | Create a cross-platform CI matrix | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | push a branch and see three green CI jobs. |
| F-CI-023 | Build release artifacts in CI | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | push a test tag and verify a draft release contains artifacts for all three OS families. |
| F-CI-024 | Create issue and pull-request templates | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | open GitHub’s new-issue page and verify all templates appear. |
| F-CI-025 | Create a public roadmap | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | open `ROADMAP.md` and verify every milestone has entry and exit criteria. |
| F-IPC-026 | Create typed Tauri commands | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run the app, invoke the command from the dev console, and see a typed JSON object. |
| F-IPC-027 | Create typed Rust-to-frontend events | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm tauri dev`, start the mock engine, and see events in the UI log. |
| F-DESKTOP-028 | Create the tray icon | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | launch the app and verify all five tray actions work. |
| F-DESKTOP-029 | Keep the app alive when the window closes | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | close the window and verify the tray remains while Task Manager/Activity Monitor shows one process. |
| F-DESKTOP-030 | Add single-instance protection | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | double-launch the app and verify only one process and one window exist. |
| F-DESKTOP-031 | Add global shortcut registration | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | press the shortcut outside the app and see the listening overlay. |
| F-DESKTOP-032 | Add editable shortcut capture | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | change the shortcut, restart the app, and verify the new combination works. |
| F-DESKTOP-033 | Add push-to-talk key-down handling | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | hold the shortcut for three seconds, release it, and see exactly one transcript. |
| F-DESKTOP-034 | Add toggle dictation mode | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | press once to start and once to stop; verify the tray state changes both times. |
| F-DESKTOP-035 | Add cancel-dictation shortcut | 0.3 | storage | Windows · macOS · Linux | None (code only) | Low — local only | speak, cancel, and confirm no text is pasted or added to history. |
| F-DESKTOP-036 | Add undo-last-dictation shortcut | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | dictate into a text editor, invoke undo, and verify only the last insertion disappears. |
| F-DESKTOP-037 | Add auto-start setting | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | enable it, reboot or log out/in, and confirm the tray starts without opening the main window. |
| F-DESKTOP-038 | Add a compact listening overlay | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | start dictation in another app and confirm the overlay appears while the caret stays active. |
| F-DESKTOP-039 | Add overlay positioning | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | change positions and verify the overlay reappears in the saved location after restart. |
| F-DESKTOP-040 | Add multi-monitor support | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | move a text editor between monitors and verify the overlay follows on the next dictation. |
| F-UI-041 | Add dark and light themes | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | switch OS theme and verify system mode updates immediately. |
| F-UI-042 | Add high-contrast mode | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | run a contrast checker and verify listening/error states remain distinguishable in grayscale. |
| F-UI-043 | Add UI scale controls | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | set 200% scale and keyboard-navigate every settings page. |
| F-UI-044 | Add Persian-first locale selection | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | switch locale and inspect that `<html dir>` changes between `rtl` and `ltr`. |
| F-UI-045 | Add searchable settings | 0.4 | platform | Windows · macOS · Linux | None (code only) | Low — local only | search `نیم‌فاصله`, `hotkey`, and `مدل`; verify the correct settings are highlighted. |
| F-AUD-046 | Enumerate microphone devices | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | open Audio settings and verify all OS microphones appear. |
| F-AUD-047 | Select the default microphone | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | change the OS default device and restart; verify the app follows it. |
| F-AUD-048 | Persist a preferred microphone | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | unplug the chosen microphone and verify a visible fallback warning appears. |
| F-AUD-049 | Request microphone permission | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | deny permission and verify the app shows exact recovery steps instead of crashing. |
| F-AUD-050 | Build the capture stream | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run the audio diagnostics page and see a live input level meter. |
| F-AUD-051 | Add a lock-free audio ring buffer | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run a 20-minute capture and confirm memory stays bounded. |
| F-AUD-052 | Convert stereo to mono | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | feed a stereo fixture and run `cargo test -p audio downmix`. |
| F-AUD-053 | Resample to model rate | 0.1 | audio | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low–Medium — audio in memory (local) | run `cargo test -p audio resample` and verify expected output lengths. |
| F-AUD-054 | Normalise sample amplitude safely | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low — local only | run property tests over i16, u16, and f32 input ranges. |
| F-AUD-055 | Add input gain control | 0.1 | cli | Windows · macOS · Linux | None (code only) | Low — local only | raise gain while speaking loudly and verify the clipping indicator appears. |
| F-AUD-056 | Add silence-floor calibration | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low — local only | run calibration in a quiet and noisy room and compare the displayed thresholds. |
| F-AUD-057 | Add a pre-roll buffer | 0.1 | platform | Windows · macOS · Linux | None (code only) | Low — local only | say a word beginning immediately after hotkey press and verify the first syllable is preserved. |
| F-AUD-058 | Add a post-roll buffer | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low — local only | say a word ending in a quiet consonant and verify it is not truncated. |
| F-AUD-059 | Add RNNoise suppression | 0.1 | audio | Windows · macOS · Linux | RNNoise (BSD-3-Clause) | Low–Medium — audio in memory (local) | run an A/B recording with fan noise and play both versions locally. |
| F-AUD-060 | Add echo cancellation adapter | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | play TTS while recording and verify the diagnostics page reports AEC active or explicitly unavailable. |
| F-AUD-061 | Add automatic gain control adapter | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | compare waveform peaks before and after AGC in the built-in recorder. |
| F-AUD-062 | Add high-pass filtering | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | record keyboard desk bumps and verify reduced low-frequency energy in diagnostics. |
| F-AUD-063 | Add audio device hot-plug handling | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | unplug a USB microphone during dictation and verify recovery without app restart. |
| F-AUD-064 | Add sample-clock drift handling | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low — local only | run a 30-minute synthetic stream and verify the ring-buffer fill stays within bounds. |
| F-AUD-065 | Add audio health metrics | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | open Diagnostics and verify counters update while audio content is absent. |
| F-AUD-066 | Add a built-in microphone test | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run the test and verify the temporary file disappears after Delete. |
| F-AUD-067 | Add the full audio recorder | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | record one minute, save WAV, and inspect duration/sample rate with `ffprobe`. |
| F-AUD-068 | Add long-session chunking | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | record 25 minutes and verify no single in-memory audio buffer grows with session length. |
| F-AUD-069 | Add audio fixture tooling | 0.1 | audio | Windows · macOS · Linux | Local evaluation dataset | Low–Medium — audio in memory (local) | run `pnpm fixtures:audio` and verify fixtures are generated deterministically. |
| F-AUD-070 | Add battery-friendly audio mode | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | enable battery mode and verify diagnostics show the low-power profile. |
| F-VAD-071 | Integrate Silero VAD | 0.2 | audio | Windows · macOS · Linux | Silero VAD (MIT) | Low — local only | speak and pause; verify the live probability graph tracks speech. |
| F-VAD-072 | Add WebRTC VAD fallback | 0.2 | audio | Windows · macOS · Linux | WebRTC APM (BSD-3-Clause) | Low — local only | force fallback mode and verify dictation still segments speech. |
| F-VAD-073 | Create the endpoint state machine | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run `cargo test -p audio endpoint_state`. |
| F-VAD-074 | Tune minimum speech duration | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | snap fingers near the microphone and verify no utterance is created. |
| F-VAD-075 | Tune minimum silence duration | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low — local only | say a sentence with a short thinking pause and compare all three presets. |
| F-VAD-076 | Add maximum utterance duration | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | speak or replay audio for longer than the limit and verify contiguous transcript segments. |
| F-VAD-077 | Add punctuation-aware endpoint extension | 0.2 | audio | Windows · macOS · Linux | Local evaluation dataset | Low — local only | test fixtures ending with `و`, `که`, and `اما`; verify they are not finalised too early. |
| F-VAD-078 | Prototype semantic turn detection | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low — local only | run an A/B endpoint benchmark and output false-cut and delay metrics. |
| F-VAD-079 | Add manual endpoint sensitivity | 0.2 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | move the slider and verify diagnostics show the selected preset values. |
| F-VAD-080 | Add VAD visual feedback | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low — local only | speak a phrase and visually observe all states in order. |
| F-WAKE-081 | Add wake-word engine abstraction | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | run unit tests with a fake backend and verify wake events route to the state machine. |
| F-WAKE-082 | Integrate openWakeWord | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | enable hands-free mode, say the configured phrase, and see dictation start. |
| F-WAKE-083 | Train a Persian wake word | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | run the wake-word evaluation script and report false accepts per hour plus miss rate. |
| F-WAKE-084 | Add wake-word enrolment | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | complete enrolment offline and verify the personalised threshold is stored locally. |
| F-WAKE-085 | Add wake-word false-trigger protection | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | play TV speech for one hour and record the number of false starts. |
| F-WAKE-086 | Add sleep and wake voice commands | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | say the sleep command and verify the microphone indicator changes to inactive. |
| F-WAKE-087 | Add wake-word privacy indicator | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | enable hands-free mode and verify the indicator remains visible even with the main window closed. |
| F-WAKE-088 | Add no-speech timeout | 0.6 | audio | Windows · macOS · Linux | openWakeWord (Apache-2.0) | Medium — continuous audio (local only) | trigger the wake word, stay silent, and verify the app returns to idle. |
| F-WAKE-089 | Add barge-in during local TTS | 0.6 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | enable read-back, interrupt it, and verify capture begins cleanly. |
| F-WAKE-090 | Build endpoint regression fixtures | 0.6 | audio | Windows · macOS · Linux | Local evaluation dataset | Low–Medium — audio in memory (local) | run `cargo test -p audio endpoint_fixtures` and produce a timing report. |
| F-ASR-091 | Define the ASR engine trait | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run unit tests against a fake engine. |
| F-ASR-092 | Define engine capability flags | 0.2 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | open Diagnostics and verify each installed engine reports a capability table. |
| F-ASR-093 | Add engine lifecycle management | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | switch engines repeatedly and verify process memory returns near baseline. |
| F-ASR-094 | Add engine crash isolation | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | kill the sidecar manually and verify the app reports failure and can restart it. |
| F-ASR-095 | Create the Shenava adapter | 0.2 | asr | Windows · macOS · Linux | Shenava (CC-BY-NC-4.0, non-commercial) | Low — local only | install the model in a non-commercial build and transcribe a Persian fixture. |
| F-ASR-096 | Benchmark Shenava model sizes | 0.2 | asr | Windows · macOS · Linux | Shenava (CC-BY-NC-4.0, non-commercial) | Low — local only | run `pnpm bench:shenava` and generate `benchmarks/shenava.json`. |
| F-ASR-097 | Create the Vosk adapter | 0.2 | asr | Windows · macOS · Linux | Vosk (Apache-2.0) | Low — local only | select Vosk Persian Small and see partial text on a CPU-only machine. |
| F-ASR-098 | Add Vosk grammar mode | 0.2 | asr | Windows · macOS · Linux | Vosk (Apache-2.0) | Low — local only | run command-mode fixtures and verify command accuracy improves. |
| F-ASR-099 | Benchmark Vosk Persian models | 0.2 | asr | Windows · macOS · Linux | Vosk (Apache-2.0) | Low — local only | run `pnpm bench:vosk-fa` and generate an accuracy/latency table. |
| F-ASR-100 | Create the whisper.cpp adapter | 0.2 | asr | Windows · macOS · Linux | whisper.cpp (MIT) | Low — local only | select a quantised multilingual model and transcribe Persian offline. |
| F-ASR-101 | Add whisper.cpp CPU profiles | 0.2 | storage | Windows · macOS · Linux | whisper.cpp (MIT) | Low — local only | change profiles and verify the model manager predicts RAM and disk usage. |
| F-ASR-102 | Add whisper.cpp GPU acceleration | 0.2 | frontend | Windows · macOS · Linux | whisper.cpp (MIT) | Low — local only | open Diagnostics and verify the selected backend matches the actual device. |
| F-ASR-103 | Add faster-whisper experimental backend | 0.2 | asr | Windows · macOS · Linux | faster-whisper (MIT) | Low–Medium — text data (local) | install the optional engine and complete an offline transcription test. |
| F-ASR-104 | Add sherpa-onnx backend | 0.2 | asr | Windows · macOS · Linux | sherpa-onnx (Apache-2.0) | Low — local only | run one streaming ASR fixture through the sherpa backend. |
| F-ASR-105 | Add automatic language detection | 0.2 | asr | Windows · macOS · Linux | Local evaluation dataset | Low — local only | replay Persian, English, and mixed fixtures and inspect detected-language events. |
| F-ASR-106 | Add Persian-English code switching | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm bench:codeswitch` and inspect word-level errors. |
| F-ASR-107 | Add language lock | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | lock Persian and verify English-only audio does not silently change the setting. |
| F-ASR-108 | Add translation mode | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | dictate Persian and verify both original and translated fields are available. |
| F-ASR-109 | Add model-specific hotwords | 0.2 | asr | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | add a rare surname and verify the capability UI explains the applied method. |
| F-ASR-110 | Add partial transcript stabilisation | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | speak continuously and verify only the final few words change. |
| F-ASR-111 | Add final transcript reconciliation | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | edit a partial word, finalise, and verify the app prompts before overwriting that edit. |
| F-ASR-112 | Add confidence data model | 0.2 | asr | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low–Medium — text data (local) | inspect transcript JSON and verify confidence is numeric or explicitly null. |
| F-ASR-113 | Add alternative hypotheses | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | use an ambiguous fixture and select an alternative before paste. |
| F-ASR-114 | Add word timestamps | 0.2 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | export JSON and verify monotonically increasing timestamps. |
| F-ASR-115 | Add cancellation propagation | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | start a long file transcription, cancel, and verify CPU usage drops promptly. |
| F-ASR-116 | Add ASR timeout protection | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | inject a hanging fake engine and verify the supervisor recovers. |
| F-ASR-117 | Add transcript de-duplication | 0.2 | asr | Windows · macOS · Linux | Local evaluation dataset | Low–Medium — text data (local) | run overlapping fixtures and verify repeated phrases disappear. |
| F-ASR-118 | Add hallucination guards | 0.2 | asr | Windows · macOS · Linux | Local evaluation dataset | Low — local only | feed silence and music fixtures and verify no text is pasted. |
| F-ASR-119 | Add per-app engine profiles | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | focus three configured apps and verify the active profile changes. |
| F-ASR-120 | Add hardware auto-benchmark | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run the benchmark and verify a recommendation with reasons is displayed. |
| F-ASR-121 | Add accuracy feedback capture | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | correct a phrase and verify no audio file exists unless the audio checkbox was enabled. |
| F-ASR-122 | Create a local Persian evaluation set | 0.2 | cli | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run the dataset validator and verify every clip has metadata and a licence. |
| F-ASR-123 | Calculate WER and CER | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm bench:accuracy` and generate both raw and normalised scores. |
| F-ASR-124 | Add semantic keyword scoring | 0.2 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run the critical-keyword suite and verify a separate pass rate is reported. |
| F-ASR-125 | Create an engine comparison screen | 0.2 | asr | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | open Models and compare at least three installed engines side by side. |
| F-NLP-126 | Create an immutable raw transcript stage | 0.2 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | inspect history JSON and verify `raw_text` never changes after creation. |
| F-NLP-127 | Normalise Arabic and Persian Yeh | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run unit tests containing `ي`, `ى`, and `ی`. |
| F-NLP-128 | Normalise Arabic and Persian Kaf | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run unit tests containing `ك` and `ک`. |
| F-NLP-129 | Normalise whitespace | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run the text-normalisation golden tests. |
| F-NLP-130 | Handle ZWNJ safely | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | test `می‌روم`, `نمی‌شود`, plural suffixes, URLs, and code identifiers. |
| F-NLP-131 | Add user-selectable ZWNJ policy | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | switch policies and copy output into a plain-text editor to verify code points. |
| F-NLP-132 | Normalise Persian and Latin digits | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate several numbers and verify each policy. |
| F-NLP-133 | Format Iranian phone numbers | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate test numbers and verify ambiguous numbers remain untouched. |
| F-NLP-134 | Format dates | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate `دوم مرداد هزار و چهارصد و پنج` and inspect alternatives. |
| F-NLP-135 | Format times | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run time-expression golden tests. |
| F-NLP-136 | Format currency | 0.2 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | dictate currency fixtures and inspect exact Unicode output. |
| F-NLP-137 | Preserve URLs | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a URL and open it manually to verify validity. |
| F-NLP-138 | Preserve email addresses | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate an email and validate it with a local parser. |
| F-NLP-139 | Add Persian punctuation restoration | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run the Persian punctuation test set and verify words remain byte-for-byte unchanged. |
| F-NLP-140 | Add punctuation commands | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate every command and verify the symbol appears without the command words. |
| F-NLP-141 | Add smart Persian question marks | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate Persian and English questions and verify the correct glyph. |
| F-NLP-142 | Add smart comma style | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate mixed content and verify profile-specific punctuation. |
| F-NLP-143 | Add filler-word removal | 0.2 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run colloquial fixtures and compare raw versus cleaned text. |
| F-NLP-144 | Add repeated-word cleanup | 0.2 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | test `من من فکر می‌کنم` and intentional repetition fixtures. |
| F-NLP-145 | Add false-start cleanup | 0.2 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run repair-pattern fixtures and inspect diffs. |
| F-NLP-146 | Add colloquial-preserve mode | 0.4 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | dictate colloquial fixtures and verify words are not formalised. |
| F-NLP-147 | Add colloquial-to-formal mode | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | compare raw, colloquial-clean, and formal outputs in preview. |
| F-AI-148 | Add Persian spelling correction | 0.5 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run typo fixtures and verify every changed token is shown. |
| F-AI-149 | Add grammar correction | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Medium — opt-in network | disconnect networking, correct a Persian paragraph, and inspect the diff. |
| F-AI-150 | Add formal tone | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run preservation tests for entities and numbers. |
| F-AI-151 | Add casual tone | 0.5 | storage | Windows · macOS · Linux | Local evaluation dataset | Low — local only | compare semantic checksum tests and manually inspect fixtures. |
| F-AI-152 | Add concise tone | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run protected-token tests and verify all protected items remain. |
| F-AI-153 | Add expansion mode | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate three bullets and verify an expanded draft is produced offline. |
| F-AI-154 | Add summarisation mode | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | record a five-minute fixture and verify summary plus original are both available. |
| F-AI-155 | Add translation mode for Persian | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Medium — opt-in network | disable network access and translate a fixture successfully. |
| F-NLP-156 | Add profanity controls | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a test term and verify all four policies. |
| F-NLP-157 | Add medical vocabulary pack | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | enable the pack and verify terms appear in hotword/post-correction tests. |
| F-NLP-158 | Add legal vocabulary pack | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run the legal keyword suite and inspect accuracy. |
| F-NLP-159 | Add technical vocabulary pack | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a technical fixture and verify casing and mixed-script output. |
| F-NLP-160 | Add custom dictionary | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | add an entry, restart, and verify it still applies. |
| F-NLP-161 | Add dictionary import and export | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | export, delete an entry, re-import, and verify exact restoration. |
| F-NLP-162 | Add snippet expansion | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | say a trigger and verify the expansion appears in preview. |
| F-NLP-163 | Add snippet collision handling | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | create a collision and verify no silent arbitrary choice occurs. |
| F-NLP-164 | Add Persian emoji commands | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate ten emoji commands and verify the expected Unicode sequences. |
| F-NLP-165 | Add Persian formatting commands | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a formatted note in the built-in editor and inspect the structure. |
| F-NLP-166 | Add literal dictation mode | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | enable Literal and say `ویرگول`; verify the word, not the symbol, appears. |
| F-NLP-167 | Add number-sequence mode | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a long digit sequence and compare exact digits. |
| F-NLP-168 | Add math mode | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a small equation and render the resulting LaTeX locally. |
| F-NLP-169 | Add code mode | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a short function in the built-in editor and run its formatter/parser. |
| F-NLP-170 | Add mixed-direction preview | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | open the mixed-script fixture page and verify punctuation and caret movement remain sane. |
| F-INS-171 | Build a platform text-insertion trait | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | run unit tests using a fake platform adapter. |
| F-INS-172 | Implement clipboard-first insertion | 0.3 | cli | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | dictate into a text editor and verify text appears while the prior clipboard returns. |
| F-INS-173 | Add clipboard restore delay tuning | 0.3 | storage | All (remote sessions) | None (code only) | Low–Medium — text data (local) | test browsers, office apps, terminals, and remote desktop clients. |
| F-INS-174 | Implement Windows input fallback | 0.3 | platform | Windows | None (code only) | Low — local only | test a normal editor and an elevated editor; verify the limitation is reported. |
| F-INS-175 | Implement macOS input adapter | 0.3 | platform | macOS | None (code only) | Low — local only | revoke permission and verify the app detects and explains the failure. |
| F-INS-176 | Implement Linux X11 adapter | 0.3 | platform | Linux | None (code only) | Low — local only | run the platform integration test in an X11 session. |
| F-INS-177 | Implement Linux Wayland adapters | 0.3 | platform | Linux (Wayland) | None (code only) | Low–Medium — audio in memory (local) | test GNOME and KDE Wayland and record the actual capability result. |
| F-INS-178 | Add copy-only fallback | 0.3 | cli | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | force insertion failure and verify the transcript is on the clipboard. |
| F-INS-179 | Detect the focused application | 0.3 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | open Diagnostics and verify only app metadata is shown. |
| F-INS-180 | Preserve target focus | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | dictate into three apps and verify the caret remains in the original field. |
| F-INS-181 | Add preview-before-paste mode | 0.3 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | enable preview mode and complete an entire dictation without touching the mouse. |
| F-INS-182 | Add direct-paste mode | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | dictate a short phrase and measure final-text-to-paste latency. |
| F-INS-183 | Add streaming preview mode | 0.3 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | speak for ten seconds and verify the target receives only the final result. |
| F-INS-184 | Add live typing experimental mode | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | use a controlled editor fixture and verify final text exactly matches the ASR final. |
| F-INS-185 | Add app-specific hotkeys | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | configure two apps and verify each responds only to its assigned shortcut. |
| F-INS-186 | Add application profiles | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | switch between configured apps and inspect the active profile badge. |
| F-INS-187 | Add voice cursor commands | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | run cursor commands in the built-in editor and verify exact caret positions. |
| F-INS-188 | Add voice selection commands | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | run commands in the test editor and compare selected ranges. |
| F-INS-189 | Add delete commands | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | issue a large delete command and verify confirmation appears. |
| F-INS-190 | Add voice undo and redo | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | edit text and verify multiple undo/redo operations. |
| F-INS-191 | Add voice copy, cut, and paste | 0.3 | cli | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | run commands in the built-in editor and verify clipboard behaviour. |
| F-INS-192 | Add voice app actions | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | say each action in command mode and verify only registered actions run. |
| F-INS-193 | Add remote-desktop mode | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | test through one supported remote-desktop environment and record results. |
| F-INS-194 | Add secure-field detection policy | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | test the built-in secure-field fixture and verify dictation is blocked. |
| F-INS-195 | Add a panic privacy shortcut | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | activate dictation, press panic, and verify audio processing counters stop. |
| F-PRIV-196 | Build first-run onboarding | 0.3 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | complete onboarding with keyboard only and see a successful pasted phrase. |
| F-PRIV-197 | Show a local-only privacy proof screen | 0.3 | core | Windows · macOS · Linux | None (code only) | Low — local only | open Privacy and verify every enabled component reports `Local`. |
| F-PRIV-198 | Add a network lock setting | 0.3 | core | Windows · macOS · Linux | None (code only) | Medium — opt-in network | enable the lock and verify network-dependent buttons become unavailable. |
| F-UX-199 | Create the main one-button interface | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | launch the app and verify dictation is possible without opening Settings. |
| F-UX-200 | Create an advanced mode | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | toggle Advanced and verify expert controls appear without changing current values. |
| F-UX-201 | Add tray state icons | 0.4 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | cycle through mock states and verify icon plus menu text changes. |
| F-UX-202 | Add feedback sounds | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | toggle each sound and verify no sound plays when silent mode is active. |
| F-UX-203 | Add haptic-compatible event hooks | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | run the event inspector and verify documented payloads. |
| F-UX-204 | Create the transcript preview editor | 0.4 | frontend | Windows · macOS · Linux | Local evaluation dataset | Low–Medium — text data (local) | load mixed-script fixtures and edit them without caret jumps. |
| F-UX-205 | Add confidence highlighting | 0.4 | frontend | All desktop (screen readers) | None (code only) | Low — local only | use a low-confidence fixture and inspect screen-reader output. |
| F-UX-206 | Add alternatives popover | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | open alternatives, choose one with arrows and Enter, and verify replacement. |
| F-UX-207 | Add a recent-dictations panel | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | create 100 entries and verify paginated loading. |
| F-UX-208 | Add dictation search | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | search a Persian phrase and verify matching highlights. |
| F-UX-209 | Add history retention controls | 0.4 | storage | Windows · macOS · Linux | Local evaluation dataset | Low–Medium — text data (local) | set one-day retention, inject old fixtures, and run cleanup. |
| F-UX-210 | Add delete-one and delete-all | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | delete an entry and verify no database or file reference remains. |
| F-UX-211 | Add private-session mode | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | enable private mode, dictate, restart, and verify no entry exists. |
| F-UX-212 | Create the SQLite schema | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | run migrations on a new database and inspect tables. |
| F-UX-213 | Enable WAL and safe pragmas | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low — local only | run `sqlite3 app.db 'PRAGMA journal_mode; PRAGMA foreign_keys; PRAGMA integrity_check;'`. |
| F-UX-214 | Encrypt sensitive secrets with OS keyring | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | run keyring integration tests on each OS. |
| F-UX-215 | Add settings export | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | export, reset the app, import, and compare settings. |
| F-UX-216 | Add settings import preview | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | import a conflicting fixture and verify the preview lists every change. |
| F-UX-217 | Export plain text transcripts | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | open the file in editors on all three OSes. |
| F-UX-218 | Export Markdown transcripts | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | render the Markdown and verify RTL text remains readable. |
| F-UX-219 | Export JSON transcripts | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | validate the export against a committed JSON Schema. |
| F-UX-220 | Export SRT and VTT | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | open both files in a media player with a fixture recording. |
| F-UX-221 | Add timestamp display controls | 0.4 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | switch modes and verify exports follow the selected option. |
| F-UX-222 | Add speaker diarisation interface | 0.5 | asr | Windows · macOS · Linux | None (code only) | Low — local only | run a two-speaker fixture and display speaker labels when the engine supports it. |
| F-UX-223 | Add manual speaker correction | 0.5 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | correct a diarisation fixture and export JSON. |
| F-A11Y-224 | Add screen-reader labels | 0.5 | frontend | All desktop (screen readers) | None (code only) | Low — local only | test with NVDA, VoiceOver, and Orca. |
| F-A11Y-225 | Add complete keyboard navigation | 0.5 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low–Medium — text data (local) | complete onboarding, settings, model install, dictation, edit, and export using keyboard only. |
| F-A11Y-226 | Add reduced-motion support | 0.5 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | enable OS reduced motion and verify animations stop. |
| F-A11Y-227 | Add colour-blind-safe diagnostics | 0.5 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | view diagnostics in grayscale and identify every state. |
| F-A11Y-228 | Add in-app help search | 0.5 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | search `مجوز میکروفن` and open the correct recovery guide. |
| F-A11Y-229 | Add issue-report bundle | 0.5 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | create a bundle and inspect every file before sharing. |
| F-TTS-230 | Integrate Persian Piper TTS | 0.5 | audio | Windows · macOS · Linux | Piper (voices vary per MODEL_CARD) | Medium — opt-in network | use Read Back on a Persian sentence with networking disabled. |
| F-TTS-231 | Add Coqui TTS fallback | 0.5 | audio | Windows · macOS · Linux | Coqui TTS (MPL-2.0) | Low — local only | select a Coqui voice and synthesise a local test sentence. |
| F-TTS-232 | Add voice read-back | 0.5 | audio | Windows · macOS · Linux | None (code only) | Low — local only | enable before-paste read-back and confirm Paste waits for approval. |
| F-TTS-233 | Add selectable TTS voices | 0.5 | audio | Windows · macOS · Linux | None (code only) | Low — local only | switch voices and replay the same fixture. |
| F-TTS-234 | Add TTS speed and volume | 0.5 | cli | Windows · macOS · Linux | None (code only) | Low — local only | change both and verify no clipping in diagnostics. |
| F-AI-235 | Add local LLM runtime | 0.5 | nlp | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | load a small model and run a structured local rewrite offline. |
| F-AI-236 | Add constrained JSON output for rewriting | 0.5 | nlp | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | run malformed-model fixtures and verify the original text remains safe. |
| F-AI-237 | Add protected-token enforcement | 0.5 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run the preservation suite and require 100% protected-token retention. |
| F-AI-238 | Add AI processing timeout fallback | 0.5 | nlp | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | force a slow model and verify paste still completes with a warning. |
| F-MODEL-239 | Add model download manager | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Medium — opt-in network | start a model download, pause, restart the app, and resume. |
| F-MODEL-240 | Verify model checksums | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Medium — opt-in network | alter a downloaded byte and verify installation fails. |
| F-MODEL-241 | Add model disk-space checks | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Medium — opt-in network | simulate low disk space and verify download cannot start. |
| F-MODEL-242 | Add model uninstall | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | uninstall an inactive model and verify disk space is reclaimed. |
| F-MODEL-243 | Add model update notifications | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | publish a test manifest and verify the notification. |
| F-MODEL-244 | Add model rollback | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | install a deliberately failing model and verify automatic rollback. |
| F-MODEL-245 | Add automatic model recommendation | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | run on two hardware profiles and verify recommendations differ. |
| F-MODEL-246 | Add CPU thread controls | 0.5 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | change threads during benchmark and verify audio health remains clean. |
| F-MODEL-247 | Add GPU backend controls | 0.5 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | open Diagnostics and run a one-utterance provider smoke test. |
| F-MODEL-248 | Add quantised model support | 0.5 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | compare two variants on the local benchmark corpus. |
| F-MODEL-249 | Add model warm-up | 0.5 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low — local only | measure first-utterance latency before and after warm-up. |
| F-MODEL-250 | Add memory-pressure handling | 0.5 | storage | Windows · macOS · Linux | None (code only) | Low — local only | run the memory stress test and verify the app degrades gracefully. |
| F-PLUGIN-251 | Add plugin manifest format | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Medium — third-party code (permission-prompted) | validate sample manifests with a JSON Schema. |
| F-PLUGIN-252 | Add out-of-process plugin runner | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Medium — third-party code (permission-prompted) | crash a sample plugin and verify the app survives. |
| F-PLUGIN-253 | Add plugin permission prompts | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Medium — third-party code (permission-prompted) | install a sample plugin and deny one permission; verify the plugin receives a structured error. |
| F-PLUGIN-254 | Add WASI plugin experiment | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Medium — third-party code (permission-prompted) | run an uppercase sample plugin and inspect its denied capabilities. |
| F-PLUGIN-255 | Publish the developer API | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Low — local only | run API conformance tests against the documentation examples. |
| F-CLI-256 | Build the CLI | 0.7 | cli | Windows · macOS · Linux | None (code only) | Low — local only | run `voice-typing --help` and execute every subcommand smoke test. |
| F-API-257 | Add a local-only HTTP API option | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Low — local only | enable it and verify remote hosts cannot connect. |
| F-API-258 | Create the mobile companion protocol | 0.7 | plugins | Windows · macOS · Linux | None (code only) | Low — local only | run protocol tests using two local mock peers. |
| F-PRIV-259 | Add no-telemetry enforcement tests | 1.0 | core | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | execute `pnpm test:offline` and inspect the captured connection report. |
| F-PRIV-260 | Redact logs | 1.0 | core | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run redaction fixtures and search the output for seeded sensitive strings. |
| F-PRIV-261 | Add rotating local logs | 1.0 | core | Windows · macOS · Linux | None (code only) | Low — local only | generate many logs and verify total size stays below the configured cap. |
| F-PRIV-262 | Add crash-safe transcript recovery | 1.0 | core | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | terminate the app during a session and verify recoverable text appears on restart. |
| F-PRIV-263 | Add database backup and restore | 1.0 | storage | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | backup, corrupt the working database, restore, and run integrity check. |
| F-PRIV-264 | Add full data deletion | 1.0 | core | Windows · macOS · Linux | None (code only) | Low — local only | run in a test profile and verify the data-directory inventory is empty. |
| F-TEST-265 | Add unit tests for every text transform | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `cargo test -p nlp` and get zero failures. |
| F-TEST-266 | Add audio pipeline benchmarks | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run `cargo bench -p audio` and save a baseline. |
| F-TEST-267 | Add end-to-end latency benchmarks | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm bench:e2e` and generate percentile charts. |
| F-TEST-268 | Add cross-platform UI tests | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | push a PR and see UI smoke tests pass. |
| F-TEST-269 | Add platform insertion integration tests | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run each platform test suite and produce a compatibility report. |
| F-TEST-270 | Add 20-minute soak tests | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | execute `pnpm test:soak` and verify thresholds pass. |
| F-TEST-271 | Add battery benchmarks | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | generate a battery report with recommended low-power defaults. |
| F-TEST-272 | Add accessibility test checklist | 1.0 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | complete `docs/A11Y_RELEASE_CHECKLIST.md` with no critical failures. |
| F-TEST-273 | Add Persian human evaluation | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | produce an anonymised evaluation report with confidence intervals. |
| F-REL-274 | Add release signing for Windows | 1.0 | storage | Windows | None (code only) | Low — local only | install a release on a clean Windows VM and verify publisher/checksum information. |
| F-REL-275 | Add macOS signing and notarisation | 1.0 | infra | macOS | None (code only) | Low — local only | run Gatekeeper assessment on a clean macOS machine. |
| F-REL-276 | Add Linux packages | 1.0 | infra | Linux | None (code only) | Low — local only | run the package on clean supported distributions. |
| F-REL-277 | Add Flatpak sandbox profile | 1.0 | infra | Linux | None (code only) | Low — local only | run `flatpak run` and verify supported functions plus documented limitations. |
| F-REL-278 | Add reproducible release checks | 1.0 | storage | Windows · macOS · Linux | None (code only) | Medium — opt-in network | download a release and verify its checksum and SBOM contents. |
| F-REL-279 | Add app updates | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | serve a test update and complete an update on all three OSes. |
| F-REL-280 | Add update channels | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | switch channels and verify the correct manifest is queried. |
| F-REL-281 | Publish security policy | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | open `SECURITY.md` and verify all sections exist. |
| F-REL-282 | Publish contribution guide | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | follow the guide on a clean clone and reach a passing test run. |
| F-REL-283 | Create good-first-issue tasks | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | verify at least ten open issues carry `good first issue` and acceptance criteria. |
| F-REL-284 | Add translation contribution workflow | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | intentionally remove a key and verify CI fails. |
| F-REL-285 | Add feedback/report button | 1.0 | infra | Windows · macOS · Linux | None (code only) | Medium — opt-in network | create a report with networking disabled and inspect the generated content. |
| F-REL-286 | Create the 1.0 release gate | 1.0 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm release:gate` and produce a signed checklist report. |
| F-MODEL-287 | Import a model from a local file, with no network | 0.4 | storage | Windows · macOS · Linux | Any (user-installed, licence-gated) | Medium — opt-in network | disable networking, import a model file, and confirm it appears in the Models screen as installed and is selectable for dictation. |
| F-AUD-288 | Show a waiting state while the microphone starts delivering audio | 0.1 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | start the test on a slow-starting device, observe the waiting state, speak, and confirm the saved WAV contains audible speech rather than silence. |
| F-AUD-289 | Record the device warm-up characteristic in diagnostics | 0.1 | frontend | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | open Diagnostics, run the probe, and confirm it reports a warm-up figure per device (0 ms for a device that starts immediately). |
| F-TEST-290 | Build the Persian evaluation axis matrix | 0.2 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm eval:persian` and produce a table with a WER and CER row per stratum, each with its sample count. |
| F-TEST-291 | Verify insertion per application class | 0.3 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run the insertion matrix and produce a per-application table showing the insertion path taken and whether the text arrived intact. |
| F-INS-292 | Document the elevated-window insertion limitation | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | focus an elevated window, dictate, and confirm a specific "cannot type into an elevated window" message appears and no text is lost silently. |
| F-PRIV-293 | Add the offline-enforcement test suite | 1.0 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `cargo test -p atlasstudio-core --test offline_enforcement` and confirm it fails when a deliberate outbound request is added. |
