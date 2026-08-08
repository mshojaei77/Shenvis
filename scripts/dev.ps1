$ErrorActionPreference = "Stop"
$previousElectronMode = $env:ELECTRON_RUN_AS_NODE
$env:ELECTRON_RUN_AS_NODE = $null
try {
  & "$PSScriptRoot\..\.tools\pnpm.cmd" --dir "$PSScriptRoot\.." dev
}
finally {
  $env:ELECTRON_RUN_AS_NODE = $previousElectronMode
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
