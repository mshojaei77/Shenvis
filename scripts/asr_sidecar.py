#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = ["qwen-asr", "torch"]
# ///
"""Loopback ASR sidecar for AtlasStudio.

The Rust client sends raw 16 kHz mono PCM WAV bytes to POST /transcribe.
Qwen3-ASR is loaded once and inference stays local. The service binds to
127.0.0.1 by default; do not change --host unless you intentionally accept
LAN exposure of microphone audio.

Examples:
  uv run scripts/asr_sidecar.py --model Qwen/Qwen3-ASR-0.6B
  uv run scripts/asr_sidecar.py --model Qwen/Qwen3-ASR-1.7B --port 8765
"""

from __future__ import annotations

import argparse
import json
import os
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class ServerState:
    def __init__(self, model_id: str, language: str | None) -> None:
        self.model_id = model_id
        self.language = language
        self.model = None

    def load(self) -> None:
        import torch
        from qwen_asr import Qwen3ASRModel

        # CPU is the safe default for AtlasStudio. Users can opt into a CUDA device
        # explicitly with ATLASSTUDIO_SIDECAR_DEVICE, without changing the Rust app.
        device = os.environ.get("ATLASSTUDIO_SIDECAR_DEVICE", "cpu")
        kwargs: dict[str, object] = {
            "device_map": device,
            "dtype": torch.float32 if device == "cpu" else torch.bfloat16,
            "max_new_tokens": 4096,
        }
        self.model = Qwen3ASRModel.from_pretrained(self.model_id, **kwargs)

    def transcribe(self, wav_path: str) -> str:
        if self.model is None:
            self.load()
        results = self.model.transcribe(audio=wav_path, language=self.language)
        if not results:
            return ""
        return str(results[0].text).strip()


class Handler(BaseHTTPRequestHandler):
    state: ServerState

    def log_message(self, fmt: str, *args: object) -> None:
        # Keep normal server logs useful but never print audio or transcript.
        print(f"[asr-sidecar] {fmt % args}", flush=True)

    def do_GET(self) -> None:  # noqa: N802
        if self.path != "/health":
            self.send_error(404)
            return
        payload = json.dumps({"ok": True, "model": self.state.model_id}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_POST(self) -> None:  # noqa: N802
        if self.path != "/transcribe":
            self.send_error(404)
            return
        if self.headers.get("Content-Type", "").split(";", 1)[0] != "audio/wav":
            self.send_error(415, "expected audio/wav")
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length <= 44 or length > 512 * 1024 * 1024:
                raise ValueError("invalid WAV body length")
            body = self.rfile.read(length)
            if body[:4] != b"RIFF" or body[8:12] != b"WAVE":
                raise ValueError("body is not a RIFF/WAVE file")
            with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as f:
                f.write(body)
                path = f.name
            try:
                text = self.state.transcribe(path)
            finally:
                Path(path).unlink(missing_ok=True)
            payload = json.dumps({"text": text}, ensure_ascii=False).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
        except Exception as exc:  # noqa: BLE001
            payload = json.dumps({"error": str(exc)}).encode()
            self.send_response(500)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", default="Qwen/Qwen3-ASR-0.6B")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--language", default=None, help="English, Persian, or auto-detect when omitted")
    args = parser.parse_args()
    if args.host not in {"127.0.0.1", "localhost", "::1"}:
        parser.error("refusing non-loopback --host: microphone audio must stay local")
    state = ServerState(args.model, args.language)
    Handler.state = state
    server = ThreadingHTTPServer((args.host, args.port), Handler)
    print(f"[asr-sidecar] listening on http://{args.host}:{args.port} model={args.model}", flush=True)
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
