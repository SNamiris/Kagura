# Run in a dedicated PowerShell session. All settings are process-local.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$local = Join-Path $root '.local'
foreach ($name in 'tmp', 'tests', 'index', 'logs', 'target', 'npm') {
    New-Item -ItemType Directory -Force -Path (Join-Path $local $name) | Out-Null
}

$env:TEMP = Join-Path $local 'tmp'
$env:TMP = $env:TEMP
$env:TMPDIR = $env:TEMP
$env:CARGO_TARGET_DIR = Join-Path $local 'target'
$env:npm_config_cache = Join-Path $local 'npm'
$env:KAGURA_LIBRARY = $null
$env:KAGURA_LIBRARY_SNAPSHOT = $null
$env:KAGURA_INDEX_HASH_SAMPLE = $null
$env:KAGURA_EXPORT_TYPES = $null

# Keep any edits made during earlier test runs.
$fixture = Join-Path $local 'tests\mini_library'
if (-not (Test-Path -LiteralPath $fixture)) {
    Copy-Item -LiteralPath (Join-Path $root 'crates\kagura-core\tests\fixtures\mini_library') -Destination $fixture -Recurse
}
