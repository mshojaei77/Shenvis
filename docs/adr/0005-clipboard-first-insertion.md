# ADR-0005: Clipboard-first text insertion with native fallbacks

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 19 (required ADR), 171–178 (insertion trait, clipboard, fallbacks)

## Context

System-wide dictation must insert text into whatever app the user is typing into —
browsers, terminals, editors, remote desktops — without stealing focus. Per-keystroke
simulation is slow and fragile for Persian (RTL, ZWNJ, combining sequences); raw
clipboard writes are fast but destroy the user's clipboard; and on Wayland there is no
reliable key injection at all.

## Decision

Insertion is **clipboard-first with native fallbacks**, through a platform trait
(`paste_text`, `type_text`, `key_combo`, `focused_app`, capabilities — TODO 171):

1. Save the current text clipboard content.
2. Write the transcript, paste (Ctrl+V / Cmd+V / platform paste), then **restore the
   prior clipboard when safe** (TODO 172), with app-specific restore-delay tuning and
   retries for slow clipboard readers (TODO 173).
3. If clipboard paste fails: Windows → SendInput Unicode fallback, with an explicit
   limitation notice for elevated targets (TODO 174); macOS → CGEvent key simulation
   behind the Accessibility permission (TODO 175); Linux X11 → key simulation
   (TODO 176); **Wayland → copy-only fallback**, compositor-dependent by design
   (TODO 177, see `docs/SUPPORT_MATRIX.md`).
4. If insertion cannot be performed at all, the transcript stays on the clipboard with
   a one-action instruction — text is never lost (TODO 178).

Focus is never stolen: overlays and hotkey dictation must not activate the main window
(TODO 180). The platform layer captures only process/app identity for profile selection,
never window text (TODO 179).

## Consequences

- Paste completion budget is OS-dominated: ≤250 ms p50 / ≤500 ms p95 (all tiers).
- Undo (TODO 36) stores the exact last inserted text and issues an app-appropriate
  undo only when the target window is unchanged.
- Remote-desktop sessions use slower paste timing and copy-only fallback (TODO 193).
- The insertion trait is unit-tested against a fake platform adapter and validated on
  real target apps per platform (TODO 269).
