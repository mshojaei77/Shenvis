# Contributing to AtlasStudio

AtlasStudio is a local-first multimodal AI desktop application.

## Development setup

Requirements:

- Node.js 20+
- project-local pnpm through `.tools/pnpm.cmd` or an installed pnpm 11+
- uv 0.12+
- Python 3.12, installed automatically by uv when needed

Install dependencies:

```powershell
.\.tools\pnpm.cmd install
uv sync --project services/python
```

Run the desktop application:

```powershell
.\scripts\dev.ps1
```

Run the checks:

```powershell
.\scripts\build.ps1
```

The frontend is Electron + React + TypeScript. The Python service is the boundary for local models, dictation, OCR, batch jobs, and the optional LiveKit Agents worker. Keep renderer code isolated from Node APIs; communicate through the preload bridge or the documented localhost service API.

## Model changes

Model adapters must declare their capability, runtime, installation state, and license metadata in the Python registry. Do not download model weights during tests or first launch.

## Pull requests

- Include tests for service and UI behavior that changed.
- Report whether heavyweight models were installed during validation.
- Never commit API keys, model weights, recordings, or local databases.
