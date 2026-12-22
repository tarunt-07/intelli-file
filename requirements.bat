@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title IntelliFile - Install Requirements

echo ===================================================
echo   IntelliFile - Requirements Installer
echo ===================================================
echo.

set "PY_CMD="
where py >nul 2>&1
if not errorlevel 1 (
    py -3 --version >nul 2>&1
    if not errorlevel 1 set "PY_CMD=py -3"
)
if not defined PY_CMD (
    where python >nul 2>&1
    if not errorlevel 1 (
        python --version >nul 2>&1
        if not errorlevel 1 set "PY_CMD=python"
    )
)
if not defined PY_CMD (
    echo [ERROR] Python was not found on this computer.
    echo         Install Python 3.11 or newer from https://www.python.org/downloads/
    echo         Make sure "Add Python to PATH" is checked during setup.
    echo.
    pause
    exit /b 1
)

%PY_CMD% -c "import sys; sys.exit(0 if sys.version_info >= (3, 11) else 1)" >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Python 3.11 or newer is required.
    echo         Detected version:
    %PY_CMD% --version
    echo         Install a newer Python and run requirements.bat again.
    echo.
    pause
    exit /b 1
)

set "VENV_PY=.venv\Scripts\python.exe"

echo [1/3] Preparing local virtual environment...
if not exist "%VENV_PY%" (
    %PY_CMD% -m venv .venv
    if errorlevel 1 (
        echo.
        echo [ERROR] Could not create the .venv virtual environment.
        echo         Make sure the Python installation includes the venv module.
        pause
        exit /b 1
    )
) else (
    echo        Using existing .venv folder.
)

echo.
echo [2/3] Installing Python packages from requirements.txt...
echo        First-time setup downloads packages and can take several minutes.
"%VENV_PY%" -m pip install --upgrade pip >nul 2>&1
if errorlevel 1 echo [WARN] Could not upgrade pip; continuing with installed pip.
"%VENV_PY%" -m pip install -r requirements.txt
if errorlevel 1 (
    echo.
    echo [ERROR] Package installation failed.
    echo         Check your internet connection and run requirements.bat again.
    pause
    exit /b 1
)

echo.
echo        Verifying required imports...
"%VENV_PY%" -c "import fastapi, uvicorn, pydantic, cryptography, argon2, PIL, numpy, docx, pypdf, watchdog, PySide6" >nul 2>&1
if errorlevel 1 (
    echo.
    echo [ERROR] Some required Python packages could not be imported.
    echo         Run requirements.bat again to repair the installation.
    pause
    exit /b 1
)

echo.
echo [3/3] Checking the frontend bundle...
if exist "frontend\dist\index.html" (
    echo        Prebuilt frontend found.
) else (
    where npm >nul 2>&1
    if errorlevel 1 (
        echo.
        echo [ERROR] frontend\dist is missing and Node.js/npm was not found.
        echo         Install Node.js 18 or newer, then run requirements.bat again.
        pause
        exit /b 1
    )
    echo        Prebuilt frontend missing. Building it now...
    pushd frontend
    call npm install --no-audit --no-fund
    if errorlevel 1 (
        popd
        echo.
        echo [ERROR] npm install failed. Check your connection and try again.
        pause
        exit /b 1
    )
    call npm run build
    if errorlevel 1 (
        popd
        echo.
        echo [ERROR] Frontend build failed. Check the messages above.
        pause
        exit /b 1
    )
    popd
)

echo installed> ".venv\.fx_ready"

echo.
echo ===================================================
echo   [OK] All requirements are installed.
echo   Next step: double-click run.bat to start IntelliFile.
echo ===================================================
echo.
pause
exit /b 0
