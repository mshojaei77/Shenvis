# AtlasStudio architecture

```text
Electron main process
  ├── window, tray, lifecycle, global shortcuts
  ├── preload bridge with context isolation
  └── Python service supervisor

React renderer
  ├── model-aware UI and diagnostics
  ├── local microphone capture for dictation
  └── LiveKit client for realtime voice sessions

Python service (127.0.0.1)
  ├── FastAPI health, dictation, OCR, batch, and model APIs
  ├── plugin registry and local/OpenAI-compatible adapters
  └── optional LiveKit Agents worker
```

LiveKit is limited to realtime voice sessions. Dictation, OCR, batch jobs, and model downloads use direct localhost service boundaries so they remain useful offline and do not require a room or agent worker.

## Process contract

The Electron main process owns the Python child process. It selects a free loopback port, waits for `/health`, forwards lifecycle diagnostics, and terminates the process tree when the application exits. The packaged application expects `resources/python/atlasstudio-service.exe`; development uses `uv run --project services/python`.

## Model contract

Every adapter declares a stable ID, capability, provider, runtime, installation status, and human-readable detail. UI code consumes descriptors rather than importing model libraries. Heavy dependencies remain optional and are installed through uv extras.
