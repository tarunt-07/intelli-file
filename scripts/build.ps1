param(
    [switch]$SkipUi,
    [switch]$SkipServer
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $SkipUi) {
    Write-Host "==> Building Yew/WASM UI with Trunk"
    Push-Location (Join-Path $root "ui")
    try {
        & trunk build --release
        if ($LASTEXITCODE -ne 0) { throw "trunk build failed" }
    } finally { Pop-Location }
}

if (-not $SkipServer) {
    Write-Host "==> Building Rust server"
    Push-Location $root
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally { Pop-Location }
}

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$exe = Join-Path $targetDir "release\intellifile.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw "Release binary not found at $exe" }

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $dist "IntelliFile.exe") -Force

$staging = Join-Path $dist "_staging"
if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
New-Item -ItemType Directory -Force -Path $staging | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $staging "IntelliFile.exe") -Force
Copy-Item -LiteralPath (Join-Path $root "docs\QUICKSTART.txt") -Destination (Join-Path $staging "QUICKSTART.txt") -Force
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination (Join-Path $staging "README.md") -Force
$assets = Join-Path $root "assets"
if (Test-Path -LiteralPath $assets) {
    Copy-Item -LiteralPath $assets -Destination (Join-Path $staging "assets") -Recurse -Force
}
if (Test-Path -LiteralPath (Join-Path $root "LICENSE")) {
    Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination (Join-Path $staging "LICENSE") -Force
}

$zip = Join-Path $dist "IntelliFile-windows-x64.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -Path (Join-Path $staging "*") -DestinationPath $zip -CompressionLevel Optimal
Remove-Item -LiteralPath $staging -Recurse -Force

$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
$sums = Join-Path $dist "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($sums, "$hash  IntelliFile-windows-x64.zip`n", (New-Object System.Text.UTF8Encoding($false)))

Write-Host ""
Write-Host "Release packaged:"
Write-Host "  $zip"
Write-Host "  $((Get-Item -LiteralPath $zip).Length) bytes"
Write-Host "  SHA-256 $hash"
Write-Host "  $sums"
