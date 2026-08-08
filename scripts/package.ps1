$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path "$PSScriptRoot\.."
Push-Location $repoRoot
try {
  uv sync --project services/python
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  uv run --project services/python --with pyinstaller pyinstaller --noconfirm --clean --onefile --name atlasstudio-service --paths services/python/src --distpath services/python/dist services/python/src/atlasstudio_service/main.py
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & .\.tools\pnpm.cmd --dir apps/desktop package
  exit $LASTEXITCODE
}
finally {
  Pop-Location
}
