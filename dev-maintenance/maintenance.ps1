# Windows entrypoint. Uses the existing Python 3 installation; no packages.
$ErrorActionPreference = 'Stop'
& py -3 (Join-Path $PSScriptRoot 'maintenance.py') --profile obdium @args
exit $LASTEXITCODE
