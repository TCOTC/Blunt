[CmdletBinding()]
param([switch]$Benchmark, [switch]$Compose)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Push-Location -LiteralPath $PSScriptRoot
try {
    rustfmt --edition 2024 --check probe.rs profile.rs memory.rs check.rs
    rustfmt --edition 2024 --config skip_children=true --check compose.rs ../../emphasis/compare.rs
    if ($Compose) {
        & ../../emphasis/compare.ps1
        node prepare.mjs --compose
    } else {
        node prepare.mjs
    }
    $options = @('--release','--locked','--manifest-path','../../../.tmp/ortok-lab/Cargo.toml','--target-dir','../target')
    cargo clippy @options --all-targets -- -D warnings
    cargo test @options --test check
    cargo test @options -p ortok-notes --test editing --test markdown --test projection
    if ($Compose) {
        cargo run @options --example compose > ../../../.tmp/ortok-compose.csv
    }
    if ($Benchmark) {
        cargo run @options --example profile > ../../../.tmp/profile.csv
        cargo run @options --example memory > ../../../.tmp/memory.csv
        Write-Output '已写入 .tmp/profile.csv 和 .tmp/memory.csv'
    }
} finally {
    Pop-Location
}
