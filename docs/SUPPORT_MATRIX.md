# AtlasStudio — Supported Platforms

**Version 1.0. Status: ratified (TODO 7).**

Minimum supported versions and platform-specific behaviour. "Supported" means: CI builds
it, the release gate (F-REL-286) validates it, and bugs filed against it are accepted.
Anything outside this matrix is best-effort and explicitly labelled.

## Support matrix

| Platform | Minimum version | Architectures | Tauri/runtime prerequisites | Audio (CPAL) | Text insertion | Notes |
|---|---|---|---|---|---|---|
| **Windows** | Windows 10 1809+ (64-bit); Windows 11 supported | x86_64, arm64 (build) | WebView2 runtime (Evergreen), MSVC build tools, .NET not required | WASAPI | Clipboard-first (arboard) → SendInput Unicode fallback | Elevated (admin) target apps block SendInput: AtlasStudio detects and reports the limitation, keeps the transcript on the clipboard (F-INS-174). Signing: MSIX/EV where resources permit; checksums always (F-REL-274). |
| **macOS** | macOS 10.15 Catalina+ (Tauri 2 baseline) | x86_64, arm64 (Apple Silicon) | Xcode Command Line Tools, WKWebView (system) | CoreAudio | Clipboard-first → CGEvent key simulation; Accessibility permission required for global insertion, requested on first use with a status checker (F-INS-175) | Notarisation + stapling for all distributed builds (F-REL-275). Microphone permission via system TCC prompt with guided recovery (F-AUD-049). |
| **Linux — X11** | Baseline: Ubuntu 22.04+, Fedora 38+, Debian 12+, Arch (rolling) | x86_64, aarch64 | webkit2gtk-4.1, GTK3, libsoup3, librsvg, AppIndicator/ayatana (tray); ALSA/PulseAudio/PipeWire dev packages | ALSA / PulseAudio / PipeWire | Clipboard paste + X11 key simulation (enigo X11 backend) | Full tray + global hotkey support. AppImage + one distro package published (F-REL-276). |
| **Linux — Wayland** | Same distro baseline as X11, but **compositor-dependent** | x86_64, aarch64 | Same webkit2gtk-4.1 stack + compositor portals (xdg-desktop-portal), optional libei/virtual-keyboard | PipeWire (portal) | **Compositor-dependent** (see caveat below) | Global hotkeys and tray may also be compositor-dependent (portal support varies). Flatpak sandbox profile declared explicitly (F-REL-277). |

## Wayland caveat (explicit)

**Wayland text injection is compositor-dependent and cannot be guaranteed by AtlasStudio.**
Under Wayland, an application cannot inject keystrokes into another application by
design. AtlasStudio therefore:

1. Detects which protocols are available (xdg-desktop-portal remote-desktop/virtual
   keyboard, libei, compositor-specific extensions).
2. Uses the secure, compositor-approved method when one exists (GNOME and KDE both
   expose portal-based virtual keyboard paths in current versions).
3. **Falls back to copy-only insertion** when no approved method is available: the
   transcript is placed on the clipboard with a one-action instruction overlay, so no
   dictation is ever lost.
4. Reports the actual capability result in Diagnostics (F-INS-177) so the user knows
   exactly what their compositor supports.

A Wayland session is supported only up to what the user's compositor provides; the
release gate validates "documented Wayland configurations" (GNOME and KDE reference
setups), not the entire Wayland ecosystem.

## Cross-cutting platform rules

- **DPR/scale:** overlays and windows must handle mixed-DPI multi-monitor setups
  (F-OVERLAY-040, via Tauri monitor enumeration).
- **Permissions:** microphone and Accessibility/input permissions are requested through
  the native prompts with guided, non-looping recovery (F-AUD-049, F-INS-175).
- **Min versions are minimums, not targets:** each release slice validates on the
  newest supported OS at the time of release as well.
- **Untested combinations** (e.g. Windows on ARM64 runtime, BSD) are marked
  "experimental" in the release notes and excluded from the support promise.
