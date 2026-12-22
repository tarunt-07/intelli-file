"""
vault_html.py — Renders a self-contained, browser-openable encrypted file.

The produced HTML embeds the AES-256-GCM ciphertext and all metadata, then
decrypts entirely in the recipient's browser using WebCrypto (PBKDF2-SHA256
+ AES-GCM). It asks for the password in a small centered dialog, allows two
attempts, and closes/blanks the tab when both fail.
"""

from __future__ import annotations

import base64
import html
import json
from typing import Any, Dict

_HTML_TEMPLATE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<meta name="referrer" content="no-referrer" />
<title>Secure File · __TITLE__</title>
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  html, body { height: 100%; }
  body {
    margin: 0; display: grid; place-items: center; padding: 24px;
    background:
      radial-gradient(circle at 72% 14%, rgba(255,255,255,.055), transparent 30%),
      radial-gradient(circle at 18% 86%, rgba(255,255,255,.035), transparent 32%),
      linear-gradient(145deg, #090909, #030303 58%, #080808);
    font-family: "Segoe UI", -apple-system, BlinkMacSystemFont, Roboto, Arial, sans-serif;
    color: #f4f4f5; -webkit-font-smoothing: antialiased;
  }
  .shell { width: 100%; max-width: 400px; }
  .brand { display: flex; align-items: center; justify-content: center; gap: 9px; margin-bottom: 16px; }
  .brand-mark {
    width: 30px; height: 30px; display: grid; place-items: center; border-radius: 9px;
    background: #f2f2f2; color: #0a0a0a; font-weight: 800; font-size: 13px;
    box-shadow: inset 0 -1px 1px rgba(0,0,0,.18);
  }
  .brand-name { font-size: 14px; font-weight: 600; letter-spacing: .04em; color: rgba(255,255,255,.82); }
  .card {
    position: relative; padding: 26px 24px 22px;
    border: 1px solid rgba(255,255,255,.12); border-radius: 20px;
    background: rgba(22,22,24,.82);
    box-shadow: 0 32px 90px rgba(0,0,0,.6), inset 0 1px rgba(255,255,255,.05);
    backdrop-filter: blur(30px) saturate(115%);
    animation: rise .35s cubic-bezier(.2,.8,.2,1);
    overflow: hidden;
  }
  .card::before {
    content: ""; position: absolute; top: 0; left: 50%; transform: translateX(-50%);
    width: 160px; height: 1px;
    background: linear-gradient(to right, transparent, rgba(255,255,255,.55), transparent);
  }
  @keyframes rise { from { opacity: 0; transform: translateY(10px) scale(.99); } }
  .lock {
    width: 52px; height: 52px; margin: 0 auto 14px; display: grid; place-items: center;
    border-radius: 15px; border: 1px solid rgba(255,255,255,.12);
    background: rgba(255,255,255,.05); color: rgba(255,255,255,.86);
  }
  h1 { margin: 0 0 6px; text-align: center; font-size: 18px; font-weight: 600; letter-spacing: -.02em; }
  .subtitle { margin: 0 0 18px; text-align: center; font-size: 11.5px; line-height: 1.55; color: rgba(255,255,255,.42); }
  .filebox {
    display: flex; align-items: center; gap: 10px; margin-bottom: 16px; padding: 10px 11px;
    border: 1px solid rgba(255,255,255,.08); border-radius: 12px; background: rgba(0,0,0,.3);
  }
  .filebox .fi {
    width: 30px; height: 30px; flex-shrink: 0; display: grid; place-items: center;
    border-radius: 8px; background: rgba(255,255,255,.05); color: rgba(255,255,255,.7);
  }
  .filebox .meta { min-width: 0; }
  .filebox .name { font-size: 11.5px; font-weight: 500; color: #fff; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .filebox .size { font-size: 9.5px; color: rgba(255,255,255,.34); margin-top: 1px; }
  label { display: block; margin-bottom: 6px; font-size: 10.5px; font-weight: 500; color: rgba(255,255,255,.5); }
  .field { position: relative; display: flex; align-items: center; }
  input[type=password], input[type=text] {
    width: 100%; height: 42px; padding: 0 42px 0 12px;
    border: 1px solid rgba(255,255,255,.1); border-radius: 11px;
    background: rgba(0,0,0,.34); color: #fff; font-size: 13px; outline: none;
    transition: border-color .18s, background .18s, box-shadow .18s;
  }
  input::placeholder { color: rgba(255,255,255,.24); }
  input:focus { border-color: rgba(255,255,255,.32); background: rgba(0,0,0,.46); box-shadow: 0 0 0 3px rgba(255,255,255,.045); }
  .eye {
    position: absolute; right: 6px; width: 30px; height: 30px; display: grid; place-items: center;
    border: 0; border-radius: 8px; background: transparent; color: rgba(255,255,255,.4); cursor: pointer;
  }
  .eye:hover { color: #fff; background: rgba(255,255,255,.06); }
  button.unlock {
    width: 100%; height: 43px; margin-top: 14px; display: inline-flex; align-items: center; justify-content: center; gap: 8px;
    border: 0; border-radius: 12px; background: #f4f4f5; color: #09090b;
    font-size: 12.5px; font-weight: 600; cursor: pointer;
    box-shadow: 0 10px 28px rgba(0,0,0,.35); transition: background .18s, transform .18s, opacity .18s;
  }
  button.unlock:hover:not(:disabled) { background: #fff; transform: translateY(-1px); }
  button.unlock:disabled { opacity: .55; cursor: not-allowed; }
  .msg { min-height: 18px; margin-top: 12px; text-align: center; font-size: 10.5px; line-height: 1.45; color: rgba(255,255,255,.4); }
  .msg.error { color: #fda4af; }
  .msg.ok { color: #6ee7b7; }
  .attempts { display: flex; align-items: center; justify-content: center; gap: 5px; margin-top: 12px; }
  .attempts i { width: 6px; height: 6px; border-radius: 50%; background: rgba(255,255,255,.18); }
  .attempts i.live { background: rgba(255,255,255,.6); }
  .attempts span { margin-left: 5px; font-size: 9.5px; color: rgba(255,255,255,.32); }
  .foot { margin-top: 14px; text-align: center; font-size: 9.5px; color: rgba(255,255,255,.24); }
  .success { display: none; text-align: center; }
  .success.show { display: block; animation: rise .35s cubic-bezier(.2,.8,.2,1); }
  .success .check {
    width: 54px; height: 54px; margin: 0 auto 12px; display: grid; place-items: center;
    border-radius: 15px; border: 1px solid rgba(52,211,153,.28); background: rgba(52,211,153,.1); color: #34d399;
  }
  .success h2 { margin: 0 0 6px; font-size: 17px; font-weight: 600; }
  .success p { margin: 0 0 16px; font-size: 11px; line-height: 1.55; color: rgba(255,255,255,.42); }
  .success .save {
    width: 100%; height: 42px; display: inline-flex; align-items: center; justify-content: center; gap: 8px;
    border: 1px solid rgba(255,255,255,.12); border-radius: 11px; background: rgba(255,255,255,.06);
    color: #fff; font-size: 11.5px; font-weight: 600; cursor: pointer;
  }
  .success .save:hover { background: rgba(255,255,255,.11); }
  .locked h1 { color: #fda4af; }
  .shake { animation: shake .32s ease; }
  @keyframes shake { 25% { transform: translateX(-5px); } 50% { transform: translateX(5px); } 75% { transform: translateX(-3px); } }
</style>
</head>
<body>
  <div class="shell">
    <div class="brand">
      <span class="brand-mark">X</span>
      <span class="brand-name">FILE XTRACTOR · SECURE SHARE</span>
    </div>

    <div class="card" id="card">
      <div id="unlockView">
        <div class="lock">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="11" width="18" height="11" rx="2"></rect>
            <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
          </svg>
        </div>
        <h1>Enter Password to decrypt</h1>
        <p class="subtitle">This file is encrypted. Enter the password you received from the sender to unlock and save it.</p>

        <div class="filebox">
          <span class="fi">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
              <path d="M6 2.8h8l4 4V21H6z"></path><path d="M14 3v5h4"></path>
            </svg>
          </span>
          <div class="meta">
            <div class="name">__FILENAME__</div>
            <div class="size">__SIZE__ · encrypted with AES-256-GCM</div>
          </div>
        </div>

        <form id="unlockForm" autocomplete="off">
          <label for="pw">Password</label>
          <div class="field">
            <input id="pw" type="password" placeholder="Enter password..." autofocus autocomplete="off" spellcheck="false" />
            <button type="button" class="eye" id="eye" aria-label="Show password">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7-10-7-10-7Z"></path><circle cx="12" cy="12" r="3"></circle>
              </svg>
            </button>
          </div>
          <button type="submit" class="unlock" id="unlockBtn">Unlock &amp; save file</button>
          <div class="msg" id="msg"></div>
          <div class="attempts" id="attempts">
            <i class="live"></i><i class="live"></i><span id="attemptText">2 attempts remaining</span>
          </div>
        </form>
        <div class="foot">Decryption happens locally in your browser · No internet required</div>
      </div>

      <div class="success" id="successView">
        <div class="check">
          <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M20 6 9 17l-5-5"></path>
          </svg>
        </div>
        <h2>File decrypted</h2>
        <p id="successText">Your file has been decrypted and the download should start automatically.</p>
        <button type="button" class="save" id="saveAgain">Download file again</button>
      </div>
    </div>
  </div>

  <script id="fxvault-data" type="application/json">__PAYLOAD__</script>
  <script>
  (function () {
    "use strict";
    var data = JSON.parse(document.getElementById("fxvault-data").textContent);
    var MAX_ATTEMPTS = 2;
    var attemptsLeft = MAX_ATTEMPTS;
    var decryptedBlob = null;
    var decryptedName = data.filename || "decrypted_file";

    var card = document.getElementById("card");
    var form = document.getElementById("unlockForm");
    var pw = document.getElementById("pw");
    var msg = document.getElementById("msg");
    var btn = document.getElementById("unlockBtn");
    var eye = document.getElementById("eye");
    var attemptText = document.getElementById("attemptText");
    var attemptsWrap = document.getElementById("attempts");
    var unlockView = document.getElementById("unlockView");
    var successView = document.getElementById("successView");
    var successText = document.getElementById("successText");
    var saveAgain = document.getElementById("saveAgain");

    function b64ToBytes(b64) {
      var bin = atob(b64);
      var out = new Uint8Array(bin.length);
      for (var i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
      return out;
    }

    function toHex(buffer) {
      var bytes = new Uint8Array(buffer);
      var hex = "";
      for (var i = 0; i < bytes.length; i++) hex += bytes[i].toString(16).padStart(2, "0");
      return hex;
    }

    function setMessage(text, kind) {
      msg.textContent = text || "";
      msg.className = "msg" + (kind ? " " + kind : "");
    }

    function updateAttempts() {
      attemptsWrap.innerHTML = "";
      for (var i = 0; i < MAX_ATTEMPTS; i++) {
        var dot = document.createElement("i");
        if (i < attemptsLeft) dot.className = "live";
        attemptsWrap.appendChild(dot);
      }
      var span = document.createElement("span");
      span.textContent = attemptsLeft + (attemptsLeft === 1 ? " attempt remaining" : " attempts remaining");
      attemptsWrap.appendChild(span);
    }

    function closeTab() {
      try { window.close(); } catch (e) {}
      try { window.open("", "_self"); window.close(); } catch (e) {}
      setTimeout(function () {
        try { location.replace("about:blank"); } catch (e) {}
      }, 200);
    }

    function lockOut() {
      unlockView.innerHTML =
        '<div class="locked" style="text-align:center;padding:14px 0">' +
        '<div class="lock" style="border-color:rgba(244,63,94,.3);background:rgba(244,63,94,.09);color:#fda4af">' +
        '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="11" width="18" height="11" rx="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path></svg>' +
        "</div>" +
        '<h1>Access locked</h1>' +
        '<p class="subtitle">Too many incorrect password attempts. This tab is closing for security.</p>' +
        "</div>";
      setTimeout(closeTab, 1100);
    }

    async function deriveKek(password, salt, iterations) {
      var enc = new TextEncoder();
      var baseKey = await crypto.subtle.importKey("raw", enc.encode(password), "PBKDF2", false, ["deriveBits"]);
      var bits = await crypto.subtle.deriveBits(
        { name: "PBKDF2", salt: salt, iterations: iterations, hash: "SHA-256" },
        baseKey,
        256
      );
      return crypto.subtle.importKey("raw", bits, { name: "AES-GCM" }, false, ["decrypt"]);
    }

    async function decryptFile(password) {
      var enc = new TextEncoder();
      var salt = b64ToBytes(data.kdf_salt);
      var wrapNonce = b64ToBytes(data.wrap_nonce);
      var wrappedKey = b64ToBytes(data.wrapped_key);
      var fileNonce = b64ToBytes(data.file_nonce);
      var ciphertext = b64ToBytes(data.ciphertext);
      var kek = await deriveKek(password, salt, data.kdf_iterations || 600000);
      var fileKeyRaw = await crypto.subtle.decrypt(
        { name: "AES-GCM", iv: wrapNonce, additionalData: enc.encode("wrap:" + data.vault_uid) },
        kek,
        wrappedKey
      );
      var fileKey = await crypto.subtle.importKey("raw", fileKeyRaw, { name: "AES-GCM" }, false, ["decrypt"]);
      var plain = await crypto.subtle.decrypt(
        { name: "AES-GCM", iv: fileNonce, additionalData: enc.encode("FXVAULT1:" + data.vault_uid) },
        fileKey,
        ciphertext
      );
      var digest = await crypto.subtle.digest("SHA-256", plain);
      if (data.sha256 && toHex(digest) !== data.sha256) {
        throw new Error("integrity");
      }
      return new Blob([plain], { type: data.mime_type || "application/octet-stream" });
    }

    function saveBlob() {
      if (!decryptedBlob) return;
      var url = URL.createObjectURL(decryptedBlob);
      var a = document.createElement("a");
      a.href = url;
      a.download = decryptedName;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(function () { URL.revokeObjectURL(url); }, 5000);
    }

    function showSuccess() {
      unlockView.style.display = "none";
      successView.classList.add("show");
      successText.textContent = decryptedName + " has been decrypted. If the download did not start, use the button below.";
      saveBlob();
    }

    form.addEventListener("submit", async function (event) {
      event.preventDefault();
      if (attemptsLeft <= 0) return;
      var password = pw.value;
      if (!password) {
        setMessage("Please enter the password.", "error");
        pw.focus();
        return;
      }
      btn.disabled = true;
      btn.textContent = "Decrypting...";
      setMessage("Verifying password and decrypting locally...", "");
      try {
        decryptedBlob = await decryptFile(password);
        setMessage("", "");
        showSuccess();
      } catch (err) {
        attemptsLeft -= 1;
        updateAttempts();
        card.classList.remove("shake");
        void card.offsetWidth;
        card.classList.add("shake");
        if (attemptsLeft <= 0) {
          setMessage("Incorrect password. Closing this tab.", "error");
          btn.textContent = "Locked";
          setTimeout(lockOut, 650);
        } else {
          setMessage("Incorrect password. " + attemptsLeft + (attemptsLeft === 1 ? " attempt" : " attempts") + " remaining.", "error");
          btn.disabled = false;
          btn.textContent = "Unlock & save file";
          pw.value = "";
          pw.focus();
        }
      }
    });

    eye.addEventListener("click", function () {
      pw.type = pw.type === "password" ? "text" : "password";
      pw.focus();
    });

    saveAgain.addEventListener("click", saveBlob);
    updateAttempts();
    pw.focus();
  })();
  </script>
</body>
</html>
"""


def _human_size(num: int) -> str:
    size = float(num or 0)
    for unit in ("B", "KB", "MB", "GB", "TB"):
        if size < 1024.0 or unit == "TB":
            return f"{size:.1f} {unit}" if unit != "B" else f"{int(size)} B"
        size /= 1024.0
    return f"{int(num)} B"


def render_vault_html(header: Dict[str, Any], ciphertext: bytes) -> bytes:
    """Build a self-contained HTML file that decrypts in any modern browser."""
    payload = dict(header)
    payload["ciphertext"] = base64.b64encode(ciphertext).decode("ascii")

    # Escape "<" so a filename containing "</script>" cannot break out of the JSON tag.
    payload_json = json.dumps(payload, separators=(",", ":"), ensure_ascii=False).replace("<", "\\u003c")

    filename = header.get("filename") or "encrypted_file"
    title = html.escape(filename)
    rendered = (
        _HTML_TEMPLATE.replace("__PAYLOAD__", payload_json)
        .replace("__FILENAME__", title)
        .replace("__TITLE__", title)
        .replace("__SIZE__", _human_size(int(header.get("size_bytes") or 0)))
    )
    return rendered.encode("utf-8")
