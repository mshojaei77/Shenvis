#!/usr/bin/env python3
"""Download the licensed Persian evaluation corpus sources.

Uses huggingface_hub with explicit repo_type="dataset" (these are datasets,
not models) and resume-capable LFS/xet handling so large parquet files are
not silently truncated the way plain curl can.

Coverage plan (all permissively licensed, every clip carries provenance):
  - formal + accents + age groups + quiet: Common Voice 26 fa (CC0-1.0),
       full train/val/test parquet with age/gender/accents metadata
  - formal read speech (clean studio): FLEURS fa dev (CC-BY-4.0)
  - colloquial/spontaneous: Farsi-ASR radio talk shows (MIT), sampled from
       the two smallest bundles + the youtube manifest
  - Persian-English code-switching: Perle-ai/ASR_Code_Switch (MIT), 300 mp3

Corpus artifacts land under <out>/; the builder (build_corpus.py) turns these
raw sources into the curated evaluation manifest.
"""
from __future__ import annotations

import argparse
import fnmatch
from pathlib import Path

from huggingface_hub import snapshot_download

# (repo_id, allow_patterns) — fnmatch patterns are matched against repo paths.
HF_SOURCES: list[tuple[str, list[str]]] = [
    (
        "aliyzd95/common_voice_26_0_fa",
        [
            "data/validation-*.parquet",
            "data/test-*.parquet",
            "data/train-*.parquet",
        ],
    ),
    (
        "MohammadGholizadeh/fleurs-farsi",
        ["data/dev-*.parquet"],
    ),
    # colloquial: two smallest radio bundles + the youtube manifest.
    (
        "farsi-asr/farsi-asr-dataset",
        [
            "youtube/youtube.csv",
            "radio/Az_Sarab_Ta_Vagheiat_Goftegoo.tar.gz",
            "radio/Hashtag_Goftegoo_radio-goftego.tar.gz",
        ],
    ),
    # Persian-English code-switching (MIT) — 300 clips + metadata.
    (
        "Perle-ai/ASR_Code_Switch",
        ["data/persian_english/metadata.jsonl", "data/persian_english/audio/*.mp3"],
    ),
]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--out",
        default=r"C:\AgentDesktop\290-persian-eval-matrix\raw",
        help="destination for downloaded dataset files",
    )
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    for repo_id, patterns in HF_SOURCES:
        try:
            dest = snapshot_download(
                repo_id=repo_id,
                repo_type="dataset",
                allow_patterns=patterns,
                local_dir=str(out / repo_id),
            )
            print(f"OK  {repo_id} -> {dest}")
        except Exception as exc:  # noqa: BLE001 - report and continue
            print(f"ERR {repo_id}: {exc!r}")

    print("Download pass complete.")


if __name__ == "__main__":
    main()