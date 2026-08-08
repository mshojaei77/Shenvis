# AtlasStudio

AtlasStudio is a global open-source desktop workspace for local voice, vision, language, and multimodal AI models.

The project uses:

- Electron + React + TypeScript for the desktop UI
- Python 3.12 + uv for local services and model adapters
- LiveKit Agents for realtime voice sessions only
- Direct localhost APIs for dictation, OCR, batch processing, and model management
- A plugin registry so local and OpenAI-compatible models can be swapped without rewriting the UI

## Start developing

```powershell
.\.tools\pnpm.cmd install
uv sync --project services/python
.\scripts\dev.ps1
```

The first launch starts with a deterministic mock ASR adapter. Heavyweight models are opt-in:

```powershell
uv sync --project services/python --extra local
uv sync --project services/python --extra voice
```

## Repository layout

```text
apps/desktop/       Electron main process, preload bridge, and React UI
services/python/    FastAPI services, model registry, and LiveKit worker
packages/           Future shared TypeScript contracts
scripts/            Development, validation, and packaging helpers
```

## Privacy boundary

Local mode binds the Python service to `127.0.0.1`. LiveKit connectivity is optional and must be explicitly configured. API keys belong in local environment files and are never committed.

## License

AtlasStudio is released under GPL-3.0-or-later.
