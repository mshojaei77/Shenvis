# Retired feature rows

`F-*` IDs are immutable contracts (ROADMAP.md), but IDEA.md deletes a TODO once it
is confirmed done — so the generator can no longer see these rows. They are kept
here verbatim and merged back into `docs/FEATURES.md` by
`scripts/gen_features.py`, which is why the registry never shrinks when work is
retired.

Rows are the exact text the generator last produced. Do not edit them: they are the
historical record of what was promised and how it was accepted. Add a row here only
when its TODO is removed from IDEA.md.

| Feature ID | Feature | Phase | Owner | Platform | Model dependency | Privacy risk | Acceptance test |
|---|---|---|---|---|---|---|---|
| F-QA-018 | Adopt conventional commits | 0.1 | infra | Windows · macOS · Linux | None (code only) | Low — local only | run `rg "feat:\|fix:\|perf:" CONTRIBUTING.md`. |
| F-IPC-027 | Create typed Rust-to-frontend events | 0.1 | core | Windows · macOS · Linux | None (code only) | Low — local only | run `pnpm tauri dev`, start the mock engine, and see events in the UI log. |
| F-DESKTOP-029 | Keep the app alive when the window closes | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | close the window and verify the tray remains while Task Manager/Activity Monitor shows one process. |
| F-DESKTOP-031 | Add global shortcut registration | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | press the shortcut outside the app and see the listening overlay. |
| F-DESKTOP-033 | Add push-to-talk key-down handling | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | hold the shortcut for three seconds, release it, and see exactly one transcript. |
| F-DESKTOP-034 | Add toggle dictation mode | 0.3 | desktop | Windows · macOS · Linux | None (code only) | Low — local only | press once to start and once to stop; verify the tray state changes both times. |
| F-DESKTOP-036 | Add undo-last-dictation shortcut | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | dictate into a text editor, invoke undo, and verify only the last insertion disappears. |
| F-UI-045 | Add searchable settings | 0.4 | platform | Windows · macOS · Linux | None (code only) | Low — local only | search `نیم‌فاصله`, `hotkey`, and `مدل`; verify the correct settings are highlighted. |
| F-AUD-053 | Resample to model rate | 0.1 | audio | Windows · macOS · Linux | Any (user-installed, licence-gated) | Low–Medium — audio in memory (local) | run `cargo test -p audio resample` and verify expected output lengths. |
| F-VAD-071 | Integrate Silero VAD | 0.2 | audio | Windows · macOS · Linux | Silero VAD (MIT) | Low — local only | speak and pause; verify the live probability graph tracks speech. |
| F-VAD-073 | Create the endpoint state machine | 0.2 | audio | Windows · macOS · Linux | None (code only) | Low–Medium — audio in memory (local) | run `cargo test -p audio endpoint_state`. |
| F-NLP-139 | Add Persian punctuation restoration | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | run the Persian punctuation test set and verify words remain byte-for-byte unchanged. |
| F-NLP-140 | Add punctuation commands | 0.2 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate every command and verify the symbol appears without the command words. |
| F-NLP-143 | Add filler-word removal | 0.2 | nlp | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run colloquial fixtures and compare raw versus cleaned text. |
| F-NLP-162 | Add snippet expansion | 0.4 | frontend | Windows · macOS · Linux | None (code only) | Low — local only | say a trigger and verify the expansion appears in preview. |
| F-NLP-165 | Add Persian formatting commands | 0.4 | nlp | Windows · macOS · Linux | None (code only) | Low — local only | dictate a formatted note in the built-in editor and inspect the structure. |
| F-INS-171 | Build a platform text-insertion trait | 0.3 | platform | Windows · macOS · Linux | None (code only) | Low — local only | run unit tests using a fake platform adapter. |
| F-INS-172 | Implement clipboard-first insertion | 0.3 | cli | Windows · macOS · Linux | None (code only) | Low–Medium — text data (local) | dictate into a text editor and verify text appears while the prior clipboard returns. |
| F-CLI-256 | Build the CLI | 0.7 | cli | Windows · macOS · Linux | None (code only) | Low — local only | run `voice-typing --help` and execute every subcommand smoke test. |
| F-PRIV-260 | Redact logs | 1.0 | core | Windows · macOS · Linux | Local evaluation dataset | Low — local only | run redaction fixtures and search the output for seeded sensitive strings. |
