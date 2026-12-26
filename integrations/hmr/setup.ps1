param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$root = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { 'D:\codex-home' }
$base = Join-Path $root 'runtime\hmr'
$run = (Get-Content -Raw -LiteralPath (Join-Path $base 'active.json') -Encoding UTF8 | ConvertFrom-Json).runtime
if ((Split-Path $run -Parent) -ne $base -or (Split-Path $run -Leaf) -notmatch '^[a-f0-9]{32}$') { throw 'Invalid Connector path' }
$options = @()
if ($Remove) { $options += '--remove' }
& "$run\venv\Scripts\python.exe" -I "$PSScriptRoot\setup_hook.py" $root @options
exit $LASTEXITCODE
