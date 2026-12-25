param(
    [string]$Exe = "",
    [int]$Port = 8768,
    [int]$CdpPort = 9225,
    [string]$Chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $Exe) {
    $candidates = @(
        (Join-Path $root "dist\IntelliFile.exe"),
        (Join-Path $root "target\release\intellifile.exe")
    )
    if ($env:CARGO_TARGET_DIR) { $candidates += Join-Path $env:CARGO_TARGET_DIR "release\intellifile.exe" }
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) { $Exe = $c; break }
    }
}
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) {
    throw "IntelliFile executable not found. Run scripts\build.ps1 or pass -Exe <path>."
}
if (-not (Test-Path -LiteralPath $Chrome)) {
    $alt = @(
        "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
        "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe",
        "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
    )
    foreach ($c in $alt) { if (Test-Path -LiteralPath $c) { $Chrome = $c; break } }
}
if (-not (Test-Path -LiteralPath $Chrome)) { throw "Headless Chrome/Edge not found. Pass -Chrome <path>." }

$tmpBase = if ($env:INTELLIFILE_TEST_TMP) { $env:INTELLIFILE_TEST_TMP } else { Join-Path ([IO.Path]::GetTempPath()) "IntelliFileTests" }
New-Item -ItemType Directory -Force -Path $tmpBase | Out-Null
$scan = Join-Path $tmpBase "ui-scan-files"
if (Test-Path -LiteralPath $scan) { Remove-Item -LiteralPath $scan -Recurse -Force }
New-Item -ItemType Directory -Force -Path $scan | Out-Null
Set-Content -LiteralPath (Join-Path $scan "ui-note.txt") -Value "UIUNIQUEWORD alpha private file contents for the browser test" -Encoding UTF8
$png = [Convert]::FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
[IO.File]::WriteAllBytes((Join-Path $scan "ui-pixel.png"), $png)

$data = Join-Path $tmpBase "ui-test-data"
if (Test-Path -LiteralPath $data) { Remove-Item -LiteralPath $data -Recurse -Force }
New-Item -ItemType Directory -Force -Path $data | Out-Null
$profile = Join-Path $tmpBase "chrome-ui-profile"
Get-CimInstance Win32_Process | Where-Object { $_.Name -in @("chrome.exe", "msedge.exe") -and $_.CommandLine -like "*$profile*" } | ForEach-Object {
    Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 400
if (Test-Path -LiteralPath $profile) {
    for ($i = 0; $i -lt 10; $i++) {
        try { Remove-Item -LiteralPath $profile -Recurse -Force -ErrorAction Stop; break } catch { Start-Sleep -Milliseconds 300 }
    }
}

$outLog = Join-Path $tmpBase "ifile-ui-srv-out.log"
$errLog = Join-Path $tmpBase "ifile-ui-srv-err.log"
$env:INTELLIFILE_DATA_DIR = $data
$env:INTELLIFILE_PORT = "$Port"
$env:INTELLIFILE_NO_BROWSER = "1"
$env:UI_CDP_PORT = "$CdpPort"
$env:UI_BASE = "http://127.0.0.1:$Port"
$env:UI_SCAN_DIR = $scan

$srv = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput $outLog -RedirectStandardError $errLog -WindowStyle Hidden
$chromeProc = Start-Process -FilePath $Chrome -ArgumentList @("--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--remote-debugging-port=$CdpPort", "--user-data-dir=$profile", "about:blank") -PassThru -WindowStyle Hidden
$up = $false
for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 300
    try {
        if ((Invoke-WebRequest "http://127.0.0.1:$Port/api/health" -UseBasicParsing -TimeoutSec 2).StatusCode -eq 200) { $up = $true; break }
    } catch {}
}
$code = 1
try {
    if (-not $up) { throw "Server did not start. See $errLog" }
    & node (Join-Path $PSScriptRoot "ui_test.mjs")
    $code = $LASTEXITCODE
}
catch {
    Write-Output "HARNESS ERROR: $_"
}
finally {
    try { & taskkill.exe /F /T /PID $srv.Id 2>$null | Out-Null } catch {}
    try {
        Get-CimInstance Win32_Process | Where-Object { $_.Name -in @("chrome.exe", "msedge.exe") -and $_.CommandLine -like "*$profile*" } | ForEach-Object {
            Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
        }
    } catch {}
    if ($code -ne 0) {
        Write-Output "--- server stderr ---"
        Get-Content -LiteralPath $errLog -ErrorAction SilentlyContinue
    }
}
if ($code -ne 0) { throw "UI test suite failed with exit code $code" }
