#!/usr/bin/env python3
"""Generate docs/FEATURES.md from IDEA.md plus docs/FEATURES_RETIRED.md.

Every TODO >= 12 becomes one immutable feature row `F-<CAT>-<NNN>` where NNN is the
TODO number (stable, traceable back to IDEA.md). Columns:
  Feature ID | Feature | Phase | Owner | Platform | Model dependency | Privacy risk | Acceptance test

IDEA.md deletes a TODO once it is confirmed done, but `F-*` IDs are permanent
contracts (ROADMAP.md) and other docs, ADRs, and code comments cite them. Retired
rows therefore live in `docs/FEATURES_RETIRED.md` and are merged back in here, so
the registry never shrinks when work is completed.

Regenerate after any IDEA.md edit:
    python scripts/gen_features.py
The release gate (F-REL-286) re-runs this and fails if the F- row count drops below 220.
"""
from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
IDEA = ROOT / "IDEA.md"
OUT = ROOT / "docs" / "FEATURES.md"
RETIRED = ROOT / "docs" / "FEATURES_RETIRED.md"
MIN_ROWS = 220

# (first_todo, last_todo, category) — category mirrors the owning crate/domain
CATS = [
    (12, 16, "BASE"), (17, 21, "QA"), (22, 25, "CI"), (26, 27, "IPC"),
    (28, 40, "DESKTOP"), (41, 45, "UI"), (46, 70, "AUD"), (71, 80, "VAD"),
    (81, 90, "WAKE"), (91, 125, "ASR"), (126, 147, "NLP"), (148, 155, "AI"),
    (156, 170, "NLP"), (171, 195, "INS"), (196, 198, "PRIV"), (199, 223, "UX"),
    (224, 229, "A11Y"), (230, 234, "TTS"), (235, 238, "AI"), (239, 250, "MODEL"),
    (251, 255, "PLUGIN"), (256, 256, "CLI"), (257, 258, "API"), (259, 264, "PRIV"),
    (265, 273, "TEST"), (274, 286, "REL"),
    # Added after the first IDEA.md prune. Ranges are per-TODO here rather than
    # blocks, because these were appended by topic, not by numeric area.
    (287, 287, "MODEL"), (288, 289, "AUD"), (290, 291, "TEST"),
    (292, 292, "INS"), (293, 293, "PRIV"),
]

# (first_todo, last_todo, release slice) — target slice in which the capability ships
PHASES = [
    (12, 27, "0.1"), (28, 40, "0.3"), (41, 45, "0.4"), (46, 70, "0.1"),
    (71, 80, "0.2"), (81, 90, "0.6"), (91, 125, "0.2"), (126, 145, "0.2"),
    (146, 147, "0.4"), (148, 155, "0.5"), (156, 170, "0.4"), (171, 198, "0.3"),
    (199, 221, "0.4"), (222, 223, "0.5"), (224, 229, "0.5"), (230, 238, "0.5"),
    (239, 245, "0.4"), (246, 250, "0.5"), (251, 258, "0.7"), (259, 286, "1.0"),
    # Post-prune additions: each lands in the slice whose exit criteria it gates.
    (287, 287, "0.4"), (288, 289, "0.1"), (290, 290, "0.2"),
    (291, 292, "0.3"), (293, 293, "1.0"),
]

CAT_OWNER = {
    "BASE": "core", "QA": "infra", "CI": "infra", "IPC": "core",
    "DESKTOP": "desktop", "UI": "frontend", "AUD": "audio", "VAD": "audio",
    "WAKE": "audio", "ASR": "asr", "NLP": "nlp", "AI": "nlp", "INS": "platform",
    "PRIV": "core", "UX": "frontend", "A11Y": "frontend", "TTS": "audio",
    "MODEL": "storage", "PLUGIN": "plugins", "CLI": "cli", "API": "plugins",
    "TEST": "infra", "REL": "infra",
}

# Keyword overrides for Owner (checked before the category default)
OWNER_OVERRIDES = [
    ("sqlite", "storage"), ("history", "storage"), ("database", "storage"),
    ("backup", "storage"), ("restore", "storage"), ("export", "storage"),
    ("model manager", "storage"), ("model download", "storage"),
    ("uninstall", "storage"), ("rollback", "storage"), ("checksum", "storage"),
    ("disk-space", "storage"), ("tray", "desktop"), ("overlay", "desktop"),
    ("hotkey", "platform"), ("shortcut", "platform"),
    ("wake", "audio"), ("diaris", "asr"),
    ("plugin", "plugins"), ("cli", "cli"),
    ("accessibility", "frontend"), ("screen-reader", "frontend"),
    ("keyboard navig", "frontend"), ("theme", "frontend"), ("locale", "frontend"),
    ("settings search", "frontend"), ("preview", "frontend"), ("onboarding", "frontend"),
    ("diagnostics", "frontend"), ("help search", "frontend"),
]

MODEL_MAP = [
    ("shenava", "Shenava (CC-BY-NC-4.0, non-commercial)"),
    ("faster-whisper", "faster-whisper (MIT)"),
    ("vosk", "Vosk (Apache-2.0)"),
    ("whisper", "whisper.cpp (MIT)"),
    ("sherpa", "sherpa-onnx (Apache-2.0)"),
    ("silero", "Silero VAD (MIT)"),
    ("rnnoise", "RNNoise (BSD-3-Clause)"),
    ("webrtc", "WebRTC APM (BSD-3-Clause)"),
    ("openwakeword", "openWakeWord (Apache-2.0)"),
    ("wake", "openWakeWord (Apache-2.0)"),
    ("smart turn", "Smart Turn (BSD-2-Clause)"),
    ("piper", "Piper (voices vary per MODEL_CARD)"),
    ("coqui", "Coqui TTS (MPL-2.0)"),
    ("llama", "llama.cpp (MIT)"),
    ("onnx", "ONNX Runtime (MIT)"),
    ("hazm", "hazm (MIT)"),
    ("dadmatools", "DadmaTools (Apache-2.0)"),
]

