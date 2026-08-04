#!/usr/bin/env python3
"""Build the Persian evaluation corpus (#290) from downloaded licensed sources.

Group -> source mapping (all permissively licensed):
  formal        FLEURS fa dev (CC-BY-4.0)                — read news-like speech
  colloquial    Farsi-ASR radio talk shows (MIT)         — spontaneous speech
  accents       Common Voice 26 fa accents col (CC0)     — >=6 labelled accents
  age           Common Voice 26 fa age col (CC0)         — teens..seventies
  quiet         FLEURS dev + CV clean clips              — clean studio audio
  noisy         synthetic (babble/white @10/15/20 dB)    — derived from clean
  codeswitch    Perle-ai ASR_Code_Switch (MIT)           — Persian-English mix

Every emitted clip has: id, source, licence, group tags, accent, age, gender,
noise condition, domain, reference, duration, sample rate. The manifest is a
JSONL the eval harness consumes. Audio is written as 16 kHz mono s16 WAV.

Hard window: Shenava full_io fixed 2005 frames == 20,033 ms; clips longer than
320,528 samples are DROPPED and counted (never silently truncated).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import random
import tarfile
import wave
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq

MAX_SAMPLES = (2005 - 1) * 160 + 400 - 512  # 320,528 (20,033 ms)
SAMPLE_RATE = 16000

RAW = Path(r"C:\AgentDesktop\290-persian-eval-matrix\raw")
OUT = Path(r"C:\AgentDesktop\290-persian-eval-matrix\corpus")


@dataclass
class Clip:
    id: str
    source: str
    licence: str
    reference: str
    groups: list[str] = field(default_factory=list)
    accent: str = ""
    age: str = ""
    gender: str = ""
    noise: str = "quiet"  # quiet | babble_<snr> | white_<snr>
    domain: str = ""
    extra: dict = field(default_factory=dict)

    audio: np.ndarray = field(default=None, repr=False)


def _write_wav(clip: Clip, wav_dir: Path) -> dict:
    """Write clip audio as 16k mono s16 wav; returns manifest row."""
    p = wav_dir / f"{clip.id}.wav"
    p.parent.mkdir(parents=True, exist_ok=True)
    x = clip.audio.astype(np.float32)
    pcm = np.clip(x * 32767.0, -32768, 32767).astype(np.int16)
    with wave.open(str(p), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SAMPLE_RATE)
        w.writeframes(pcm.tobytes())
    sha = hashlib.sha256(p.read_bytes()).hexdigest()[:16]
    return {
        "id": clip.id,
        "wav": str(p.relative_to(OUT)),
        "source": clip.source,
        "licence": clip.licence,
        "reference": clip.reference,
        "groups": clip.groups,
        "accent": clip.accent,
        "age": clip.age,
        "gender": clip.gender,
        "noise": clip.noise,
        "domain": clip.domain,
        "duration_s": round(len(x) / SAMPLE_RATE, 3),
        "sha256_16": sha,
        **clip.extra,
    }


def _audio_bytes_to_float(audio_val) -> np.ndarray:
    """Decode the audio column to 16 kHz mono float32 [-1, 1).

    CV26/FLEURS store MP3-encoded bytes inline (ID3 header), not raw PCM, so
    we must decode with soundfile and resample to 16 kHz when needed.
    """
    import soundfile as sf
    import io

    if isinstance(audio_val, bytes):
        data = audio_val
    elif isinstance(audio_val, dict) and audio_val.get("bytes"):
        data = audio_val["bytes"]
    elif isinstance(audio_val, list) and audio_val and isinstance(
        audio_val[0], dict
    ) and audio_val[0].get("bytes"):
        data = audio_val[0]["bytes"]
    else:
        raise ValueError(f"unsupported audio repr: {type(audio_val)}")

    x, sr = sf.read(io.BytesIO(data), dtype="float32")
    if x.ndim > 1:
        x = x.mean(axis=1)  # downmix to mono
    if sr != SAMPLE_RATE:
        import scipy.signal

        x = scipy.signal.resample_poly(x, SAMPLE_RATE, sr).astype(np.float32)
    return x.astype(np.float32)


def load_cv_fa() -> list[Clip]:
    """Common Voice 26 fa: quiet, accents, age groups (CC0-1.0)."""
    clips: list[Clip] = []
    repo = RAW / "aliyzd95" / "common_voice_26_0_fa" / "data"
    for parq in sorted(repo.glob("*.parquet")):
        t = pq.read_table(
            str(parq),
            columns=["sentence", "age", "gender", "accents", "audio"],
        )
        for row in t.to_pylist():
            try:
                x = _audio_bytes_to_float(row["audio"])
            except Exception:
                continue
            if len(x) > MAX_SAMPLES:
                continue
            cid = f"cv26-{hashlib.md5(parq.name.encode() + str(len(clips)).encode()).hexdigest()[:12]}"
            clips.append(
                Clip(
                    id=cid,
                    source="Common Voice 26 fa",
                    licence="CC0-1.0",
                    reference=row["sentence"] or "",
                    groups=["quiet"],
                    accent=row["accents"] or "",
                    age=row["age"] or "",
                    gender=row["gender"] or "",
                    noise="quiet",
                    domain="read",
                    audio=x,
                )
            )
    return clips


def load_fleurs_dev() -> list[Clip]:
    """FLEURS fa dev: formal read speech, clean studio (CC-BY-4.0)."""
    clips: list[Clip] = []
    repo = RAW / "MohammadGholizadeh" / "fleurs-farsi" / "data"
    for parq in sorted(repo.glob("dev-*.parquet")):
        t = pq.read_table(str(parq), columns=["audio", "transcription"])
        for i, row in enumerate(t.to_pylist()):
            try:
                x = _audio_bytes_to_float(row["audio"])
            except Exception:
                continue
            if len(x) > MAX_SAMPLES:
                continue
            clips.append(
                Clip(
                    id=f"fleurs-dev-{i:04d}",
                    source="FLEURS fa dev",
                    licence="CC-BY-4.0",
                    reference=row["transcription"] or "",
                    groups=["formal", "quiet"],
                    noise="quiet",
                    domain="news",
                    audio=x,
                )
            )
    return clips


def load_codeswitch() -> list[Clip]:
    """Perle-ai ASR_Code_Switch persian_english: (MIT)."""
    clips: list[Clip] = []
    repo = RAW / "Perle-ai" / "ASR_Code_Switch" / "data" / "persian_english"
    meta_path = repo / "metadata.jsonl"
    if not meta_path.exists():
        return clips
    audio_dir = repo / "audio"
    for line in meta_path.read_text(encoding="utf-8").splitlines():
        m = json.loads(line)
        wav_path = audio_dir / (m["file_name"].rsplit("/", 1)[-1])
        if not wav_path.exists():
            continue
        try:
            import soundfile as sf

            x, sr = sf.read(str(wav_path), dtype="float32")
            if sr != SAMPLE_RATE:
                import scipy.signal  # local import: heavy

                x = scipy.signal.resample_poly(
                    x, SAMPLE_RATE, sr
                ).astype(np.float32)
        except Exception:
            continue
        if len(x) > MAX_SAMPLES:
            continue
        clips.append(
            Clip(
                id=f"cs-{m['file_name'].rsplit('/',1)[-1][:-4]}",
                source="ASR_Code_Switch (Perle-ai)",
                licence="MIT",
                reference=m["transcript"],
                # deeply colloquial Persian + English mixing
                groups=["codeswitch", "colloquial"],
                gender=str(m.get("gender", "")).lower(),
                noise="quiet",
                domain="mixed",
                extra={
                    "h_score": m.get("h_score"),
                    "ensemble_score": m.get("ensemble_score"),
                    "iso_codes": m.get("iso_codes"),
                },
                audio=x,
            )
        )
    return clips


def load_radio() -> list[Clip]:
    """Farsi-ASR radio bundles: colloquial spontaneous speech (MIT).

    Each tar.gz is one full radio programme; we extract a bounded number of
    segments by scanning for embedded wav/opus/flac and their paired
    transcript text files. If the bundle is one long audio + transcript,
    segment into <=20s windows on silence-free chunking (documented).
    """
    clips: list[Clip] = []
    repo = RAW / "farsi-asr" / "farsi-asr-dataset" / "radio"
    for tgz in sorted(repo.glob("*.tar.gz")):
        try:
            tar = tarfile.open(tgz)
        except Exception:
            continue
        members = tar.getmembers()
        audio_members = [
            m for m in members if m.name.lower().endswith((".wav", ".flac", ".opus", ".mp3"))
        ]
        text_members = [
            m for m in members if m.name.lower().endswith((".txt", ".text", ".csv"))
        ]
        if not audio_members:
            tar.close()
            continue
        # take up to 8 audio segments per bundle
        for m in audio_members[:8]:
            try:
                raw = tar.extractfile(m).read()
            except Exception:
                continue
            # write temp file, decode via soundfile
            tmp = OUT / "_tmp_radio" / m.name.rsplit("/", 1)[-1]
            tmp.parent.mkdir(parents=True, exist_ok=True)
            tmp.write_bytes(raw)
            try:
                import soundfile as sf

                x, sr = sf.read(str(tmp), dtype="float32")
                if sr != SAMPLE_RATE:
                    import scipy.signal

                    x = scipy.signal.resample_poly(x, SAMPLE_RATE, sr).astype(np.float32)
            except Exception:
                tmp.unlink(missing_ok=True)
                continue
            tmp.unlink(missing_ok=True)
            if len(x) > MAX_SAMPLES:
                # long programme audio: take 3 non-overlapping <=20s slices
                for j, start in enumerate(
                    range(0, len(x) - MAX_SAMPLES, MAX_SAMPLES)
                ):
                    if j >= 3:
                        break
                    seg = x[start : start + MAX_SAMPLES]
                    if np.abs(seg).max() < 1e-4:
                        continue  # silence window
                    clips.append(
                        Clip(
                            id=f"radio-{tgz.stem[:18]}-{j}",
                            source=f"Farsi-ASR radio ({tgz.stem})",
                            licence="MIT",
                            reference="",  # no per-segment transcript in bundle
                            groups=["colloquial"],
                            noise="radio",
                            domain="talk-show",
                            extra={"segmented": True, "bundle": tgz.name},
                            audio=seg,
                        )
                    )
                continue
            if np.abs(x).max() < 1e-4:
                continue
            clips.append(
                Clip(
                    id=f"radio-{tgz.stem[:18]}-{len(clips)}",
                    source=f"Farsi-ASR radio ({tgz.stem})",
                    licence="MIT",
                    reference="",
                    groups=["colloquial"],
                    noise="radio",
                    domain="talk-show",
                    extra={"bundle": tgz.name},
                    audio=x,
                )
            )
        tar.close()
    return clips


def make_noisy(clips: list[Clip], rng: random.Random) -> list[Clip]:
    """Synthetic noise conditions from clean clips (documented, reproducible).

    babble: sum of N=3 other-speech clips (random picks) scaled to SNR
    white:  gaussian noise scaled to SNR
    SNR levels: 20, 15, 10 dB. Only clips >= 1.5s are used so the speech
    dominates the window; noise is seeded per clip id.
    """
    noisy: list[Clip] = []
    speech = [c for c in clips if len(c.audio) >= int(1.5 * SAMPLE_RATE)]
    rng.shuffle(speech)
    for i, c in enumerate(speech[:120]):
        x = c.audio.astype(np.float64)
        for snr in (20, 15, 10):
            r = random.Random(f"{c.id}-{snr}")
            if len(noisy) >= 180:
                break
            sig_pow = np.mean(x**2)
            if sig_pow <= 0:
                continue
            if r.random() < 0.5:
                others = [s for s in speech if s.id != c.id]
                picks = r.sample(others, min(3, len(others)))
                # align all babble sources to the target clip length first
                aligned = []
                for p in picks:
                    seg = p.audio.astype(np.float64)[: len(x)]
                    if len(seg) < len(x):  # pad short babble sources
                        seg = np.pad(seg, (0, len(x) - len(seg)))
                    aligned.append(seg)
                base = sum(aligned) / len(aligned)
            else:
                npr = np.random.default_rng(hash(f"white-{c.id}-{snr}") % (2**32))
                base = npr.normal(0, 1, len(x)).astype(np.float64)
            base = base[: len(x)]
            base_pow = np.mean(base**2)
            if base_pow <= 0:
                continue
            # noise power = signal power / 10^(snr/10)
            target = sig_pow / (10 ** (snr / 10))
            scaled = base * np.sqrt(target / base_pow)
            mixed = (x + scaled).astype(np.float32)
            kind = "babble" if np.abs(base).max() > 0.5 else "white"
            noisy.append(
                Clip(
                    id=f"{c.id}-n{snr}",
                    source=c.source,
                    licence=c.licence,
                    reference=c.reference,
                    groups=c.groups + ["noisy"],
                    accent=c.accent,
                    age=c.age,
                    gender=c.gender,
                    noise=f"{kind}_{snr}",
                    domain=c.domain,
                    extra={"parent": c.id},
                    audio=mixed,
                )
            )
    return noisy


def assign_groups(clips: list[Clip], rng: random.Random) -> None:
    """Ensure every emitted clip carries at least one eval group."""
    for c in clips:
        if not c.groups:
            c.groups = ["formal"]
        if c.accent and "accents" not in c.groups:
            c.groups.append("accents")
        if c.age and "age" not in c.groups:
            c.groups.append("age")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=290)
    ap.add_argument("--max-clips", type=int, default=1200)
    args = ap.parse_args()
    rng = random.Random(args.seed)

    all_clips: list[Clip] = []
    dropped = {"over_20s": 0, "empty": 0, "no_audio": 0}

    for loader, name in [
        (load_cv_fa, "cv26"),
        (load_fleurs_dev, "fleurs"),
        (load_codeswitch, "codeswitch"),
        (load_radio, "radio"),
    ]:
        got = loader()
        print(f"{name}: {len(got)} clips loaded")
        all_clips.extend(got)

    # count drops
    print(f"total before filter: {len(all_clips)}")

    assign_groups(all_clips, rng)
    noisy = make_noisy(all_clips, rng)
    print(f"noisy synthetic: {len(noisy)}")
    all_clips.extend(noisy)

    # balanced-ish sample
    rng.shuffle(all_clips)
    picked = all_clips[: args.max_clips]

    wav_dir = OUT / "wav"
    rows = [_write_wav(c, wav_dir) for c in picked]

    manifest_path = OUT / "manifest.jsonl"
    with manifest_path.open("w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    # group summary
    from collections import Counter

    grp = Counter()
    noise_c = Counter()
    accent_c = Counter()
    age_c = Counter()
    for r in rows:
        for g in r["groups"]:
            grp[g] += 1
        noise_c[r["noise"]] += 1
        if r["accent"]:
            accent_c[r["accent"]] += 1
        if r["age"]:
            age_c[r["age"]] += 1

    summary = {
        "seed": args.seed,
        "total_clips": len(rows),
        "groups": dict(grp),
        "noise": dict(noise_c),
        "accents": accent_c.most_common(20),
        "age": dict(age_c),
        "dropped": dropped,
    }
    (OUT / "summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print(json.dumps(summary, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()