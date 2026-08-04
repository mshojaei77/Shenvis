#!/usr/bin/env python3
"""Download the three Shenava-1 ONNX fp16 embedded models (CC-BY-NC-4.0).

Only the *_embedded.onnx + tokens.json + mel_filters JSON are needed for
evaluation (the un-embedded .onnx + .data pairs are training/serving artifacts).

Output layout:
  <out>/Shenava-Rizeh-v1.0/{onnx,tokens.json,mel_filters_slaney_80x257.json}
  <out>/Shenava-Koochik-v1.0/...
  <out>/Shenava-Rizeh-Pizeh-v1.0/...
"""
from __future__ import annotations

import argparse
from pathlib import Path

from huggingface_hub import hf_hub_download

MODELS = [
    ("Reza2kn/Shenava-Rizeh-v1.0-ONNX-fp16", "Shenava-Rizeh-v1.0"),
    ("Reza2kn/Shenava-Koochik-v1.0-ONNX-fp16", "Shenava-Koochik-v1.0"),
    ("Reza2kn/Shenava-Rizeh-Pizeh-v1.0-ONNX-fp16", "Shenava-Rizeh-Pizeh-v1.0"),
]

FILES = [
    "mel_filters_slaney_80x257.json",
    "tokens.json",
]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--out",
        default=r"C:\AgentDesktop\290-persian-eval-matrix\models",
        help="destination for model files",
    )
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    for repo, folder in MODELS:
        dest = out / folder
        dest.mkdir(parents=True, exist_ok=True)
        # exactly one *_embedded.onnx per repo
        from huggingface_hub import list_repo_files

        emb = [
            f
            for f in list_repo_files(repo, repo_type="model")
            if f.endswith("_embedded.onnx")
        ]
        if len(emb) != 1:
            print(f"WARN {repo}: expected 1 embedded onnx, got {emb}")
            continue
        for fname in FILES + emb:
            p = hf_hub_download(repo, fname, repo_type="model", local_dir=str(dest))
            print(f"OK  {repo}/{fname} -> {p}")


if __name__ == "__main__":
    main()