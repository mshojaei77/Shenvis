#!/usr/bin/env python3
"""Generate golden parity vectors for the Rust Shenava adapter.

Reference implementation = the validated `.smoke/rizeh-pizeh/smoke_shenava.py`
frontend (schema "visualears-preprocessor-v2-nemo-fbank"). This script emits
JSON fixtures the Rust unit tests assert against, so the Rust fbank/CTC port
cannot silently drift from the Python proof:

  crates/atlasstudio-asr/tests/golden/fbank_<name>.json  (feature-free CI)
  crates/atlasstudio-asr/tests/golden/ctc_<name>.json    (feature-free CI)
  crates/atlasstudio-asr/tests/golden/transcripts.json   (model-gated test)

Usage:
  python scripts/gen_shenava_goldens.py <model_dir> <wav>[:name] [<wav>[:name] ...]
"""
from __future__ import annotations

import json
import sys
import time
import wave
from pathlib import Path

import numpy as np
import onnxruntime as ort

REPO = Path(__file__).resolve().parents[1]
OUT = REPO / "crates" / "atlasstudio-asr" / "tests" / "golden"

N_FFT = 512
WIN_LEN = 400
HOP = 160
N_MELS = 80
PREEMPH = 0.97
CENTER_PAD = 256
FIXED_FRAMES = 2005
LOG_GUARD = 5.960464477539063e-08
SPECIAL_IDS = {0, 1, 2, 3, 4}


