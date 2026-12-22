"""
launch_app.py — Master Desktop Launcher for FILE XTRACTOR.
Starts the local Python AI/retrieval FastAPI bridge and launches the Electron desktop shell.
"""

from __future__ import annotations

import os
import shutil
import sys
import time
import urllib.request
import subprocess
import webbrowser
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FRONTEND = ROOT / "frontend"
VENV_PYTHON = ROOT / ".venv" / "Scripts" / "python.exe"
if not VENV_PYTHON.exists():
    VENV_PYTHON = Path(sys.executable)

API_PORT = 8765
API_URL = f"http://127.0.0.1:{API_PORT}"


def _find_executable(*names: str) -> str | None:
    for name in names:
        found = shutil.which(name)
        if found:
            return found
    return None


def ensure_frontend_built() -> None:
    dist = FRONTEND / "dist"
    if (dist / "index.html").exists():
        return

    print("[Launcher] Frontend production bundle is missing. Building it now...")
    npm = _find_executable("npm.cmd", "npm")
    if not npm:
        raise SystemExit(
            "[Launcher] ERROR: frontend/dist is missing and Node.js/npm was not found. "
            "Install Node.js 18 or newer, or restore the bundled frontend/dist folder, then try again."
        )

    try:
        subprocess.run(
            [npm, "install", "--no-audit", "--no-fund"],
            cwd=str(FRONTEND),
            check=True,
        )
        subprocess.run([npm, "run", "build"], cwd=str(FRONTEND), check=True)
    except Exception as exc:
        raise SystemExit(f"[Launcher] ERROR: Could not build the frontend: {exc}") from exc


def check_server_running() -> bool:
    try:
        req = urllib.request.Request(f"{API_URL}/api/status", headers={"User-Agent": "IntelliFileLauncher/3.0"})
        with urllib.request.urlopen(req, timeout=1.0) as resp:
            return resp.status == 200
    except Exception:
        return False


def start_backend() -> subprocess.Popen:
    if check_server_running():
        print(f"[Launcher] Backend already running on {API_URL}.")
        return None

    print(f"[Launcher] Starting FILE XTRACTOR AI backend server on {API_URL}...")
    env = os.environ.copy()
    env["PYTHONPATH"] = str(ROOT / "src")
    proc = subprocess.Popen(
        [str(VENV_PYTHON), "-m", "intellifile.api.server"],
        cwd=str(ROOT),
        env=env,
    )

    # Wait up to 15s for the server to be ready
    for _ in range(30):
        if check_server_running():
            print("[Launcher] AI Backend bridge is healthy and ready!")
            break
        time.sleep(0.5)

    return proc


def electron_available() -> bool:
    npx = _find_executable("npx.cmd", "npx")
    return bool(npx) and (FRONTEND / "node_modules" / "electron").exists()


def launch_electron() -> int:
    npx = _find_executable("npx.cmd", "npx")
    if not npx:
        print("[Launcher] npx is not available. Skipping Electron shell.")
        return 1

    print("[Launcher] Launching FILE XTRACTOR Electron Desktop Shell...")
    try:
        res = subprocess.run([npx, "electron", "."], cwd=str(FRONTEND))
        return res.returncode
    except Exception as exc:
        print(f"[Launcher] Could not launch Electron: {exc}")
        return 1


def main():
    if any(arg in sys.argv for arg in ("--legacy", "--old-ui", "--qt")):
        print("[Launcher] Redirecting to legacy PySide6 UI...")
        src_path = ROOT / "src"
        if str(src_path) not in sys.path:
            sys.path.insert(0, str(src_path))
        from intellifile.app import run as run_legacy
        run_legacy()
        return

    use_web = "--web" in sys.argv or "--browser" in sys.argv
    if not use_web and not electron_available():
        print("[Launcher] Electron desktop shell is not set up on this machine.")
        print("[Launcher] Starting the local web app in your browser instead...")
        use_web = True

    ensure_frontend_built()
    backend_proc = start_backend()

    try:
        if use_web:
            print(f"[Launcher] Opening FILE XTRACTOR in default browser at {API_URL}...")
            webbrowser.open(API_URL)
            print("[Launcher] Server running. Press Ctrl+C to stop.")
            if backend_proc:
                backend_proc.wait()
            else:
                while True:
                    time.sleep(1)
        else:
            code = launch_electron()
            if code != 0:
                print(f"[Launcher] Electron exited with code {code}. Falling back to browser view...")
                webbrowser.open(API_URL)
                if backend_proc:
                    backend_proc.wait()
    except KeyboardInterrupt:
        print("\n[Launcher] Shutting down...")
    finally:
        if backend_proc and backend_proc.poll() is None:
            print("[Launcher] Terminating AI backend process...")
            backend_proc.terminate()


if __name__ == "__main__":
    main()
