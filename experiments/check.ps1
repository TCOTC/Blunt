[CmdletBinding()]
param(
    [switch]$RustOnly,
    [switch]$References,
    [switch]$Ortok
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

Push-Location -LiteralPath $PSScriptRoot
try {
    $crates = @('convert', 'append', 'emphasis', 'web')
    if ($Ortok) { $crates += 'ortok' }
    foreach ($crate in $crates) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot $crate)
        cargo fmt --check
        cargo clippy --locked --release --all-targets --all-features -- -D warnings
        cargo test --locked --release
        if ($crate -eq 'convert') { cargo test --locked --release --example corpus }
    }
    if ($Ortok) {
        cargo test --locked --release --example commit --example typing
    }
    if ($References) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'convert')
        cargo run --locked --release --example corpus -- --verify
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'emphasis')
        cargo test --locked --release --test paragraph --test inline -- --ignored
    }
    if ($RustOnly) { return }
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'web')
    cargo build --locked --release
    cargo clippy --locked --release --lib --target wasm32-unknown-unknown -- -D warnings
    cargo build --locked --release --lib --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/blunt_web_check.wasm
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'stream')
    pnpm check
    pnpm check:pairs
    if ($References) { pnpm check:references }
    if ($Ortok) { & (Join-Path $PSScriptRoot 'ortok/lab/run.ps1') }
} finally {
    Pop-Location
}
