[CmdletBinding()]
param(
    [switch]$References,
    [switch]$Ortok
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

Push-Location -LiteralPath $PSScriptRoot
try {
    $crates = @('append', 'emphasis', 'web')
    if ($Ortok) { $crates += 'ortok' }
    foreach ($crate in $crates) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot $crate)
        cargo fmt --check
        cargo clippy --locked --release --all-targets --all-features -- -D warnings
        cargo test --locked --release
    }
    if ($Ortok) {
        cargo test --locked --release --example commit --example typing
    }
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'web')
    cargo build --locked --release
    cargo clippy --locked --release --lib --target wasm32-unknown-unknown -- -D warnings
    cargo build --locked --release --lib --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/blunt_web_check.wasm
    if ($References) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'emphasis')
        cargo test --locked --release --test paragraph --test inline -- --ignored
    }

    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'stream')
    pnpm check
    pnpm check:pairs
    if ($References) { pnpm check:references }
    if ($Ortok) { & (Join-Path $PSScriptRoot 'ortok/lab/run.ps1') }
} finally {
    Pop-Location
}
