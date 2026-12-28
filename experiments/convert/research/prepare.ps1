$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$lab = Join-Path $PSScriptRoot '../../../.tmp/inline-lab'
if (!(Test-Path -LiteralPath $lab)) {
    New-Item -ItemType Directory -Path $lab | Out-Null
}
Push-Location $lab
try {
    if (!(Test-Path ../cmark-build/src/cmark.exe)) { throw '请先构建 cmark' }
    Copy-Item "$PSScriptRoot/engines.*" .
    if (!(Test-Path package.json)) {
        '{"private":true,"type":"module"}' | Set-Content package.json -Encoding utf8
    }
    pnpm add --save-exact markdown-it@15.2.2 marked@18.4.4 micromark@4.0.3 showdown@2.1.0 @ruby/wasm-wasi@2.11.1 @ruby/3.4-wasm-wasi@2.11.1
    python -B -m pip install --no-deps --target python Markdown==3.11.4 markdown2==2.5.6 mistune==3.4.0 pypandoc_binary==1.17

    if (!(Test-Path gems)) { New-Item -ItemType Directory -Path gems | Out-Null }
    $gems = @{
        'kramdown-2.6.1' = 'FBEF3479B69C875AACB118DDE77A40D6CC3A91E2C1D505A4C3F3F9E92D142641'
        'rexml-3.5.3' = 'BA00C7031849B0B8A9F5D950DA713C806FEF2AEE7E74E8F44F1320D9B261D510'
    }
    foreach ($name in $gems.Keys) {
        $file = "gems/$name.gem"
        if (!(Test-Path $file)) { Invoke-WebRequest "https://rubygems.org/gems/$name.gem" -OutFile $file }
        if ((Get-FileHash $file).Hash -ne $gems[$name]) { throw $name }
        tar -xf $file -C gems data.tar.gz
        tar -xf gems/data.tar.gz -C gems lib
    }

    if (!(Test-Path go.mod)) { go mod init experiments/inline }
    go get github.com/88250/lute@v1.7.8 github.com/yuin/goldmark@v1.8.8
    go build -o engines.exe engines.go
    Copy-Item engines.toml Cargo.toml
    cargo build
} finally {
    Pop-Location
}
