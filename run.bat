@echo off
setlocal
set "ROOT=%~dp0"
set "EXE=%ROOT%dist\IntelliFile.exe"
if not exist "%EXE%" set "EXE=%ROOT%target\release\intellifile.exe"
if not exist "%EXE%" if defined CARGO_TARGET_DIR set "EXE=%CARGO_TARGET_DIR%\release\intellifile.exe"
if not exist "%EXE%" (
  echo IntelliFile is not built yet.
  echo Run: powershell -ExecutionPolicy Bypass -File scripts\build.ps1
  echo Or download dist\IntelliFile-windows-x64.zip and extract IntelliFile.exe.
  exit /b 1
)
start "" "%EXE%"
