"""
vault_service.py — Encrypted file sharing vault for FILE XTRACTOR.

Design:
  • Every uploaded file (any extension) is encrypted with AES-256-GCM using a
    fresh random 256-bit file key.
  • The file key is wrapped with a key derived from the user's share password
    via PBKDF2-HMAC-SHA256 (WebCrypto-compatible), so the same encrypted file
    can be decrypted both in-app and by a standalone browser-openable HTML file.
  • A separate high-entropy "decryption key" (FXK-XXXX-XXXX-XXXX-XXXX) is
    generated and shown once to the sender. Sharing the encrypted browser-openable
    .html file lets the recipient decrypt it with just the share password.
    file + decryption key + password forms a two-step verification flow:
        Step 1: possession of the decryption key (verified before password)
        Step 2: the share password (unwraps the file key)
  • The encrypted container is fully self-describing, so it can be shared
    outside the app and decrypted later by uploading it here.
"""

from __future__ import annotations

import base64
import hashlib
import json
import logging
import mimetypes
import os
import secrets
import struct
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

import argon2
from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

from intellifile.database import Database
from intellifile.paths import application_data_dir
from intellifile.vault_html import render_vault_html

logger = logging.getLogger(__name__)

MAGIC = b"FXVAULT1\n"
KEY_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
PBKDF2_ITERATIONS = 600_000
# Legacy scrypt parameters (kept so older containers can still be decrypted).
SCRYPT_N = 32768
SCRYPT_R = 8
SCRYPT_P = 1
MAX_FILE_BYTES = 512 * 1024 * 1024  # 512 MB safety cap for local uploads


class VaultError(Exception):
    """User-facing vault error with a safe message."""


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def normalize_key(key: str) -> str:
    """Normalize a decryption key to uppercase alphanumerics without separators."""
    raw = "".join(ch for ch in (key or "").upper() if ch.isalnum())
    if raw.startswith("FXK"):
        raw = raw[3:]
    return raw


def format_key(raw: str) -> str:
    groups = [raw[i : i + 4] for i in range(0, len(raw), 4)]
    return "FXK-" + "-".join(groups)


def generate_decryption_key() -> Tuple[str, str]:
    """Return (formatted_key, normalized_key)."""
    raw = "".join(secrets.choice(KEY_ALPHABET) for _ in range(16))
    return format_key(raw), raw


def _derive_kek(
    password: str,
    salt: bytes,
    kdf: str = "pbkdf2-sha256",
    iterations: int = PBKDF2_ITERATIONS,
) -> bytes:
    if kdf == "scrypt":
        return hashlib.scrypt(
            password.encode("utf-8"),
            salt=salt,
            n=SCRYPT_N,
            r=SCRYPT_R,
            p=SCRYPT_P,
            dklen=32,
            maxmem=128 * 1024 * 1024,
        )
    return hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, int(iterations), dklen=32)


def _key_check(norm_key: str, vault_uid: str) -> str:
    return hashlib.sha256(f"{norm_key}:{vault_uid}".encode("utf-8")).hexdigest()


