$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Push-Location -LiteralPath $PSScriptRoot
try {
    $revision = 'cbbd08f154b005dbdb281eeada097a187b66baa8'
    $tmp = '../../.tmp'
    if (!(Test-Path -LiteralPath $tmp)) { New-Item -ItemType Directory -Path $tmp | Out-Null }
    git show "${revision}:experiments/emphasis/src/styled.rs" | Set-Content -LiteralPath "$tmp/compose-baseline.rs" -Encoding utf8
    $files = cargo build --release --locked --lib --message-format=json | ForEach-Object { ($_ | ConvertFrom-Json).filenames } | Where-Object { $_ -like '*.rlib' }
    $paths = $files | ForEach-Object { '-L'; "dependency=$(Split-Path -Parent $_)" }
    $parser = $files | Where-Object { $_ -like '*libblunt_emphasis.rlib' }
    rustc --edition 2024 -D warnings -O --extern "blunt_emphasis=$parser" @paths compare.rs -o "$tmp/compose-check.exe"
    & "$tmp/compose-check.exe" > "$tmp/compose-check.csv"
} finally {
    Pop-Location
}