def load_wav16k(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as w:
        assert w.getframerate() == 16000, f"{path}: need 16 kHz"
        assert w.getnchannels() == 1, f"{path}: need mono"
        assert w.getsampwidth() == 2, f"{path}: need s16"
        raw = w.readframes(w.getnframes())
    return np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0


def visualears_fbank(x: np.ndarray, mel_filters: np.ndarray) -> tuple[np.ndarray, int]:
    y = np.empty_like(x)
    y[0] = x[0]
    y[1:] = x[1:] - PREEMPH * x[:-1]
    y = np.pad(y, (CENTER_PAD, CENTER_PAD), mode="reflect")
    n_frames = 1 + (len(y) - WIN_LEN) // HOP
    win = np.hanning(WIN_LEN + 1)[:-1].astype(np.float32)
    idx = np.arange(n_frames)[:, None] * HOP + np.arange(WIN_LEN)[None, :]
    frames = y[idx] * win[None, :]
    spec = np.fft.rfft(frames, n=N_FFT, axis=1)
    power = (spec.real**2 + spec.imag**2).astype(np.float32)
    mel = np.log((power @ mel_filters.T) + LOG_GUARD).astype(np.float32)
    usable = min(FIXED_FRAMES, n_frames)
    out = np.zeros((FIXED_FRAMES, N_MELS), dtype=np.float32)
    out[:usable] = mel[:usable]
    return out, usable


def ctc_decode(ids: np.ndarray, tokens: list[str], blank_id: int) -> str:
    out: list[str] = []
    prev = -1
    for tid in ids:
        tid = int(tid)
        if tid == blank_id or tid == prev or tid in SPECIAL_IDS:
            prev = tid
            continue
        prev = tid
        out.append(tokens[tid])
    return "".join(out).replace("\u2581", " ").strip()


def main() -> None:
    if len(sys.argv) < 3:
        print(__doc__)
        raise SystemExit(2)
    model_dir = Path(sys.argv[1])
    onnx = sorted(model_dir.glob("*_embedded.onnx"))
    assert len(onnx) == 1, f"expected 1 embedded onnx in {model_dir}, got {onnx}"
    meta = json.loads((model_dir / "tokens.json").read_text(encoding="utf-8"))
    tokens: list[str] = meta["tokens"]
    blank_id: int = meta["blank_id"]
    mel_filters = np.array(
        json.loads((model_dir / "mel_filters_slaney_80x257.json").read_text(encoding="utf-8")),
        dtype=np.float32,
    )
    assert mel_filters.shape == (N_MELS, 257)

    so = ort.SessionOptions()
    so.inter_op_num_threads = 2
    so.intra_op_num_threads = 4
    sess = ort.InferenceSession(str(onnx[0]), sess_options=so, providers=["CPUExecutionProvider"])

    OUT.mkdir(parents=True, exist_ok=True)
    WAV_OUT = OUT / "wav"
    WAV_OUT.mkdir(parents=True, exist_ok=True)

    # tokens.json travels with the goldens so the CTC test needs no model.
    (OUT / "tokens.json").write_text(
        (model_dir / "tokens.json").read_text(encoding="utf-8"), encoding="utf-8"
    )

    # Sparse mel fixture so the default-CI fbank test needs no model download.
    nz = np.nonzero(mel_filters)
    (OUT / "mel_filters_sparse.json").write_text(
        json.dumps(
            {
                "shape": [N_MELS, 257],
                "source": "mel_filters_slaney_80x257.json",
                "entries": [
                    [int(m), int(k), float(mel_filters[m, k])] for m, k in zip(*nz)
                ],
            },
            indent=1,
        ),
        encoding="utf-8",
    )
    transcripts: dict[str, object] = {
        "generator": "scripts/gen_shenava_goldens.py",
        "onnxruntime": ort.__version__,
        "model_dir": model_dir.name,
        "onnx_file": onnx[0].name,
        "items": {},
    }

    for spec in sys.argv[2:]:
        wav_path, _, name = spec.partition(":")
        wav = Path(wav_path)
        name = name or wav.stem
        x = load_wav16k(wav)
        feat, usable = visualears_fbank(x, mel_filters)

        # The Rust tests read the same bytes, so parity is over identical input.
        (WAV_OUT / wav.name).write_bytes(wav.read_bytes())

        # --- fbank golden: exact rows are enough to catch any pipeline bug ---
        rows = [0, 1, 2, usable // 2, usable - 2, usable - 1]
        fbank_golden = {
            "source_wav": wav.name,
            "num_samples": int(len(x)),
            "usable_frames": int(usable),
            "fixed_frames": FIXED_FRAMES,
            "n_mels": N_MELS,
            "rows": {str(r): [float(v) for v in feat[r]] for r in rows},
            "sum_usable": float(np.sum(feat[:usable], dtype=np.float64)),
            "min_usable": float(np.min(feat[:usable])),
            "max_usable": float(np.max(feat[:usable])),
        }
        (OUT / f"fbank_{name}.json").write_text(
            json.dumps(fbank_golden, ensure_ascii=False, indent=1), encoding="utf-8"
        )

        # --- ONNX + CTC ---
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
        logits_f32 = logits.astype(np.float32)[0]
        n_steps = int(enc_lens[0])
        argmax_ids = logits_f32[:n_steps].argmax(axis=-1)
        hyp = ctc_decode(argmax_ids, tokens, blank_id)

        # --- ctc golden: id sequence -> text, no model needed in CI ---
        (OUT / f"ctc_{name}.json").write_text(
            json.dumps(
                {
                    "source_wav": wav.name,
                    "blank_id": blank_id,
                    "special_ids": sorted(SPECIAL_IDS),
                    "argmax_ids": [int(i) for i in argmax_ids],
                    "expected_text": hyp,
                },
                ensure_ascii=False,
                indent=1,
            ),
            encoding="utf-8",
        )

        transcripts["items"][name] = {  # type: ignore[index]
            "source_wav": wav.name,
            "duration_s": round(len(x) / 16000, 3),
            "usable_frames": int(usable),
            "logits_steps": int(logits_f32.shape[0]),
            "encoded_lengths": n_steps,
            "inference_ms": round(elapsed * 1000, 1),
            "rt_factor": round(elapsed / (len(x) / 16000), 4),
            "raw_transcript": hyp,
        }
        print(f"[{name}] {usable} frames, {n_steps} steps, {elapsed*1000:.0f} ms")
        print(f"  HYP: {hyp}")

    (OUT / "transcripts.json").write_text(
        json.dumps(transcripts, ensure_ascii=False, indent=1), encoding="utf-8"
    )
    print(f"\nwrote goldens to {OUT}")


if __name__ == "__main__":
    main()
