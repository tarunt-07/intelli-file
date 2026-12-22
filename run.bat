@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title IntelliFile

echo ===================================================
echo   IntelliFile - Starting Local App
echo ===================================================
echo.

set "VENV_PY=.venv\Scripts\python.exe"

if not exist "%VENV_PY%" goto :not_installed
if not exist ".venv\.fx_ready" goto :not_installed

"%VENV_PY%" -c "import fastapi, uvicorn, pydantic, cryptography, argon2, PIL, numpy, docx, pypdf, watchdog, PySide6" >nul 2>&1
if errorlevel 1 goto :broken

echo [OK] Requirements detected. Launching IntelliFile...
echo      The app will open in your browser at http://127.0.0.1:8765
echo      Keep this window open while using the app. Press Ctrl+C to stop.
echo.

"%VENV_PY%" run.py %*
if errorlevel 1 (
    echo.
    echo [ERROR] IntelliFile stopped unexpectedly. See the messages above.
    pause
    exit /b 1
)
exit /b 0

:not_installed
echo [SETUP REQUIRED] Requirements are not installed yet.
echo.
echo Please double-click requirements.bat first to install all required
echo packages, then run run.bat again.
echo.
pause
exit /b 1

:broken
echo [SETUP REQUIRED] The installed environment is incomplete or damaged.
echo.
echo Please run requirements.bat again to repair the installation,
echo then run run.bat.
echo.
pause
exit /b 1