PRIVACY_RULES = [
    ("shortcut", "Low — local only"),
    ("network", "Medium — opt-in network"),
    ("download", "Medium — opt-in network"),
    ("updater", "Medium — opt-in network"),
    ("sync", "Medium — opt-in network"),
    ("huggingface", "Medium — opt-in network"),
    ("plugin", "Medium — third-party code (permission-prompted)"),
    ("wake", "Medium — continuous audio (local only)"),
    ("microphone", "Low–Medium — audio in memory (local)"),
    ("audio", "Low–Medium — audio in memory (local)"),
    ("record", "Low–Medium — audio in memory (local)"),
    ("capture", "Low–Medium — audio in memory (local)"),
    ("clipboard", "Low–Medium — text data (local)"),
    ("history", "Low–Medium — text data (local)"),
    ("transcript", "Low–Medium — text data (local)"),
    ("database", "Low–Medium — text data (local)"),
    ("storage", "Low–Medium — text data (local)"),
    ("export", "Low–Medium — text data (local)"),
    ("password", "Low — local only"),
]

PLATFORM_RULES = [
    ("wayland", "Linux (Wayland)"),
    ("windows", "Windows"),
    ("macos", "macOS"), ("apple", "macOS"), ("notari", "macOS"),
    ("appimage", "Linux"), ("flatpak", "Linux"), ("x11", "Linux"),
    ("gnome", "Linux"), ("kde", "Linux"), ("linux", "Linux"),
    ("screen-reader", "All desktop (screen readers)"),
    ("nvda", "All desktop (screen readers)"), ("voiceover", "All desktop (screen readers)"),
    ("orca", "All desktop (screen readers)"),
    ("remote desktop", "All (remote sessions)"),
]

HEADER = """# AtlasStudio — Feature Registry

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
"""


def range_lookup(ranges: list, n: int, default: str) -> str:
    for first, last, value in ranges:
        if first <= n <= last:
            return value
    return default


def match_first(pairs: list, text: str, default: str) -> str:
    low = text.lower()
    for key, value in pairs:
        if key in low:
            return value
    return default


def main() -> int:
    idea = IDEA.read_text(encoding="utf-8")
    blocks = re.split(r"(?m)^(?=## TODO )", idea)
    rows: list[str] = []
    parsed = 0
    for block in blocks:
        m = re.match(r"## TODO (\d+) — (.*?)\n", block)
        if not m:
            continue
        n = int(m.group(1))
        if n < 12:  # TODO 1-10 are docs/contracts, TODO 11 is toolchain setup
            continue
        title = m.group(2).strip()
        am = re.search(r"\* Expected visible result: (.*)", block)
        acceptance = am.group(1).strip() if am else "n/a"
        parsed += 1
        cat = range_lookup(CATS, n, "MISC")
        phase = range_lookup(PHASES, n, "1.0")
        owner = match_first(OWNER_OVERRIDES, title + " " + acceptance, CAT_OWNER[cat])
        model = match_first(MODEL_MAP, title + " " + acceptance, "")
        if not model:
            if "model" in (title + " " + acceptance).lower():
                model = "Any (user-installed, licence-gated)"
            elif any(k in (title + " " + acceptance).lower() for k in ("corpus", "dataset", "fixtures")):
                model = "Local evaluation dataset"
            else:
                model = "None (code only)"
        privacy = match_first(PRIVACY_RULES, title + " " + acceptance, "Low — local only")
        platform = match_first(PLATFORM_RULES, title + " " + acceptance, "Windows · macOS · Linux")
        # sanitise table cells
        title = title.replace("|", "\\|")
        acceptance = acceptance.replace("|", "\\|")
        fid = f"F-{cat}-{n:03d}"
        rows.append(f"| {fid} | {title} | {phase} | {owner} | {platform} | {model} | {privacy} | {acceptance} |")

    # Merge the retired rows back in. They are kept verbatim: an F-ID is a
    # permanent contract, so a row must not change wording after the TODO that
    # produced it is deleted from IDEA.md.
    retired_rows: list[str] = []
    if RETIRED.exists():
        retired_rows = [
            line.rstrip()
            for line in RETIRED.read_text(encoding="utf-8").splitlines()
            if re.match(r"^\| F-[A-Z0-9]+-\d+ \|", line)
        ]

    live_ids = {re.match(r"^\| (F-[A-Z0-9]+-\d+) \|", r).group(1) for r in rows}
    clashes = sorted(
        {re.match(r"^\| (F-[A-Z0-9]+-\d+) \|", r).group(1) for r in retired_rows} & live_ids
    )
    if clashes:
        print(
            "FATAL: these F-IDs are both live in IDEA.md and listed as retired: "
            + ", ".join(clashes),
        )
        return 1

    def fid_num(row: str) -> int:
        return int(re.match(r"^\| F-[A-Z0-9]+-(\d+) \|", row).group(1))

    all_rows = sorted(rows + retired_rows, key=fid_num)
    body = "\n".join(all_rows) + "\n"
    OUT.write_text(HEADER + body, encoding="utf-8")
    print(
        f"parsed {parsed} live TODOs + {len(retired_rows)} retired "
        f"-> {len(all_rows)} feature rows -> {OUT}"
    )
    if len(all_rows) < MIN_ROWS:
        print(f"ERROR: only {len(all_rows)} rows, need >= {MIN_ROWS}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
