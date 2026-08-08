#!/usr/bin/env python3
"""Persian ASR evaluation harness (#290).

Runs all three Shenava models (Rizeh, Koochik, Rizeh-Pizeh) over the corpus
manifest produced by build_persian_corpus.py, computing per-clip:
  - raw + normalised WER/CER            (fa_scoring.wer_report)
  - critical-term pass rates            (fa_keywords.keyword_pass_rate)
  - inference latency + RTF             (first-partial emulation + final)

Outputs benchmarks/accuracy.json + benchmarks/shenava_<size>.json shaped per
the persian-asr-evaluation skill's report format.

First-partial latency methodology (documented, deterministic):
  - "final": full-clip inference wall time.
  - "first-partial": time to decode the first stable prefix. Emulated by
    running inference on the first 25% of frames and reporting the time;
    a real engine would emit a partial at its first chunk boundary. Label
    says emulated_partial_25pct so nobody misreads it as a measured engine
    event.
Hardware tier: detected once; low/mid/high classification documented in
report. Runs accept --threads to emulate lower tiers (pin intra-op threads).
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np
import onnxruntime as ort

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fa_keywords import keyword_pass_rate  # noqa: E402
from fa_scoring import wer_report  # noqa: E402
from gen_shenava_goldens import ctc_decode, load_wav16k, visualears_fbank  # noqa: E402

ROOT = Path(r"C:\AgentDesktop\290-persian-eval-matrix")
CORPUS = ROOT / "corpus"
MODELS = ROOT / "models"
OUT = ROOT / "benchmarks"

MODEL_ORDER = ["Shenava-Rizeh-v1.0", "Shenava-Koochik-v1.0", "Shenava-Rizeh-Pizeh-v1.0"]

# emulated partial window: first 25% of usable frames
PARTIAL_FRAC = 0.25


def load_model(model_dir: Path):
    onnx = sorted(model_dir.glob("*_embedded.onnx"))
    assert len(onnx) == 1, f"{model_dir}: expected 1 embedded onnx, got {onnx}"
    meta = json.loads((model_dir / "tokens.json").read_text(encoding="utf-8"))
    mel = np.array(
        json.loads(
            (model_dir / "mel_filters_slaney_80x257.json").read_text(encoding="utf-8")
        ),
        dtype=np.float32,
    )
    so = ort.SessionOptions()
    so.inter_op_num_threads = 2
    so.intra_op_num_threads = args.threads
    sess = ort.InferenceSession(
        str(onnx[0]), sess_options=so, providers=["CPUExecutionProvider"]
    )
    return sess, meta["tokens"], meta["blank_id"], mel


def infer(sess, tokens, blank_id, mel, x: np.ndarray, frames: int | None = None):
    """Run full_io inference; returns (hyp, logits_steps, elapsed_s)."""
    feat, usable = visualears_fbank(x, mel)
    if frames is not None:
        usable = min(usable, frames)
        if usable < 1:
            usable = 1
        feat = feat[:usable]
        feat = np.pad(feat, ((0, 2005 - usable), (0, 0)))
    inp = feat.T[None].astype(np.float16)
    t0 = time.perf_counter()
    logits, enc_lens = sess.run(
        None,
        {
            "processed_signal": inp,
            "processed_signal_length": np.array([usable], dtype=np.int64),
        },
    )
    elapsed = time.perf_counter() - t0
    steps = int(enc_lens[0])
    logits_f32 = logits.astype(np.float32)[0]
    argmax_ids = logits_f32[:steps].argmax(axis=-1)
    hyp = ctc_decode(argmax_ids, tokens, blank_id)
    return hyp, steps, elapsed


def detect_tier() -> str:
    import os

    nproc = os.cpu_count() or 1
    if nproc <= 4:
        return "low"
    if nproc <= 12:
        return "mid"
    return "high"


def main() -> None:
    global args
    ap = argparse.ArgumentParser()
    ap.add_argument("--threads", type=int, default=4, help="ORT intra-op threads")
    ap.add_argument("--tier", choices=["low", "mid", "high"], default=None)
    ap.add_argument("--models", nargs="*", default=MODEL_ORDER)
    ap.add_argument("--limit", type=int, default=0, help="cap clips (0=all)")
    args = ap.parse_args()

    tier = args.tier or detect_tier()
    OUT.mkdir(parents=True, exist_ok=True)

    # --- corpus ---
    manifest_path = CORPUS / "manifest.jsonl"
    if not manifest_path.exists():
        print("manifest missing; run build_persian_corpus.py first", file=sys.stderr)
        raise SystemExit(2)
    rows = [
        json.loads(line)
        for line in manifest_path.read_text(encoding="utf-8").splitlines()
    ]
    if args.limit:
        rows = rows[: args.limit]
    print(f"corpus: {len(rows)} clips")

    # --- models ---
    sessions = {}
    for name in args.models:
        mdir = MODELS / name
        if not mdir.exists():
            print(f"model missing: {mdir}", file=sys.stderr)
            continue
        sess, tokens, blank, mel = load_model(mdir)
        sessions[name] = (sess, tokens, blank, mel)
        print(f"model ready: {name}")

    if not sessions:
        print("no models loaded", file=sys.stderr)
        raise SystemExit(2)

    # --- run ---
    per_model: dict[str, dict] = {}
    for name, (sess, tokens, blank, mel) in sessions.items():
        clips_out = []
        lat_final, lat_partial, rtf = [], [], []
        for i, row in enumerate(rows):
            wav_path = CORPUS / row["wav"]
            x = load_wav16k(wav_path)
            ref = row["reference"]

            hyp, steps, elapsed = infer(sess, tokens, blank, mel, x)
            # emulated first partial on 25% of frames
            feat_full, usable_full = visualears_fbank(x, mel)
            p_frames = max(1, int(usable_full * PARTIAL_FRAC))
            _, _, p_elapsed = infer(sess, tokens, blank, mel, x, frames=p_frames)

            wr = wer_report(ref, hyp)
            kw = keyword_pass_rate(ref, hyp)
            dur = len(x) / 16000
            lat_final.append(elapsed)
            lat_partial.append(p_elapsed)
            rtf.append(elapsed / dur if dur > 0 else 0.0)

            clips_out.append(
                {
                    "id": row["id"],
                    "groups": row["groups"],
                    "noise": row["noise"],
                    "accent": row.get("accent", ""),
                    "age": row.get("age", ""),
                    "gender": row.get("gender", ""),
                    "licence": row.get("licence", ""),
                    "source": row.get("source", ""),
                    "duration_s": dur,
                    "reference": ref,
                    "hypothesis": hyp,
                    **wr,
                    "keywords": kw,
                    "latency_final_ms": round(elapsed * 1000, 1),
                    "latency_partial_ms": round(p_elapsed * 1000, 1),
                    "rtf": round(rtf[-1], 4),
                }
            )
            if (i + 1) % 25 == 0:
                print(f"  [{name}] {i+1}/{len(rows)}")

        per_model[name] = clips_out
        print(f"done: {name} ({len(clips_out)} clips)")

    # --- aggregate ---
    def _avg(vals):
        return round(float(np.mean(vals)), 4) if vals else None

    def _pct(vals, p):
        return round(float(np.percentile(vals, p)), 1) if vals else None

    reports = {}
    for name, clips in per_model.items():
        # overall
        agg = {
            "wer_raw": _avg([c["wer_raw"] for c in clips]),
            "wer_norm": _avg([c["wer_norm"] for c in clips]),
            "cer_raw": _avg([c["cer_raw"] for c in clips]),
            "cer_norm": _avg([c["cer_norm"] for c in clips]),
            "kw_names": _avg([c["keywords"]["names"] for c in clips if c["keywords"]["names"] is not None]),
            "kw_numbers": _avg([c["keywords"]["numbers"] for c in clips if c["keywords"]["numbers"] is not None]),
            "kw_dates": _avg([c["keywords"]["dates"] for c in clips if c["keywords"]["dates"] is not None]),
            "kw_amounts": _avg([c["keywords"]["amounts"] for c in clips if c["keywords"]["amounts"] is not None]),
            "kw_negation": _avg([c["keywords"]["negation"] for c in clips if c["keywords"]["negation"] is not None]),
            "latency_final_ms_p50": _pct([c["latency_final_ms"] for c in clips], 50),
            "latency_final_ms_p95": _pct([c["latency_final_ms"] for c in clips], 95),
            "latency_partial_ms_p50": _pct([c["latency_partial_ms"] for c in clips], 50),
            "latency_partial_ms_p95": _pct([c["latency_partial_ms"] for c in clips], 95),
            "rtf_p50": _pct([c["rtf"] for c in clips], 50),
            "clips": len(clips),
        }
        # per-group subsets
        subsets = {}
        grp_clips = defaultdict(list)
        for c in clips:
            for g in c["groups"]:
                grp_clips[g].append(c)
        for g, gcs in grp_clips.items():
            subsets[g] = {
                "clips": len(gcs),
                "wer_raw": _avg([c["wer_raw"] for c in gcs]),
                "wer_norm": _avg([c["wer_norm"] for c in gcs]),
                "cer_raw": _avg([c["cer_raw"] for c in gcs]),
                "cer_norm": _avg([c["cer_norm"] for c in gcs]),
            }
        # accent & age breakdown (groups with data)
        accent_agg = defaultdict(list)
        for c in clips:
            if c["accent"]:
                accent_agg[c["accent"]].append(c)
        age_agg = defaultdict(list)
        for c in clips:
            if c["age"]:
                age_agg[c["age"]].append(c)

        reports[name] = {
            "engine": "shenava",
            "model_id": name,
            "hardware_tier": tier,
            "threads": args.threads,
            "wer": {"raw": agg["wer_raw"], "normalised": agg["wer_norm"]},
            "cer": {"raw": agg["cer_raw"], "normalised": agg["cer_norm"]},
            "keyword_preserved": {
                "names": agg["kw_names"],
                "numbers": agg["kw_numbers"],
                "dates": agg["kw_dates"],
                "amounts": agg["kw_amounts"],
                "negation": agg["kw_negation"],
            },
            "latency": {
                "final_ms": {"p50": agg["latency_final_ms_p50"], "p95": agg["latency_final_ms_p95"]},
                "partial_ms": {"p50": agg["latency_partial_ms_p50"], "p95": agg["latency_partial_ms_p95"]},
                "partial_method": "emulated_25pct_frames",
                "rtf_p50": agg["rtf_p50"],
            },
            "subsets": subsets,
            "accent_wer_norm": {k: _avg([c["wer_norm"] for c in v]) for k, v in accent_agg.items()},
            "age_wer_norm": {k: _avg([c["wer_norm"] for c in v]) for k, v in age_agg.items()},
            "dataset": {
                "name": "atlasstudio-fa-eval-290",
                "clips": len(clips),
                "licences": sorted({c["licence"] for c in clips}),
                "provenance": "see corpus/manifest.jsonl",
            },
        }

    # write per-model clip detail + summary
    for name, clips in per_model.items():
        (OUT / f"clips_{name}.jsonl").write_text(
            "\n".join(json.dumps(c, ensure_ascii=False) for c in clips),
            encoding="utf-8",
        )
    (OUT / "accuracy.json").write_text(
        json.dumps(reports, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print("\nwrote benchmarks/accuracy.json")
    for name, r in reports.items():
        print(
            f"  {name}: WER {r['wer']['raw']:.3f}/{r['wer']['normalised']:.3f}  "
            f"CER {r['cer']['raw']:.3f}/{r['cer']['normalised']:.3f}  "
            f"kw names {r['keyword_preserved']['names']}  "
            f"final p50 {r['latency']['final_ms']['p50']}ms"
        )


if __name__ == "__main__":
    main()