#!/usr/bin/env python3
"""Generate docs/FEATURE_STATUS.md — maps the 100 user-requested features to
immutable F-IDs from docs/FEATURES.md and their implementation status.

Every F-ID referenced is cross-checked against FEATURES.md; the generator
fails if any mapping references a non-existent feature ID (no fabrication).
Empty F-ID lists are allowed only for business-model items (pricing, cloud
sync) that deliberately have no code feature in the registry.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FEATURES = ROOT / "docs" / "FEATURES.md"
OUT = ROOT / "docs" / "FEATURE_STATUS.md"

# user feature # -> (title, [F-IDs], status)
# status: IMPLEMENTED (verified working code this slice), SCAFFOLDED (real
# trait/command/UI surface exists; full behaviour is a later TODO),
# PLANNED (roadmap only), REJECTED (the product contract forbids it, so it will
# never be built — distinct from PLANNED, which promises it eventually).
# NOTE: IDs were mapped semantically against the FEATURES.md descriptions.
MAPPING: dict[int, tuple[str, list[str], str]] = {
    # The unlimited free core is a shipped property, not a roadmap item: there is
    # no quota, licence-key, account or entitlement code anywhere in the tree
    # (BUSINESS_MODEL.md, ratified). Marking it PLANNED implied it was pending.
    1: ("Fully free tier", [], "IMPLEMENTED"),
    2: ("Open source code", ["F-BASE-012", "F-BASE-013"], "IMPLEMENTED"),
    3: ("Completely local/offline processing", ["F-PRIV-198"], "IMPLEMENTED"),
    4: ("No cloud data transfer (privacy)", ["F-PRIV-198", "F-PRIV-259"], "IMPLEMENTED"),
    5: ("Cross-platform (Win/Mac/Linux)", ["F-BASE-012"], "SCAFFOLDED"),
    6: ("Global hotkey support", ["F-DESKTOP-031"], "IMPLEMENTED"),
    7: ("Customizable keyboard shortcuts", ["F-DESKTOP-032"], "SCAFFOLDED"),
    8: ("Push-to-talk (hold) mode", ["F-DESKTOP-033"], "IMPLEMENTED"),
    9: ("Toggle on/off mode", ["F-DESKTOP-034"], "IMPLEMENTED"),
    10: ("Direct paste into any text field", ["F-INS-172", "F-INS-182"], "IMPLEMENTED"),
    11: ("Works in every app (no integrations needed)", ["F-INS-171", "F-INS-172"], "IMPLEMENTED"),
    12: ("Low/sub-second latency", ["F-TEST-266", "F-TEST-267"], "SCAFFOLDED"),
    13: ("Filler word removal (um, uh)", ["F-NLP-143"], "IMPLEMENTED"),
    14: ("Automatic punctuation", ["F-NLP-139", "F-NLP-140"], "IMPLEMENTED"),
    15: ("Grammar correction", ["F-AI-149"], "PLANNED"),
    16: ("Tone adjustment (formal/casual)", ["F-AI-150", "F-AI-151"], "PLANNED"),
    17: ("Multiple tone presets", ["F-AI-150", "F-AI-151", "F-AI-152"], "PLANNED"),
    18: ("Intent detection/modes", ["F-AI-153"], "PLANNED"),
    19: ("100+ language support", ["F-ASR-100"], "PLANNED"),
    20: ("Auto language detection", ["F-ASR-105"], "PLANNED"),
    21: ("Custom vocabulary/dictionary", ["F-NLP-160"], "SCAFFOLDED"),
    22: ("Snippets/expansions (say email -> address)", ["F-NLP-162"], "IMPLEMENTED"),
    23: ("Hands-free/toggle mode", ["F-DESKTOP-034"], "IMPLEMENTED"),
    24: ("Long-session support (20+ min)", ["F-AUD-068"], "IMPLEMENTED"),
    25: ("GPU acceleration", ["F-MODEL-247", "F-ASR-102"], "PLANNED"),
    26: ("Voice Activity Detection (VAD)", ["F-VAD-071", "F-VAD-072", "F-VAD-073"], "IMPLEMENTED"),
    27: ("Multiple model support (Whisper etc.)", ["F-ASR-094", "F-ASR-095", "F-ASR-097", "F-ASR-100"], "SCAFFOLDED"),
    28: ("Model switching", ["F-ASR-093", "F-ASR-096"], "SCAFFOLDED"),
    29: ("Feedback sounds", ["F-UX-202"], "PLANNED"),
    30: ("Audio resampling", ["F-AUD-053"], "IMPLEMENTED"),
    31: ("Real-time transcription preview", ["F-IPC-027", "F-INS-183"], "IMPLEMENTED"),
    32: ("Editing transcribed text before paste", ["F-INS-181", "F-UX-204"], "IMPLEMENTED"),
    33: ("Cloud sync of settings/dictionary", [], "PLANNED"),
    34: ("Team/shared dictionaries", [], "PLANNED"),
    # 35-39: TODO 3 removed paid gating from the core. Subscriptions, purchases,
    # a paid-unlimited tier and a free-plan word limit are not "planned" — the
    # ratified business model forbids them, and 37 is already true.
    35: ("Subscription options", [], "REJECTED"),
    36: ("One-time purchase", [], "REJECTED"),
    37: ("Free forever casual use", [], "IMPLEMENTED"),
    38: ("Unlimited words (paid)", [], "REJECTED"),
    39: ("Word limit on free plan", [], "REJECTED"),
    40: ("Remote desktop compatibility", ["F-INS-193"], "PLANNED"),
    41: ("Built-in audio recorder", ["F-AUD-067"], "SCAFFOLDED"),
    42: ("Export transcripts", ["F-UX-217", "F-UX-218", "F-UX-219", "F-UX-220"], "SCAFFOLDED"),
    43: ("Timestamped transcripts", ["F-UX-221"], "SCAFFOLDED"),
    44: ("Speaker diarization (multiple voices)", ["F-UX-222"], "PLANNED"),
    45: ("Noise cancellation", ["F-AUD-059"], "PLANNED"),
    46: ("Accent handling", ["F-ASR-122"], "PLANNED"),
    47: ("Medical/technical vocabulary packs", ["F-NLP-157", "F-NLP-159"], "PLANNED"),
    48: ("Programming code mode (preserve syntax)", ["F-NLP-169"], "PLANNED"),
    49: ("Math/equation support", ["F-NLP-168"], "PLANNED"),
    50: ("Emoji insertion by voice", ["F-NLP-164"], "PLANNED"),
    51: ("Punctuation commands (period, comma)", ["F-NLP-140"], "IMPLEMENTED"),
    52: ("Formatting commands (new line, bold)", ["F-NLP-165"], "IMPLEMENTED"),
    53: ("Cursor control by voice", ["F-INS-187", "F-INS-188"], "PLANNED"),
    54: ("App/window-specific hotkeys", ["F-INS-185"], "PLANNED"),
    55: ("Minimal resource usage", ["F-MODEL-250", "F-AUD-070"], "SCAFFOLDED"),
    56: ("Battery-friendly mode", ["F-AUD-070"], "PLANNED"),
    57: ("Dark/light theme", ["F-UI-041"], "IMPLEMENTED"),
    58: ("Custom UI themes", ["F-UI-043"], "PLANNED"),
    59: ("Settings export/import", ["F-UX-215", "F-UX-216"], "SCAFFOLDED"),
    60: ("Auto-start on boot", ["F-DESKTOP-037"], "PLANNED"),
    61: ("Tray icon/minimal UI", ["F-DESKTOP-028", "F-DESKTOP-029"], "IMPLEMENTED"),
    62: ("Global accessibility integration", ["F-UI-042"], "PLANNED"),
    63: ("Screen reader compatibility", ["F-UI-042"], "PLANNED"),
    64: ("High accuracy Whisper models", ["F-ASR-098", "F-ASR-099"], "SCAFFOLDED"),
    65: ("Faster lighter models option", ["F-ASR-100", "F-ASR-101"], "SCAFFOLDED"),
    66: ("Quantized models for speed", ["F-MODEL-248"], "SCAFFOLDED"),
    # 67 stays SCAFFOLDED: the download manager works (F-MODEL-239), but
    # "offline" in the user's phrasing means an air-gapped / manual-import path,
    # which does not exist yet.
    67: ("Offline model downloads", ["F-MODEL-239"], "SCAFFOLDED"),
    68: ("Model manager", ["F-MODEL-239", "F-MODEL-242"], "IMPLEMENTED"),
    69: ("Update notifications", ["F-MODEL-243"], "PLANNED"),
    70: ("Auto-updates", ["F-REL-279"], "PLANNED"),
    71: ("Error logging", ["F-PRIV-261"], "SCAFFOLDED"),
    72: ("Feedback/report issue button", ["F-REL-285"], "PLANNED"),
    73: ("Community contributions welcome", ["F-REL-282"], "IMPLEMENTED"),
    74: ("Extensible via plugins", ["F-PLUGIN-251", "F-PLUGIN-252"], "SCAFFOLDED"),
    75: ("API for developers", ["F-API-257", "F-PLUGIN-255"], "SCAFFOLDED"),
    76: ("CLI version", ["F-CLI-256"], "IMPLEMENTED"),
    77: ("Mobile companion app", ["F-API-258"], "PLANNED"),
    78: ("Cross-device sync", [], "PLANNED"),
    79: ("Voice commands for actions", ["F-INS-191", "F-INS-192", "F-WAKE-086"], "SCAFFOLDED"),
    80: ("AI rewrite/expansion", ["F-AI-148", "F-AI-153"], "PLANNED"),
    81: ("Summarization of dictation", ["F-AI-154"], "PLANNED"),
    82: ("Translation while dictating", ["F-ASR-108", "F-AI-155"], "PLANNED"),
    83: ("Multi-language mixing", ["F-ASR-106", "F-ASR-107"], "PLANNED"),
    84: ("Profanity filter (optional)", ["F-NLP-156"], "PLANNED"),
    85: ("Secure encryption for local data", ["F-UX-214"], "PLANNED"),
    86: ("No telemetry/tracking", ["F-PRIV-259", "F-PRIV-260"], "IMPLEMENTED"),
    87: ("Privacy policy transparency", ["F-REL-281"], "PLANNED"),
    88: ("Works without internet", ["F-PRIV-198"], "IMPLEMENTED"),
    89: ("Partial internet optional features", ["F-PRIV-198"], "PLANNED"),
    90: ("Keyboard-only navigation", ["F-UX-199"], "SCAFFOLDED"),
    91: ("Mouse-free operation", ["F-DESKTOP-031", "F-DESKTOP-033"], "IMPLEMENTED"),
    92: ("High-contrast accessibility", ["F-UI-042"], "PLANNED"),
    93: ("Font size scaling", ["F-UI-043"], "PLANNED"),
    94: ("Voice feedback (read back text)", ["F-TTS-232"], "SCAFFOLDED"),
    95: ("Confidence scores on transcription", ["F-ASR-112", "F-UX-205"], "SCAFFOLDED"),
    96: ("Alternative suggestions", ["F-ASR-113", "F-UX-206"], "PLANNED"),
    97: ("Undo last dictation", ["F-DESKTOP-036", "F-INS-190"], "IMPLEMENTED"),
    98: ("History of recent dictations", ["F-UX-207", "F-UX-212"], "IMPLEMENTED"),
    99: ("Searchable settings", ["F-UI-045"], "IMPLEMENTED"),
    100: ("One-tool simplicity / advanced mode", ["F-UX-199", "F-UX-200"], "SCAFFOLDED"),
}

STATUSES = ("IMPLEMENTED", "SCAFFOLDED", "PLANNED", "REJECTED")

# Features with deliberately empty F-ID lists and why (business model /
# design decisions that contradict the local-only, no-account core).
EMPTY_NOTES: dict[int, str] = {
    1: "Shipped property: no quota, licence-key or account code exists (BUSINESS_MODEL.md).",
    33: "Conflicts with the local-only, no-cloud core (ADR-0005); no F-ID exists.",
    34: "Conflicts with the local-only, no-account core; no F-ID exists.",
    35: "Rejected by the ratified business model: funding is donations, support, packaging, sponsorship.",
    36: "Rejected: the core is free and unlimited; any paid offering must be a separate product.",
    37: "Already true — the free core has no session, time or word cap.",
    38: "Rejected: there is no paid-unlimited tier because the free core is unlimited.",
    39: "Rejected: no word limit exists to gate.",
    78: "Conflicts with the local-only, no-cloud core (ADR-0005); no F-ID exists.",
}


def load_feature_ids() -> set[str]:
    text = FEATURES.read_text(encoding="utf-8")
    return set(re.findall(r"F-[A-Z]+-\d+", text))


def main() -> int:
    if not FEATURES.exists():
        print(f"FATAL: {FEATURES} not found", file=sys.stderr)
        return 1
    known = load_feature_ids()
    missing: list[str] = []
    bad_status: list[str] = []
    for num, (_title, ids, status) in MAPPING.items():
        if status not in STATUSES:
            bad_status.append(f"#{num} -> {status}")
        for fid in ids:
            if fid not in known:
                missing.append(f"#{num} -> {fid}")
    if bad_status:
        # A typo previously reached `counts[status] += 1` and died with a bare
        # KeyError; fail with the offending row instead.
        print("FATAL: unknown status values:", file=sys.stderr)
        for b in bad_status:
            print(f"  {b}", file=sys.stderr)
        return 1
    if missing:
        print("FATAL: mappings reference unknown F-IDs:", file=sys.stderr)
        for m in missing:
            print(f"  {m}", file=sys.stderr)
        return 1

    counts = {"IMPLEMENTED": 0, "SCAFFOLDED": 0, "PLANNED": 0, "REJECTED": 0}
    lines: list[str] = [
        "# AtlasStudio — Feature Status Map",
        "",
        "**Version 1.0. Status: generated (TODO 10, build session 2026-08-02).**",
        "",
        "Maps the 100 features requested at the 2026-08-02 build session to their",
        "immutable feature IDs (`F-<CAT>-<NNN>` from `FEATURES.md`) and the",
        "implementation status in the foundation slice:",
        "",
        "- **IMPLEMENTED** — working code, verified (cargo tests, live app)",
        "- **SCAFFOLDED** — real trait/command/UI surface exists; engine, model or",
        "  full behaviour behind it is a later TODO",
        "- **PLANNED** — roadmap only (IDEA.md TODO exists)",
        "- **REJECTED** — the product contract forbids it; it will not be built",
        "",
        "Generated by `scripts/gen_feature_status.py`; every F-ID referenced is",
        "cross-checked against `FEATURES.md` at generation time. F-IDs with no",
        "entry (pricing, cloud sync) are business-model decisions with no code",
        "feature — noted in the table.",
        "",
        "| # | Feature | F-IDs | Status |",
        "|---|---------|-------|--------|",
    ]
    for num in sorted(MAPPING):
        title, ids, status = MAPPING[num]
        counts[status] += 1
        id_col = ", ".join(ids) if ids else "—"
        note = EMPTY_NOTES.get(num, "")
        if note:
            title = f"{title} <sup>{note}</sup>"
        lines.append(f"| {num} | {title} | {id_col} | {status} |")

    lines += [
        "",
        "## Totals",
        "",
        "| Status | Count |",
        "|--------|-------|",
        f"| IMPLEMENTED | {counts['IMPLEMENTED']} |",
        f"| SCAFFOLDED | {counts['SCAFFOLDED']} |",
        f"| PLANNED | {counts['PLANNED']} |",
        f"| REJECTED | {counts['REJECTED']} |",
        f"| **Total** | **{sum(counts.values())}** |",
        "",
        "Implemented features cover the audio pipeline, Persian text pipeline,",
        "IPC contract, tray/hotkeys, history storage, and the CLI (TODOs 12–172).",
        "Remaining ID-space (173–286) is scaffolded or planned.",
        "",
    ]
    OUT.write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {OUT} ({len(MAPPING)} features, {sum(counts.values())} total)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