def _build_container(header: Dict[str, Any], ciphertext: bytes) -> bytes:
    header_bytes = json.dumps(header, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return MAGIC + struct.pack(">I", len(header_bytes)) + header_bytes + ciphertext


def parse_container(blob: bytes) -> Tuple[Dict[str, Any], bytes]:
    """Parse either a binary .fxvault container or a browser-openable HTML share file."""
    stripped = blob.lstrip()
    if stripped.startswith(b"<!DOCTYPE html") or stripped.startswith(b"<html") or b'id="fxvault-data"' in blob:
        return _parse_html_container(blob)
    if not blob.startswith(MAGIC):
        raise VaultError("This file is not a valid encrypted container.")
    offset = len(MAGIC)
    if len(blob) < offset + 4:
        raise VaultError("Encrypted container is truncated.")
    (header_len,) = struct.unpack(">I", blob[offset : offset + 4])
    offset += 4
    if header_len <= 0 or len(blob) < offset + header_len:
        raise VaultError("Encrypted container header is corrupted.")
    try:
        header = json.loads(blob[offset : offset + header_len].decode("utf-8"))
    except Exception as exc:
        raise VaultError("Encrypted container header could not be decoded.") from exc
    if not isinstance(header, dict) or header.get("version") != 1:
        raise VaultError("Unsupported encrypted container version.")
    return header, blob[offset + header_len :]


def _parse_html_container(blob: bytes) -> Tuple[Dict[str, Any], bytes]:
    """Extract the embedded JSON payload + ciphertext from an HTML share file."""
    text = blob.decode("utf-8", errors="replace")
    marker = 'id="fxvault-data"'
    start = text.find(marker)
    if start == -1:
        raise VaultError("HTML file does not contain encrypted file data.")
    tag_start = text.find(">", start)
    tag_end = text.find("</script>", tag_start)
    if tag_start == -1 or tag_end == -1:
        raise VaultError("Encrypted HTML payload is incomplete.")
    raw = text[tag_start + 1 : tag_end].strip()
    try:
        header = json.loads(raw)
    except Exception as exc:
        raise VaultError("Encrypted HTML payload could not be decoded.") from exc
    if not isinstance(header, dict) or header.get("version") != 1:
        raise VaultError("Unsupported encrypted container version.")
    ciphertext_b64 = header.pop("ciphertext", None)
    if not ciphertext_b64:
        raise VaultError("Encrypted HTML payload is missing the ciphertext.")
    try:
        ciphertext = base64.b64decode(ciphertext_b64)
    except Exception as exc:
        raise VaultError("Encrypted HTML payload ciphertext is corrupted.") from exc
    return header, ciphertext


class VaultService:
    """Encrypt, store, list, and decrypt shared files."""

    def __init__(self, db: Database):
        self.db = db
        self.ph = argon2.PasswordHasher(
            time_cost=2,
            memory_cost=65536,
            parallelism=1,
            hash_len=32,
            salt_len=16,
        )
        self.vault_dir = application_data_dir() / "vault"
        self.vault_dir.mkdir(parents=True, exist_ok=True)
        self._ensure_schema()

    def _ensure_schema(self) -> None:
        with self.db.connection() as conn:
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS vault_items (
                    id INTEGER PRIMARY KEY,
                    vault_uid TEXT NOT NULL UNIQUE,
                    user_id INTEGER,
                    owner_username TEXT,
                    original_filename TEXT NOT NULL,
                    extension TEXT,
                    mime_type TEXT,
                    size_bytes INTEGER NOT NULL,
                    encrypted_size INTEGER NOT NULL,
                    note TEXT,
                    key_hash TEXT NOT NULL,
                    key_check TEXT NOT NULL,
                    password_hash TEXT NOT NULL,
                    blob_path TEXT NOT NULL,
                    sha256_original TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    last_accessed_at TEXT,
                    download_count INTEGER DEFAULT 0
                );

                CREATE INDEX IF NOT EXISTS idx_vault_items_user ON vault_items(user_id);
                """
            )

    @staticmethod
    def _public_item(row: Any) -> Dict[str, Any]:
        return {
            "id": row["id"],
            "vault_uid": row["vault_uid"],
            "user_id": row["user_id"],
            "owner_username": row["owner_username"] or "",
            "filename": row["original_filename"],
            "extension": row["extension"] or "",
            "mime_type": row["mime_type"] or "application/octet-stream",
            "size_bytes": row["size_bytes"],
            "encrypted_size": row["encrypted_size"],
            "note": row["note"] or "",
            "created_at": row["created_at"],
            "last_accessed_at": row["last_accessed_at"],
            "download_count": row["download_count"] or 0,
        }

    # ── Encrypt ──────────────────────────────────────────────────────────────

    def encrypt_file(
        self,
        filename: str,
        data: bytes,
        password: str,
        note: Optional[str] = None,
        user: Optional[Dict[str, Any]] = None,
    ) -> Dict[str, Any]:
        if not data:
            raise VaultError("The selected file is empty.")
        if len(data) > MAX_FILE_BYTES:
            raise VaultError("File exceeds the 512 MB vault upload limit.")
        if not password or len(password) < 6:
            raise VaultError("Share password must be at least 6 characters long.")
        if len(password) > 256:
            raise VaultError("Share password is too long.")

        safe_name = Path(filename or "file.bin").name or "file.bin"
        ext = Path(safe_name).suffix.lower()
        mime_type = mimetypes.guess_type(safe_name)[0] or "application/octet-stream"

        vault_uid = secrets.token_hex(12)
        file_key = os.urandom(32)
        file_nonce = os.urandom(12)
        wrap_nonce = os.urandom(12)
        salt = os.urandom(16)

        aad = f"FXVAULT1:{vault_uid}".encode("utf-8")
        ciphertext = AESGCM(file_key).encrypt(file_nonce, data, aad)
        kek = _derive_kek(password, salt, "pbkdf2-sha256", PBKDF2_ITERATIONS)
        wrapped_key = AESGCM(kek).encrypt(wrap_nonce, file_key, f"wrap:{vault_uid}".encode("utf-8"))

        formatted_key, norm_key = generate_decryption_key()
        check = _key_check(norm_key, vault_uid)
        sha_original = hashlib.sha256(data).hexdigest()
        created_at = _now_iso()

        header = {
            "version": 1,
            "vault_uid": vault_uid,
            "filename": safe_name,
            "mime_type": mime_type,
            "size_bytes": len(data),
            "sha256": sha_original,
            "kdf": "pbkdf2-sha256",
            "kdf_iterations": PBKDF2_ITERATIONS,
            "kdf_salt": base64.b64encode(salt).decode("ascii"),
            "wrap_nonce": base64.b64encode(wrap_nonce).decode("ascii"),
            "wrapped_key": base64.b64encode(wrapped_key).decode("ascii"),
            "file_nonce": base64.b64encode(file_nonce).decode("ascii"),
            "key_check": check,
            "created_at": created_at,
        }
        container = _build_container(header, ciphertext)

        blob_path = self.vault_dir / f"{vault_uid}.fxvault"
        blob_path.write_bytes(container)

        key_hash = self.ph.hash(norm_key)
        password_hash = self.ph.hash(password)

        with self.db.connection() as conn:
            cur = conn.execute(
                """
                INSERT INTO vault_items (
                    vault_uid, user_id, owner_username, original_filename, extension,
                    mime_type, size_bytes, encrypted_size, note, key_hash, key_check,
                    password_hash, blob_path, sha256_original, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    vault_uid,
                    user["id"] if user else None,
                    user["username"] if user else "",
                    safe_name,
                    ext,
                    mime_type,
                    len(data),
                    len(container),
                    (note or "").strip()[:280],
                    key_hash,
                    check,
                    password_hash,
                    str(blob_path),
                    sha_original,
                    created_at,
                ),
            )
            item_id = cur.lastrowid
            row = conn.execute("SELECT * FROM vault_items WHERE id = ?", (item_id,)).fetchone()

        logger.info("Encrypted '%s' (%d bytes) into vault item %s", safe_name, len(data), vault_uid)
        return {
            "item": self._public_item(row),
            "decryption_key": formatted_key,
            "download_url": f"/api/vault/{vault_uid}/download",
            "instructions": [
                "Send the encrypted .html file to the recipient. They can open it in any browser.",
                "The recipient enters the share password (2 attempts) to decrypt and save the original file.",
                "Keep the Decryption Key private — it is only needed for in-app decryption.",
            ],
        }

    # ── Key verification (Step 1) ────────────────────────────────────────────

    def verify_key(
        self,
        decryption_key: str,
        vault_uid: Optional[str] = None,
        blob: Optional[bytes] = None,
    ) -> Dict[str, Any]:
        norm = normalize_key(decryption_key)
        if len(norm) != 16:
            raise VaultError("Decryption key must be 16 characters (format FXK-XXXX-XXXX-XXXX-XXXX).")

        header: Optional[Dict[str, Any]] = None
        if blob is not None:
            header, _ = parse_container(blob)
            uid = header["vault_uid"]
            check = header.get("key_check")
            filename = header.get("filename")
        else:
            if not vault_uid:
                raise VaultError("Provide a vault ID or upload an encrypted share file.")
            with self.db.connection() as conn:
                row = conn.execute(
                    "SELECT * FROM vault_items WHERE vault_uid = ?", (vault_uid,)
                ).fetchone()
            if not row:
                raise VaultError("Vault item not found.")
            uid = row["vault_uid"]
            check = row["key_check"]
            filename = row["original_filename"]

        expected = _key_check(norm, uid)
        if not check or not secrets.compare_digest(expected, check):
            raise VaultError("Invalid decryption key for this encrypted file.")
        return {"verified": True, "vault_uid": uid, "filename": filename}

    # ── Decrypt (Step 2) ─────────────────────────────────────────────────────

    def decrypt(
        self,
        decryption_key: str,
        password: str,
        vault_uid: Optional[str] = None,
        blob: Optional[bytes] = None,
    ) -> Tuple[str, str, bytes, Dict[str, Any]]:
        """Returns (filename, mime_type, plaintext_bytes, header)."""
        norm = normalize_key(decryption_key)
        if len(norm) != 16:
            raise VaultError("Decryption key must be 16 characters (format FXK-XXXX-XXXX-XXXX-XXXX).")
        if not password:
            raise VaultError("Enter the share password to complete verification.")

        if blob is not None:
            header, ciphertext = parse_container(blob)
            uid = header["vault_uid"]
        else:
            if not vault_uid:
                raise VaultError("Provide a vault ID or upload an encrypted share file.")
            with self.db.connection() as conn:
                row = conn.execute(
                    "SELECT * FROM vault_items WHERE vault_uid = ?", (vault_uid,)
                ).fetchone()
            if not row:
                raise VaultError("Vault item not found.")
            blob_path = Path(row["blob_path"])
            if not blob_path.exists():
                raise VaultError("Encrypted blob is missing from the local vault store.")
            header, ciphertext = parse_container(blob_path.read_bytes())
            uid = header["vault_uid"]

        expected = _key_check(norm, uid)
        if not secrets.compare_digest(expected, str(header.get("key_check") or "")):
            raise VaultError("Invalid decryption key for this encrypted file.")

        try:
            salt = base64.b64decode(header["kdf_salt"])
            wrap_nonce = base64.b64decode(header["wrap_nonce"])
            wrapped_key = base64.b64decode(header["wrapped_key"])
            file_nonce = base64.b64decode(header["file_nonce"])
        except Exception as exc:
            raise VaultError("Encrypted container metadata is corrupted.") from exc

        try:
            kek = _derive_kek(
                password,
                salt,
                str(header.get("kdf") or "scrypt"),
                int(header.get("kdf_iterations") or PBKDF2_ITERATIONS),
            )
            file_key = AESGCM(kek).decrypt(wrap_nonce, wrapped_key, f"wrap:{uid}".encode("utf-8"))
        except InvalidTag as exc:
            raise VaultError("Incorrect share password. Verification failed.") from exc
        except Exception as exc:
            raise VaultError("Unable to derive the decryption key.") from exc

        try:
            plaintext = AESGCM(file_key).decrypt(
                file_nonce, ciphertext, f"FXVAULT1:{uid}".encode("utf-8")
            )
        except InvalidTag as exc:
            raise VaultError("Decryption failed: the encrypted file appears to be tampered with.") from exc

        sha_expected = header.get("sha256")
        if sha_expected and hashlib.sha256(plaintext).hexdigest() != sha_expected:
            raise VaultError("Integrity check failed: decrypted content does not match the original hash.")

        filename = header.get("filename") or "decrypted_file.bin"
        mime_type = header.get("mime_type") or "application/octet-stream"

        try:
            with self.db.connection() as conn:
                conn.execute(
                    """
                    UPDATE vault_items
                    SET download_count = COALESCE(download_count, 0) + 1, last_accessed_at = ?
                    WHERE vault_uid = ?
                    """,
                    (_now_iso(), uid),
                )
        except Exception:
            pass

        return filename, mime_type, plaintext, header

    # ── Listing / download / delete ──────────────────────────────────────────

    def list_items(self, user: Optional[Dict[str, Any]] = None) -> List[Dict[str, Any]]:
        with self.db.connection() as conn:
            if user and user.get("role") != "admin":
                rows = conn.execute(
                    "SELECT * FROM vault_items WHERE user_id = ? ORDER BY id DESC",
                    (user["id"],),
                ).fetchall()
            else:
                rows = conn.execute("SELECT * FROM vault_items ORDER BY id DESC").fetchall()
            return [self._public_item(r) for r in rows]

    def get_blob(self, vault_uid: str) -> Tuple[str, bytes]:
        with self.db.connection() as conn:
            row = conn.execute(
                "SELECT * FROM vault_items WHERE vault_uid = ?", (vault_uid,)
            ).fetchone()
        if not row:
            raise VaultError("Vault item not found.")
        blob_path = Path(row["blob_path"])
        if not blob_path.exists():
            raise VaultError("Encrypted blob is missing from the local vault store.")
        header, ciphertext = parse_container(blob_path.read_bytes())
        base_name = Path(row["original_filename"]).name
        if str(header.get("kdf") or "scrypt") != "pbkdf2-sha256":
            return f"{base_name}.fxvault", blob_path.read_bytes()
        return f"{base_name}.html", render_vault_html(header, ciphertext)

    def delete_item(self, vault_uid: str, user: Optional[Dict[str, Any]] = None) -> None:
        with self.db.connection() as conn:
            row = conn.execute(
                "SELECT * FROM vault_items WHERE vault_uid = ?", (vault_uid,)
            ).fetchone()
            if not row:
                raise VaultError("Vault item not found.")
            if user and user.get("role") != "admin" and row["user_id"] != user["id"]:
                raise VaultError("You can only delete vault items that you created.")
            blob_path = Path(row["blob_path"])
            try:
                if blob_path.exists():
                    blob_path.unlink()
            except Exception:
                pass
            conn.execute("DELETE FROM vault_items WHERE vault_uid = ?", (vault_uid,))
