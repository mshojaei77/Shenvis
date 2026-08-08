#!/usr/bin/env python3
"""Generate Silero VAD probability goldens for the Rust parity tests.

Mirrors the official wrapper (snakers4/silero-vad `OnnxWrapper.__call__`) exactly:

  * 16 kHz mono f32 input, fixed 512-sample frames;
  * a 64-sample **context** (tail of the previous frame) is prepended, so the
    graph sees 576 samples — feeding the bare 512 silently produces wrong
    probabilities;
  * recurrent `state` is `[2, 1, 128]`, zeroed per independent stream.

Writes tests/golden/silero/<case>.json plus small WAV fixtures. Probabilities
are asserted with a tolerance in Rust, never exact float equality.

Usage:
  python scripts/gen_silero_goldens.py <silero_vad_16k_op15.onnx> [speech.wav]
"""
from __future__ import annotations

import hashlib
import json
import sys
import wave
from pathlib import Path

import numpy as np
import onnxruntime as ort

REPO = Path(__file__).resolve().parents[1]
OUT = REPO / "crates" / "atlasstudio-audio" / "tests" / "golden" / "silero"

SAMPLE_RATE = 16_000
FRAME = 512
CONTEXT = 64
STATE_SHAPE = (2, 1, 128)


def load_wav16k(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as w:
        assert w.getframerate() == SAMPLE_RATE, f"{path}: need 16 kHz"
        assert w.getnchannels() == 1, f"{path}: need mono"
        assert w.getsampwidth() == 2, f"{path}: need s16"
        raw = w.readframes(w.getnframes())
    return np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0


def write_wav16k(path: Path, samples: np.ndarray) -> None:
    clipped = np.clip(samples, -1.0, 1.0)
    pcm = (clipped * 32767.0).astype(np.int16)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SAMPLE_RATE)
        w.writeframes(pcm.tobytes())


class Silero:
    """Streaming Silero, faithful to the official wrapper."""

    def __init__(self, model: Path):
        so = ort.SessionOptions()
        so.log_severity_level = 3
        self.session = ort.InferenceSession(
            str(model), sess_options=so, providers=["CPUExecutionProvider"]
        )
        self.reset()

    def reset(self) -> None:
        self.state = np.zeros(STATE_SHAPE, dtype=np.float32)
        self.context = np.zeros((1, CONTEXT), dtype=np.float32)

    def probability(self, frame: np.ndarray) -> float:
        assert frame.shape == (FRAME,), f"frame must be {FRAME} samples"
        inp = np.concatenate([self.context, frame[None].astype(np.float32)], axis=1)
        out, self.state = self.session.run(
            None,
            {
                "input": inp,
                "state": self.state,
                "sr": np.array(SAMPLE_RATE, dtype=np.int64),
            },
        )
        self.context = inp[:, -CONTEXT:]
        return float(out[0][0])

    def probabilities(self, samples: np.ndarray) -> list[float]:
        out = []
        for i in range(0, len(samples) - FRAME + 1, FRAME):
            out.append(self.probability(samples[i : i + FRAME]))
        return out


# --- synthetic signals (deterministic, so the goldens are reproducible) -------


def silence(n_frames: int) -> np.ndarray:
    return np.zeros(n_frames * FRAME, dtype=np.float32)


def fan_noise(n_frames: int, seed: int = 7) -> np.ndarray:
    """Broadband low-frequency rumble: steady, non-speech."""
    rng = np.random.default_rng(seed)
    n = n_frames * FRAME
    white = rng.standard_normal(n).astype(np.float32)
    # One-pole low pass ~ fan/HVAC rumble.
    out = np.empty(n, dtype=np.float32)
    acc = 0.0
    for i, v in enumerate(white):
        acc = 0.995 * acc + 0.005 * v
        out[i] = acc
    peak = np.abs(out).max() or 1.0
    return (out / peak * 0.08).astype(np.float32)


def keyboard_noise(n_frames: int, seed: int = 11) -> np.ndarray:
    """Sparse sharp transients: impulsive, non-speech."""
    rng = np.random.default_rng(seed)
    n = n_frames * FRAME
    out = np.zeros(n, dtype=np.float32)
    for start in range(300, n - 400, 1700):
        length = 220
        env = np.exp(-np.linspace(0, 7, length)).astype(np.float32)
        click = rng.standard_normal(length).astype(np.float32) * env * 0.35
        out[start : start + length] += click
    return out


def main() -> None:
    if len(sys.argv) < 2:
        print(__doc__)
        raise SystemExit(2)
    model = Path(sys.argv[1])
    speech_wav = Path(
        sys.argv[2]
        if len(sys.argv) > 2
        else REPO / "crates/atlasstudio-asr/tests/golden/wav/test2_16k.wav"
    )

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "wav").mkdir(parents=True, exist_ok=True)

    digest = hashlib.sha256(model.read_bytes()).hexdigest()
    vad = Silero(model)

    speech = load_wav16k(speech_wav)
    # Keep fixtures small: 24 frames (~0.77 s) is enough to cross the threshold.
    speech_head = speech[: 24 * FRAME]

    cases: dict[str, np.ndarray] = {
        "silence": silence(12),
        "speech": speech_head,
        "fan_noise": fan_noise(12),
        "keyboard_noise": keyboard_noise(12),
        # Speech starting part-way through a frame: 6 frames of silence, then
        # speech offset by 200 samples so onset is mid-frame.
        "speech_mid_frame": np.concatenate(
            [silence(6), speech[200 : 200 + 18 * FRAME]]
        ).astype(np.float32),
    }

    manifest: dict[str, object] = {
        "generator": "scripts/gen_silero_goldens.py",
        "onnxruntime": ort.__version__,
        "model_file": model.name,
        "model_sha256": digest,
        "frame_samples": FRAME,
        "context_samples": CONTEXT,
        "sample_rate": SAMPLE_RATE,
        "cases": {},
    }

    for name, samples in cases.items():
        wav_name = f"{name}.wav"
        write_wav16k(OUT / "wav" / wav_name, samples)
        # Re-read so Rust and Python consume byte-identical s16 data.
        reread = load_wav16k(OUT / "wav" / wav_name)
        vad.reset()
        probs = vad.probabilities(reread)
        manifest["cases"][name] = {  # type: ignore[index]
            "wav": wav_name,
            "num_samples": int(len(reread)),
            "probabilities": [round(p, 6) for p in probs],
            "max": round(max(probs), 6),
            "min": round(min(probs), 6),
        }
        print(f"[{name}] {len(probs)} frames, max={max(probs):.4f} min={min(probs):.4f}")

    # State isolation: the same audio must yield the same probabilities after a
    # reset. Without reset the recurrent state leaks across recordings.
    vad.reset()
    first = vad.probabilities(load_wav16k(OUT / "wav" / "speech.wav"))
    vad.reset()
    second = vad.probabilities(load_wav16k(OUT / "wav" / "speech.wav"))
    no_reset = vad.probabilities(load_wav16k(OUT / "wav" / "speech.wav"))
    manifest["reset_isolation"] = {
        "wav": "speech.wav",
        "first": [round(p, 6) for p in first],
        "after_reset": [round(p, 6) for p in second],
        "without_reset": [round(p, 6) for p in no_reset],
        "identical_after_reset": first == second,
    }
    print(f"reset isolation: identical_after_reset={first == second}")

    (OUT / "probabilities.json").write_text(
        json.dumps(manifest, indent=1), encoding="utf-8"
    )
    print(f"\nwrote goldens to {OUT}")


if __name__ == "__main__":
    main()
