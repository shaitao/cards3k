[CmdletBinding()]
param([string]$LibTorch = $env:LIBTORCH)

$ErrorActionPreference = 'Stop'
if (-not $LibTorch) { throw 'Set LIBTORCH to the Windows x64 LibTorch 2.15.0 CPU Release directory.' }
$torchDir = (Resolve-Path -LiteralPath $LibTorch).Path
$runtime = 'c10.dll', 'libiomp5md.dll', 'uv.dll', 'torch_cpu.dll'
if (Test-Path -LiteralPath (Join-Path $torchDir 'lib/torch_cuda.dll')) {
    throw 'Use the CPU Release of LibTorch for the Windows game.'
}
foreach ($name in $runtime) {
    if (-not (Test-Path -LiteralPath (Join-Path $torchDir "lib/$name"))) { throw "Missing LibTorch runtime: $name" }
}
$repo = Split-Path -Parent $PSScriptRoot
$oldTorch = $env:LIBTORCH
Push-Location $repo
try {
    $env:LIBTORCH = $torchDir
    cargo build --locked --release --target-dir target --target x86_64-pc-windows-msvc -p cards3k-gd --features model-duels --lib
    if ($LASTEXITCODE -ne 0) { throw 'Failed to build the Godot extension.' }
    $bin = New-Item -ItemType Directory -Force -Path 'godot/bin'
    foreach ($name in $runtime) {
        Copy-Item -LiteralPath (Join-Path $torchDir "lib/$name") -Destination $bin.FullName
    }
    Copy-Item -LiteralPath 'target/x86_64-pc-windows-msvc/release/cards3k_gd.dll' -Destination $bin.FullName
} finally {
    $env:LIBTORCH = $oldTorch
    Pop-Location
}
