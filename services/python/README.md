# AtlasStudio Python service

This service owns local model execution, dictation, OCR, batch jobs, and the optional LiveKit Agents worker.

```powershell
uv sync --project services/python
uv run --project services/python atlasstudio-service
```

The default service deliberately starts without heavyweight model packages. The model registry exposes available adapters and reports what is installed. Add optional capabilities when needed:

```powershell
uv sync --project services/python --extra local
uv sync --project services/python --extra voice
```
