# Development guide

## Commands

```powershell
.\.tools\pnpm.cmd install
uv sync --project services/python
.\scripts\dev.ps1
```

Validation:

```powershell
.\scripts\build.ps1
```

Run the Python API without Electron:

```powershell
uv run --project services/python atlasstudio-service
```

Then open `http://127.0.0.1:8765/health`.

## Optional models

```powershell
uv sync --project services/python --extra local
uv sync --project services/python --extra voice
```

The current first slice intentionally uses a mock ASR adapter. Real model downloads, GPU detection, model receipts, and production installers are later milestones.
