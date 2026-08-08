$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path "$PSScriptRoot\.."
Push-Location $repoRoot
try {
  uv sync --project services/python
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & .\.tools\pnpm.cmd build
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & .\.tools\pnpm.cmd typecheck
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & .\.tools\pnpm.cmd lint
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  uv run --project services/python python -m compileall -q services/python/src
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  uv run --project services/python pytest
  exit $LASTEXITCODE
}
finally {
  Pop-Location
}
