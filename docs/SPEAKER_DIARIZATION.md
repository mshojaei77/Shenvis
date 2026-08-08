# Long-session speaker labels

Long transcription uses the existing VAD to delimit utterances, then runs a
local 3D-Speaker/ERes2Net embedding model on each completed utterance. A small
online cosine-similarity clusterer keeps stable `Speaker 1`, `Speaker 2`, …
labels for the rest of the session. Only the current utterance PCM is retained;
previous audio is released after its embedding is assigned.

The embedding model is intentionally separate from the Persian ASR model. The
first supported asset is published by sherpa-onnx:

```powershell
$speakerDir = Join-Path $env:APPDATA "atlasstudio\models\speaker-embedding"
New-Item -ItemType Directory -Force -Path $speakerDir | Out-Null
Invoke-WebRequest `
  -Uri "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx" `
  -OutFile (Join-Path $speakerDir "3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx")
```

The verified artifact used during implementation is 39,593,761 bytes with
SHA-256 `1a331345f04805badbb495c775a6ddffcdd1a732567d5ec8b3d5749e3c7a5e4b`.

To use another compatible local embedding model without changing the default
path, set `ATLASSTUDIO_SPEAKER_EMBEDDING_MODEL` to its absolute `.onnx` path before
starting the app.

Short utterances under 750 ms are left unlabeled because a forced speaker
assignment is less reliable than an explicit unlabeled dialog line. Overlapping
speech is also inherently ambiguous with one microphone; this first online
path labels the dominant speaker in each VAD segment. A future offline review
pass can use a segmentation model and re-split overlaps.

The model is local-only. Review the model's own license before redistribution.
