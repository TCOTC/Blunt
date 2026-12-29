#requires -Version 7.4
[CmdletBinding()]
param([switch]$Offline, [switch]$Browser, [switch]$Documents, [int]$Core = [Environment]::ProcessorCount - 1)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$work = Join-Path $root '.tmp/compare'
$previous = Get-Process -Id $PID
$priority = $previous.PriorityClass
$affinity = $previous.ProcessorAffinity
$oldGo = $env:GOMAXPROCS
$oldProxy = $env:GOPROXY

function Get-ReferenceSource([string]$Repo, [string]$Revision) {
    $name = $Repo.Split('/')[-1]
    $source = Join-Path $root ".tmp/$name"
    if (!(Test-Path -LiteralPath $source)) {
        if ($Offline) { throw "缺少本地快照 $source" }
        git init --quiet $source
        git -C $source remote add origin "https://github.com/$Repo.git"
        git -C $source fetch --depth 1 --no-tags origin $Revision
        git -C $source checkout --quiet --detach FETCH_HEAD
    }
    if ((git -C $source rev-parse HEAD) -ne $Revision -or (git -C $source status --porcelain -uno)) {
        throw "请核对 $source 的工作区和提交 $Revision"
    }
}

function Build-RustAdapter([string]$Artifact, [string[]]$CargoArgs) {
    $expected = [IO.Path]::GetFullPath($Artifact, $PSScriptRoot)
    $outputs = cargo build @cargoFlags @CargoArgs --message-format=json-render-diagnostics | ForEach-Object {
        $message = ConvertFrom-Json -InputObject $_
        if ($message.reason -eq 'compiler-artifact') {
            foreach ($file in $message.filenames) { [IO.Path]::GetFullPath($file, $PSScriptRoot) }
        }
    }
    if ($outputs -notcontains $expected) { throw "Cargo 未生成预期产物 $expected" }
}

New-Item -ItemType Directory -Path $work -Force | Out-Null
Push-Location $PSScriptRoot
try {
    $previous.PriorityClass = 'BelowNormal'
    $previous.ProcessorAffinity = [IntPtr]([long]1 -shl $Core)
    $env:GOMAXPROCS = '1'
    $cargoFlags = @('--release', '--jobs', '1', '--locked')
    $pnpmFlags = @('--frozen-lockfile', '--ignore-scripts', '--child-concurrency=1')
    if ($Offline) {
        $cargoFlags += '--offline'
        $pnpmFlags += '--offline'
        $env:GOPROXY = 'off'
    }
    Get-ReferenceSource 'commonmark/cmark' '67e04302ad37a169f76fc2460ad54ccf6577f85f'
    Get-ReferenceSource 'mity/md4c' 'f9e5eb232b95b737373ae706648cb75bd259ed1a'
    Get-ReferenceSource 'github/cmark-gfm' '7fe8904ee31fa24b772ae565c4908b1394850de6'
    if ($Documents) {
        Get-ReferenceSource 'markdown-it/markdown-it' 'afc279eb12917c9dc336cd366ab369d4ee955913'
        git cat-file -e '6baac73c5e1bdb40ace0cfe11cab8a9c6c03d0cf^{commit}'
    }
    $sourceFlags = @()
    if ($Browser) { $sourceFlags += '--browser' }
    $receipt = python -B ./provenance.py begin @sourceFlags
    Build-RustAdapter '../convert/target/release/blunt-compare.exe' @('--target-dir', '../convert/target')
    & ./native/build-native.ps1
    go -C lute build -p 1 -mod=readonly -o "$work/lute.exe" .
    pnpm install @pnpmFlags
    if ($Browser) {
        $wasm = 'browser/target/wasm32-unknown-unknown/release/blunt_browser_convert.wasm'
        Build-RustAdapter $wasm @('--target', 'wasm32-unknown-unknown', '--target-dir', 'browser/target', '--manifest-path', 'browser/Cargo.toml')
        wasm-bindgen --target web --out-name blunt --out-dir browser/target/web $wasm
        node browser/verify.mjs
    }
    python -B ./provenance.py finish $receipt
} finally {
    $env:GOMAXPROCS = $oldGo
    $env:GOPROXY = $oldProxy
    $previous.ProcessorAffinity = $affinity
    $previous.PriorityClass = $priority
    Pop-Location
}
