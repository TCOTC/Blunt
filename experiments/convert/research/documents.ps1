#requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$Corpus,
    [ValidateSet('Report', 'Direct')][string]$Coverage
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-DocumentDigest([byte[]]$Bytes) {
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes))
}

function Invoke-DocumentConverter([string]$Executable, [string]$Operation, [byte[]]$Bytes) {
    $start = [Diagnostics.ProcessStartInfo]::new($Executable, $Operation)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardInputEncoding = [Text.UTF8Encoding]::new($false)
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $buffer = [IO.MemoryStream]::new()
    $process = [Diagnostics.Process]::new()
    try {
        $process.StartInfo = $start
        if (!$process.Start()) { throw "无法启动 $Executable" }
        $outputTask = $process.StandardOutput.BaseStream.CopyToAsync($buffer)
        $errorTask = $process.StandardError.ReadToEndAsync()
        try {
            $process.StandardInput.BaseStream.Write($Bytes, 0, $Bytes.Length)
        } finally {
            $process.StandardInput.Close()
        }
        $process.WaitForExit()
        [void]$outputTask.GetAwaiter().GetResult()
        [pscustomobject]@{
            ExitCode = $process.ExitCode
            Diagnostic = $errorTask.GetAwaiter().GetResult().TrimEnd([char[]]"`r`n")
            Bytes = $buffer.ToArray()
        }
    } finally {
        $process.Dispose()
        $buffer.Dispose()
    }
}

$manifest = Join-Path $Corpus 'inputs.tsv'
if (!(Test-Path -LiteralPath $manifest -PathType Leaf)) { throw "冻结语料清单缺失 $manifest" }
$manifestHash = (Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash
if ($manifestHash -cne '8C4101CF623ACFB7EB6556CE79006FFC61CA0370F8A63DCC6AA28468BFC9A68E') {
    throw "冻结语料清单不匹配 $manifest SHA-256=$manifestHash"
}
$cli = Join-Path $PSScriptRoot '../target/release/blunt-convert'
if ($IsWindows) { $cli += '.exe' }
if (!(Test-Path -LiteralPath $cli -PathType Leaf)) { throw "缺少已构建的 release 命令行程序 $cli" }
$cli = (Resolve-Path -LiteralPath $cli).Path
$binaryHash = (Get-FileHash -LiteralPath $cli -Algorithm SHA256).Hash
$inputs = @(Import-Csv -LiteralPath $manifest -Delimiter ([char]9))
$expected = @(Import-Csv -LiteralPath "$PSScriptRoot/documents.tsv" -Delimiter ([char]9))
if (!$inputs.Count -or $inputs.Count -ne $expected.Count) { throw '语料与预期记录的篇数不一致' }

$sources = @{}
for ($i = 0; $i -lt $expected.Count; $i++) {
    $doc = $expected[$i]
    foreach ($field in 'id', 'path', 'bytes', 'sha256', 'revision') {
        if ($inputs[$i].$field -cne $doc.$field) { throw "清单字段不匹配 $($doc.id) $field" }
    }
    $complete = $doc.stage -ceq 'ok' -and !$doc.error
    $denied = $doc.stage -ceq 'h1' -and $doc.error -ceq 'Destination'
    if (!$complete -and !$denied) { throw "预期状态异常 $($doc.id) $($doc.stage) $($doc.error)" }
    if ($Coverage -and $complete) {
        $first = Join-Path $Corpus "current/$($doc.id).h1"
        if (!(Test-Path -LiteralPath $first -PathType Leaf)) { throw "首轮 HTML 缺失 $first" }
        if ((Get-FileHash -LiteralPath $first -Algorithm SHA256).Hash -cne $doc.h1) {
            throw "首轮 HTML 摘要不匹配 $first"
        }
    }
    $path = Join-Path $Corpus "inputs/$($doc.id).md"
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "缺少冻结原文 $path ($($doc.path))" }
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $path).Path)
    if ($bytes.Length -ne [int]$doc.bytes -or (Get-DocumentDigest $bytes) -cne $doc.sha256) {
        throw "冻结原文不匹配 $path ($($doc.path))"
    }
    $sources.Add($doc.id, $bytes)
}

$rounds = [ordered]@{ h1 = 'h1'; m1 = 'm1'; h2 = 'h2'; m2 = 'm1'; h3 = 'h2'; m3 = 'm1' }
$rejected = 0
foreach ($doc in $expected) {
    $bytes = $sources[$doc.id]
    foreach ($stage in $rounds.Keys) {
        $operation = if ($stage.StartsWith('h')) { 'to-html' } else { 'to-markdown' }
        $result = Invoke-DocumentConverter $cli $operation $bytes
        $context = "$($doc.id) $($doc.path) $stage"
        if ($stage -ceq $doc.stage) {
            if ($result.ExitCode -ne 1 -or $result.Bytes.Length -or $result.Diagnostic -cne "Error: $($doc.error)") {
                throw "$context 预期拒绝 $($doc.error)，实际退出码 $($result.ExitCode) $($result.Diagnostic)"
            }
            Write-Output "$context $($doc.error)"
            $rejected++
            break
        }
        if ($result.ExitCode -ne 0 -or $result.Diagnostic) {
            throw "$context 转换失败，退出码 $($result.ExitCode) $($result.Diagnostic)"
        }
        $bytes = $result.Bytes
        $digest = Get-DocumentDigest $bytes
        $field = $rounds[$stage]
        if ($digest -cne $doc.$field) {
            throw "$context 输出不匹配，预期 $($doc.$field)，实际 $digest"
        }
    }
}
if ($Coverage) {
    $previousCorpus = $env:BLUNT_CORPUS
    $previousStrict = $env:BLUNT_REQUIRE_DIRECT
    try {
        $env:BLUNT_CORPUS = (Resolve-Path -LiteralPath $Corpus).Path
        $env:BLUNT_REQUIRE_DIRECT = if ($Coverage -eq 'Direct') { '1' } else { $null }
        $project = Join-Path $PSScriptRoot '../Cargo.toml'
        cargo test --manifest-path $project --locked --release --jobs 1 --lib -- --ignored --exact markdown::simple::coverage::document_coverage --nocapture --test-threads=1 |
            Tee-Object -Variable report
        if ($LASTEXITCODE -ne 0 -or @($report -match '^\d+,\d+,\d+,[^,]*,(direct|fallback|forward-rejected),').Count -ne $expected.Count) {
            throw '直接导入覆盖未执行、篇数不符或与建树结果不一致'
        }
    } finally {
        $env:BLUNT_CORPUS = $previousCorpus
        $env:BLUNT_REQUIRE_DIRECT = $previousStrict
    }
}

if ((Get-FileHash -LiteralPath $cli -Algorithm SHA256).Hash -cne $binaryHash) {
    throw '核对期间命令行程序发生变化'
}
Write-Output "documents=$($expected.Count) complete=$($expected.Count - $rejected) rejected=$rejected binary_sha256=$binaryHash"
