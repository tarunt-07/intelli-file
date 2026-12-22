"""
auth_service.py — Local user authentication portal for FILE XTRACTOR.

Provides offline account registration, Argon2id password hashing, and
SQLite-backed bearer sessions. No external services are contacted.
"""

from __future__ import annotations

import hashlib
import logging
import re
import secrets
import time
from datetime import datetime, timezone
from typing import Any, Dict, List, Optional, Tuple

import argon2

from intellifile.database import Database
from intellifile.privacy_service import PrivacyService, write_audit

logger = logging.getLogger(__name__)

USERNAME_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{2,31}$")
SESSION_TTL_SECONDS = 7 * 24 * 60 * 60  # 7 days on a local workstation
MAX_FAILED_LOGINS = 5
LOCKOUT_SECONDS = 60


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def _token_hash(token: str) -> str:
    return hashlib.sha256(token.encode("utf-8")).hexdigest()


class AuthService:
    """Manages local user accounts and authenticated sessions."""

    def __init__(self, db: Database):
        self.db = db
        self.ph = argon2.PasswordHasher(
            time_cost=2,
            memory_cost=65536,
            parallelism=1,
            hash_len=32,
            salt_len=16,
        )
        self._ensure_schema()
        # Create the full secure data schema (profiles, consents, permissions,
        # audit) up-front so the database is always complete and organized.
        PrivacyService(self.db)

    def _ensure_schema(self) -> None:
        with self.db.connection() as conn:
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS app_users (
                    id INTEGER PRIMARY KEY,
                    username TEXT NOT NULL UNIQUE,
                    display_name TEXT NOT NULL,
                    email TEXT,
                    password_hash TEXT NOT NULL,
                    role TEXT NOT NULL DEFAULT 'member',
                    created_at TEXT NOT NULL,
                    last_login_at TEXT
                );

                CREATE TABLE IF NOT EXISTS app_sessions (
                    token_hash TEXT PRIMARY KEY,
                    user_id INTEGER NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
                    created_at REAL NOT NULL,
                    expires_at REAL NOT NULL,
                    last_seen_at REAL
                );

                CREATE INDEX IF NOT EXISTS idx_app_sessions_user ON app_sessions(user_id);

                CREATE TABLE IF NOT EXISTS audit_log (
                    id INTEGER PRIMARY KEY,
                    user_id INTEGER,
                    actor_username TEXT,
                    action TEXT NOT NULL,
                    target TEXT,
                    detail TEXT,
                    created_at TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_audit_user_time
                    ON audit_log(user_id, created_at DESC);
                """
            )

            user_cols = [r["name"] for r in conn.execute("PRAGMA table_info(app_users)")]
            if "failed_login_count" not in user_cols:
                conn.execute(
                    "ALTER TABLE app_users ADD COLUMN failed_login_count INTEGER NOT NULL DEFAULT 0"
                )
            if "locked_until" not in user_cols:
                conn.execute(
                    "ALTER TABLE app_users ADD COLUMN locked_until REAL NOT NULL DEFAULT 0"
                )

            session_cols = [r["name"] for r in conn.execute("PRAGMA table_info(app_sessions)")]
            if session_cols and "token_hash" not in session_cols:
                conn.execute("ALTER TABLE app_sessions RENAME TO app_sessions_legacy")
                conn.execute(
                    """
                    CREATE TABLE app_sessions (
                        token_hash TEXT PRIMARY KEY,
                        user_id INTEGER NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
                        created_at REAL NOT NULL,
                        expires_at REAL NOT NULL,
                        last_seen_at REAL
                    )
                    """
                )
                legacy = conn.execute(
                    "SELECT token, user_id, created_at, expires_at FROM app_sessions_legacy"
                ).fetchall()
                for r in legacy:
                    conn.execute(
                        "INSERT OR REPLACE INTO app_sessions (token_hash, user_id, created_at, expires_at, last_seen_at) VALUES (?, ?, ?, ?, ?)",
                        (_token_hash(r["token"]), r["user_id"], r["created_at"], r["expires_at"], None),
                    )
                conn.execute("DROP TABLE app_sessions_legacy")
                logger.info("Migrated %d session(s) to hashed-token storage", len(legacy))

    # ── Helpers ──────────────────────────────────────────────────────────────

    @staticmethod
    def normalize_username(username: str) -> str:
        return (username or "").strip().lower()

    @staticmethod
    def _public_user(row: Any) -> Dict[str, Any]:
        return {
            "id": row["id"],
            "username": row["username"],
            "display_name": row["display_name"],
            "email": row["email"] or "",
            "role": row["role"],
            "created_at": row["created_at"],
            "last_login_at": row["last_login_at"],
        }

    # ── Account lifecycle ────────────────────────────────────────────────────

    def user_count(self) -> int:
        with self.db.connection() as conn:
            row = conn.execute("SELECT COUNT(*) AS c FROM app_users").fetchone()
            return int(row["c"]) if row else 0

    def has_users(self) -> bool:
        return self.user_count() > 0

    def register(
        self,
        username: str,
        password: str,
        display_name: Optional[str] = None,
        email: Optional[str] = None,
    ) -> Tuple[Optional[Dict[str, Any]], Optional[str]]:
        """Create a new local account. Returns (user, error)."""
        norm = self.normalize_username(username)
        if not USERNAME_RE.match(norm):
            return None, (
                "Username must be 3-32 characters: lowercase letters, numbers, "
                "dots, dashes or underscores."
            )
        if not password or len(password) < 6:
            return None, "Password must be at least 6 characters long."
        if len(password) > 256:
            return None, "Password is too long."

        email_clean = (email or "").strip() or None
        if email_clean and ("@" not in email_clean or "." not in email_clean.split("@")[-1]):
            return None, "Please enter a valid email address or leave it blank."

        display = (display_name or "").strip() or norm
        if len(display) > 64:
            return None, "Display name must be 64 characters or fewer."

        with self.db.connection() as conn:
            existing = conn.execute(
                "SELECT id FROM app_users WHERE username = ?", (norm,)
            ).fetchone()
            if existing:
                return None, "That username is already registered on this device."

            is_first = conn.execute("SELECT COUNT(*) AS c FROM app_users").fetchone()["c"] == 0
            pwd_hash = self.ph.hash(password)
            cur = conn.execute(
                """
                INSERT INTO app_users (username, display_name, email, password_hash, role, created_at)
                VALUES (?, ?, ?, ?, ?, ?)
                """,
                (norm, display, email_clean, pwd_hash, "admin" if is_first else "member", _now_iso()),
            )
            user_id = cur.lastrowid

            row = conn.execute("SELECT * FROM app_users WHERE id = ?", (user_id,)).fetchone()
            write_audit(
                conn,
                user_id,
                "auth.register",
                target=norm,
                detail=f"role={row['role']}",
                actor_username=norm,
            )
            logger.info("Registered local account '%s' (role=%s)", norm, row["role"])
            return self._public_user(row), None

    def login(self, username: str, password: str) -> Tuple[Optional[Dict[str, Any]], Optional[str], Optional[str]]:
        """Verify credentials and open a session. Returns (user, token, error)."""
        norm = self.normalize_username(username)
        if not norm or not password:
            return None, None, "Enter your username and password."

        with self.db.connection() as conn:
            row = conn.execute("SELECT * FROM app_users WHERE username = ?", (norm,)).fetchone()
            if not row:
                return None, None, "No account found with that username on this device."

            locked_until = float(row["locked_until"] or 0)
            if locked_until > time.time():
                wait = int(locked_until - time.time()) + 1
                return None, None, f"Account locked. Try again in {wait} seconds."

            try:
                self.ph.verify(row["password_hash"], password)
            except argon2.exceptions.VerifyMismatchError:
                failed = int(row["failed_login_count"] or 0) + 1
                lock_until = time.time() + LOCKOUT_SECONDS if failed >= MAX_FAILED_LOGINS else 0
                conn.execute(
                    "UPDATE app_users SET failed_login_count = ?, locked_until = ? WHERE id = ?",
                    (failed, lock_until, row["id"]),
                )
                write_audit(
                    conn,
                    row["id"],
                    "auth.login_failed",
                    target=norm,
                    detail=f"attempt={failed}",
                    actor_username=norm,
                )
                if lock_until:
                    return None, None, (
                        f"Too many failed attempts. Account locked for {LOCKOUT_SECONDS} seconds."
                    )
                return None, None, "Incorrect password. Please try again."
            except argon2.exceptions.InvalidHashError:
                return None, None, "Stored credential is corrupted. Contact the administrator."

            if self.ph.check_needs_rehash(row["password_hash"]):
                try:
                    new_hash = self.ph.hash(password)
                    conn.execute(
                        "UPDATE app_users SET password_hash = ? WHERE id = ?",
                        (new_hash, row["id"]),
                    )
                except Exception:
                    pass

            token = secrets.token_urlsafe(32)
            now = time.time()
            conn.execute(
                "INSERT INTO app_sessions (token_hash, user_id, created_at, expires_at, last_seen_at) VALUES (?, ?, ?, ?, ?)",
                (_token_hash(token), row["id"], now, now + SESSION_TTL_SECONDS, now),
            )
            conn.execute(
                "UPDATE app_users SET last_login_at = ?, failed_login_count = 0, locked_until = 0 WHERE id = ?",
                (_now_iso(), row["id"]),
            )
            write_audit(
                conn,
                row["id"],
                "auth.login",
                target=norm,
                actor_username=norm,
            )
            updated = conn.execute("SELECT * FROM app_users WHERE id = ?", (row["id"],)).fetchone()
            return self._public_user(updated), token, None

    def logout(self, token: Optional[str]) -> None:
        if not token:
            return
        with self.db.connection() as conn:
            row = conn.execute(
                """
                SELECT u.id, u.username FROM app_sessions s
                JOIN app_users u ON u.id = s.user_id
                WHERE s.token_hash = ?
                """,
                (_token_hash(token),),
            ).fetchone()
            conn.execute("DELETE FROM app_sessions WHERE token_hash = ?", (_token_hash(token),))
            if row:
                write_audit(
                    conn,
                    row["id"],
                    "auth.logout",
                    actor_username=row["username"],
                )

    def get_user_by_token(self, token: Optional[str]) -> Optional[Dict[str, Any]]:
        if not token:
            return None
        now = time.time()
        with self.db.connection() as conn:
            conn.execute("DELETE FROM app_sessions WHERE expires_at < ?", (now,))
            row = conn.execute(
                """
                SELECT u.* FROM app_sessions s
                JOIN app_users u ON u.id = s.user_id
                WHERE s.token_hash = ? AND s.expires_at >= ?
                """,
                (_token_hash(token), now),
            ).fetchone()
            if row:
                conn.execute(
                    "UPDATE app_sessions SET last_seen_at = ? WHERE token_hash = ?",
                    (now, _token_hash(token)),
                )
            return self._public_user(row) if row else None

    def list_users(self) -> List[Dict[str, Any]]:
        with self.db.connection() as conn:
            rows = conn.execute(
                "SELECT id, username, display_name, email, role, created_at, last_login_at "
                "FROM app_users ORDER BY id ASC"
            ).fetchall()
            return [self._public_user(r) for r in rows]

    def change_password(
        self, user_id: int, current_password: str, new_password: str
    ) -> Tuple[bool, str]:
        if not new_password or len(new_password) < 6:
            return False, "New password must be at least 6 characters long."
        with self.db.connection() as conn:
            row = conn.execute("SELECT * FROM app_users WHERE id = ?", (user_id,)).fetchone()
            if not row:
                return False, "Account not found."
            try:
                self.ph.verify(row["password_hash"], current_password)
            except Exception:
                return False, "Current password is incorrect."
            new_hash = self.ph.hash(new_password)
            conn.execute(
                "UPDATE app_users SET password_hash = ? WHERE id = ?", (new_hash, user_id)
            )
            conn.execute("DELETE FROM app_sessions WHERE user_id = ?", (user_id,))
            write_audit(
                conn,
                user_id,
                "auth.password_change",
                actor_username=row["username"],
            )
            return True, "Password updated. Please sign in again."
