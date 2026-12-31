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
    $crates = @('convert', 'scope-pair', 'append', 'emphasis', 'web')
    if ($Ortok) { $crates += 'ortok' }
    foreach ($crate in $crates) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot $crate)
        cargo fmt --check
        cargo clippy --locked --release --all-targets --all-features -- -D warnings
        cargo test --locked --release
        if ($crate -eq 'convert') {
            cargo test --locked --release --example corpus --example import_study --example edit_study
            cargo run --locked --release --example labels
            cargo run --locked --release --example tick_study -- --verify
            cargo run --locked --release --example style_study -- --verify
            cargo run --locked --release --example import_study -- --verify
        }
    }
    if ($Ortok) {
        cargo test --locked --release --example commit --example typing --example link_study --example delivery
        cargo run --locked --release --example delivery
    }
    if ($References) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'convert')
        cargo test --locked --release --lib simple::tests::commonmark -- --ignored --exact --nocapture
        cargo run --locked --release --example corpus -- --verify
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'emphasis')
        cargo test --locked --release --test paragraph --test inline -- --ignored
    }
    if ($RustOnly) { return }
    if ($Ortok) {
        Set-Location -LiteralPath (Join-Path $PSScriptRoot 'ortok')
        cargo test --locked --release --test boundaries browser_traces_in_native_model -- --ignored --exact
    }
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'web')
    cargo build --locked --release
    cargo clippy --locked --release --lib --target wasm32-unknown-unknown -- -D warnings
    cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
    wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/blunt_web_check.wasm
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'compare/browser')
    cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir target
    wasm-bindgen --target web --out-name blunt --out-dir target/web target/wasm32-unknown-unknown/release/blunt_browser_convert.wasm
    node verify.mjs
    node --test --test-concurrency=1 hold.test.mjs tilde.test.mjs traces/replay.test.mjs traces/finalization.test.mjs
    node traces/emit.mjs 64 --wasm
    node traces/emit.mjs 256 --wasm
    Set-Location -LiteralPath (Join-Path $PSScriptRoot 'stream')
    pnpm check
    pnpm check:pairs
    if ($References) { pnpm check:references }
    if ($Ortok) { & (Join-Path $PSScriptRoot 'ortok/lab/run.ps1') }
} finally {
    Pop-Location
}
