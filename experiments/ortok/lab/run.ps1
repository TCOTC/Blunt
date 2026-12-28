[CmdletBinding()]
param([switch]$Benchmark)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Push-Location -LiteralPath $PSScriptRoot
try {
    rustfmt --edition 2024 --check probe.rs profile.rs memory.rs check.rs
    node prepare.mjs
    $options = @('--release','--locked','--manifest-path','../../../.tmp/ortok-lab/Cargo.toml','--target-dir','../target')
    cargo clippy @options --all-targets -- -D warnings
    cargo test @options --test check
    cargo test @options -p ortok-notes --test editing --test markdown --test projection
    if ($Benchmark) {
        cargo run @options --example profile > ../../../.tmp/profile.csv
        cargo run @options --example memory > ../../../.tmp/memory.csv
        Write-Output '已写入 .tmp/profile.csv 和 .tmp/memory.csv'
    }
} finally {
    Pop-Location
}
