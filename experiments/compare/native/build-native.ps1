[CmdletBinding()]
param(
    [ValidateSet('cmark', 'md4c', 'cmark-gfm')]
    [string[]]$Engine = @('cmark', 'md4c', 'cmark-gfm'),
    [string]$CMake
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../../..").Path
$sources = Join-Path $root '.tmp'
$output = Join-Path $sources 'compare/native'
$adapter = Join-Path $PSScriptRoot 'native.c'
$compiler = (Get-Command cc.exe -CommandType Application).Source
if (!$CMake) {
    $CMake = Join-Path $sources 'cmake-tools/cmake/data/bin/cmake.exe'
    if (!(Test-Path -LiteralPath $CMake)) {
        $CMake = (Get-Command cmake.exe -CommandType Application).Source
    }
}
$configure = @('-G', 'MinGW Makefiles', '-DCMAKE_BUILD_TYPE=Release', "-DCMAKE_C_COMPILER=$compiler")
$compile = @('-O3', '-DNDEBUG', '-std=c11', '-Wall', '-Wextra', $adapter)

foreach ($name in $Engine) {
    $source = Join-Path $sources $name
    $build = Join-Path $output "$name-build"
    $exe = Join-Path $output "$name.exe"
    switch ($name) {
        'cmark' {
            $options = @('-DBUILD_SHARED_LIBS=OFF', '-DBUILD_TESTING=OFF')
            $targets = @('cmark')
            $link = @('-DBENCH_CMARK', '-DCMARK_STATIC_DEFINE', "$build/src/libcmark.a")
        }
        'md4c' {
            $options = @('-DBUILD_SHARED_LIBS=OFF', '-DBUILD_HTML_LIBRARY=ON', '-DBUILD_MD2HTML_EXECUTABLE=OFF')
            $targets = @('md4c-html')
            $link = @('-DBENCH_MD4C', "$build/src/libmd4c-html.a", "$build/src/libmd4c.a")
        }
        'cmark-gfm' {
            $options = @('-DCMARK_STATIC=ON', '-DCMARK_SHARED=OFF', '-DCMARK_TESTS=OFF')
            $targets = @('libcmark-gfm_static', 'libcmark-gfm-extensions_static')
            $link = @(
                '-DBENCH_GFM', '-DCMARK_GFM_STATIC_DEFINE', '-DCMARK_GFM_EXTENSIONS_STATIC_DEFINE'
                "-I$source/extensions", "-I$build/extensions"
                "$build/extensions/libcmark-gfm-extensions.a", "$build/src/libcmark-gfm.a"
            )
        }
    }
    & $CMake -S $source -B $build @configure @options
    & $CMake --build $build --parallel 1 --target @targets
    & $compiler @compile "-I$build/src" "-I$source/src" @link -o $exe
}
