# ADR-0001: Tauri 2 as the desktop shell

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 19 (required ADR), 12 (scaffold)

## Context

AtlasStudio must run on Windows, macOS, and Linux from one codebase, with a small binary, a
local-first privacy posture, and a Rust core for real-time audio. The alternative shells
(Electron, native per-OS, Qt) were rejected: Electron ships a full Chromium (large, and
weaker privacy story for a dictation app); native per-OS triples UI cost; Qt adds
licensing complexity. Tauri 2 provides a system WebView (WebView2 / WKWebView /
webkit2gtk-4.1), a Rust backend, and typed IPC with capability-based security.

## Decision

Use **Tauri 2 + React + TypeScript (Vite, pnpm)** as the desktop shell. The `desktop`
crate is a thin shell: it registers commands/events and forwards to the `core` crate;
business logic never lives in the webview or the shell. Frontend code is organised in
feature folders under `src/features/` and stays presentational.

## Consequences

- Small binaries, OS-native webviews, and a single Rust process (plus supervised
  sidecars for heavy engines, see ADR-0003).
- Frontend↔Rust IPC must be typed structs (commands + events), never raw
  `serde_json::Value` plumbing.
- Platform matrix (Windows 10 1809+, macOS 10.15+, Linux webkit2gtk-4.1 baseline) is
  dictated by the WebView layers — see `docs/SUPPORT_MATRIX.md`.
- Capability-based permissions (Tauri ACL) are the enforcement layer for the
  network lock and plugin least-privilege (TODOs 198, 253).
