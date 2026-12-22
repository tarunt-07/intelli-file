"""
privacy_service.py — Privacy policy, per-user permissions, profiles, and audit trail.

This module owns the "secure data organization" layer for FILE XTRACTOR:
  • user_profiles        — per-account settings / storage metadata
  • privacy_acceptances  — versioned record of policy consent
  • user_permissions     — explicit, revocable permission grants
  • audit_log            — append-only security/activity trail

All data stays inside the local SQLite database; no network calls are made.
"""

from __future__ import annotations

import json
import logging
import sqlite3
from datetime import datetime, timezone
from typing import Any, Dict, List, Optional

from intellifile.database import Database

logger = logging.getLogger(__name__)

POLICY_VERSION = "2026.1"
POLICY_UPDATED = "2026-12-22"
POLICY_TITLE = "Privacy & Data Protection"

POLICY_SECTIONS: List[Dict[str, str]] = [
    {
        "icon": "shield",
        "title": "100% offline by design",
        "body": "FILE XTRACTOR runs entirely on this device. Your files, searches and vault never leave your machine, and no telemetry or cloud service is contacted.",
    },
    {
        "icon": "lock",
        "title": "Encrypted at rest",
        "body": "Vault files use AES-256-GCM with per-file keys wrapped by a PBKDF2-SHA256 key derived from your share password. Decryption happens locally in the app or in the recipient's browser.",
    },
    {
        "icon": "key",
        "title": "Credentials protected",
        "body": "Passwords are hashed with Argon2id (memory-hard, salted). Session tokens are stored only as SHA-256 hashes, so a database copy cannot be replayed to sign in.",
    },
    {
        "icon": "eyeOff",
        "title": "Zero tracking",
        "body": "No analytics, advertising identifiers, crash uploads, or remote logging. The only records kept are the local audit events you can review and clear.",
    },
    {
        "icon": "trash",
        "title": "You control deletion",
        "body": "Deleting a vault item removes its encrypted blob and metadata immediately. The database runs with secure_delete so removed pages are overwritten.",
    },
    {
        "icon": "shieldCheck",
        "title": "Least-privilege permissions",
        "body": "Optional capabilities are off unless you explicitly grant them below. You can change or revoke any permission at any time from your account settings.",
    },
]

PERMISSIONS: List[Dict[str, Any]] = [
    {
        "key": "file_indexing",
        "label": "Local file indexing",
        "description": "Scan folders you choose and build an on-device search index.",
        "icon": "search",
        "default": True,
        "required": False,
    },
    {
        "key": "content_extraction",
        "label": "Document text extraction",
        "description": "Read text and OCR from documents so they become searchable.",
        "icon": "file",
        "default": True,
        "required": False,
    },
    {
        "key": "media_analysis",
        "label": "Image & media analysis",
        "description": "Generate local thumbnails and metadata for images and video.",
        "icon": "image",
        "default": False,
        "required": False,
    },
    {
        "key": "vault_storage",
        "label": "Encrypted vault storage",
        "description": "Create and store AES-256-GCM encrypted files in the local vault.",
        "icon": "fileLock",
        "default": True,
        "required": False,
    },
    {
        "key": "crash_diagnostics",
        "label": "Local diagnostics",
        "description": "Write diagnostic logs on this device to help troubleshoot failures.",
        "icon": "alert",
        "default": False,
        "required": False,
    },
    {
        "key": "usage_insights",
        "label": "Local usage insights",
        "description": "Show private, on-device statistics about your own usage.",
        "icon": "analysis",
        "default": False,
        "required": False,
    },
]

PERMISSION_MAP = {p["key"]: p for p in PERMISSIONS}


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def write_audit(
    conn: sqlite3.Connection,
    user_id: Optional[int],
    action: str,
    target: Optional[str] = None,
    detail: Optional[str] = None,
    actor_username: Optional[str] = None,
) -> None:
    """Append a security/activity event. Never raises into the caller."""
    try:
        conn.execute(
            """
            INSERT INTO audit_log (user_id, actor_username, action, target, detail, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            """,
            (user_id, actor_username, action, target, detail, _now_iso()),
        )
    except Exception:
        logger.debug("audit write skipped for %s", action, exc_info=True)


class PrivacyService:
    """Owns profiles, consent, permissions, and the audit trail."""

    def __init__(self, db: Database):
        self.db = db
        self._ensure_schema()

    def _ensure_schema(self) -> None:
        with self.db.connection() as conn:
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS user_profiles (
                    user_id INTEGER PRIMARY KEY REFERENCES app_users(id) ON DELETE CASCADE,
                    avatar_color TEXT NOT NULL DEFAULT '#e5e5e5',
                    storage_quota_bytes INTEGER NOT NULL DEFAULT 1073741824,
                    preferences_json TEXT NOT NULL DEFAULT '{}',
                    onboarding_completed INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS privacy_acceptances (
                    id INTEGER PRIMARY KEY,
                    user_id INTEGER NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
                    policy_version TEXT NOT NULL,
                    accepted_at TEXT NOT NULL,
                    UNIQUE(user_id, policy_version)
                );

                CREATE TABLE IF NOT EXISTS user_permissions (
                    user_id INTEGER NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
                    permission_key TEXT NOT NULL,
                    granted INTEGER NOT NULL DEFAULT 0,
                    updated_at TEXT NOT NULL,
                    PRIMARY KEY (user_id, permission_key)
                );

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
                CREATE INDEX IF NOT EXISTS idx_audit_action_time
                    ON audit_log(action, created_at DESC);
                CREATE INDEX IF NOT EXISTS idx_privacy_accept_user
                    ON privacy_acceptances(user_id, policy_version);
                """
            )

    # ── Profiles ─────────────────────────────────────────────────────────────

    def ensure_profile(self, user_id: int) -> None:
        now = _now_iso()
        with self.db.connection() as conn:
            conn.execute(
                """
                INSERT OR IGNORE INTO user_profiles
                    (user_id, avatar_color, storage_quota_bytes, preferences_json, onboarding_completed, created_at, updated_at)
                VALUES (?, '#e5e5e5', 1073741824, '{}', 0, ?, ?)
                """,
                (user_id, now, now),
            )
            for perm in PERMISSIONS:
                conn.execute(
                    """
                    INSERT OR IGNORE INTO user_permissions (user_id, permission_key, granted, updated_at)
                    VALUES (?, ?, ?, ?)
                    """,
                    (user_id, perm["key"], 1 if perm["default"] else 0, now),
                )

    def _granted_map(self, user_id: int) -> Dict[str, bool]:
        with self.db.connection() as conn:
            rows = conn.execute(
                "SELECT permission_key, granted FROM user_permissions WHERE user_id = ?",
                (user_id,),
            ).fetchall()
        return {r["permission_key"]: bool(r["granted"]) for r in rows}

    def _acceptance(self, user_id: int) -> Optional[Dict[str, Any]]:
        with self.db.connection() as conn:
            row = conn.execute(
                """
                SELECT policy_version, accepted_at FROM privacy_acceptances
                WHERE user_id = ? ORDER BY id DESC LIMIT 1
                """,
                (user_id,),
            ).fetchone()
        return dict(row) if row else None

    def get_policy(self, user: Dict[str, Any]) -> Dict[str, Any]:
        user_id = int(user["id"])
        self.ensure_profile(user_id)
        granted = self._granted_map(user_id)
        acceptance = self._acceptance(user_id)
        accepted = bool(acceptance and acceptance["policy_version"] == POLICY_VERSION)

        permissions = []
        for perm in PERMISSIONS:
            permissions.append(
                {
                    "key": perm["key"],
                    "label": perm["label"],
                    "description": perm["description"],
                    "icon": perm["icon"],
                    "required": perm["required"],
                    "default": perm["default"],
                    "granted": granted.get(perm["key"], perm["default"]),
                }
            )

        return {
            "version": POLICY_VERSION,
            "updated_at": POLICY_UPDATED,
            "title": POLICY_TITLE,
            "sections": POLICY_SECTIONS,
            "permissions": permissions,
            "accepted": accepted,
            "accepted_at": acceptance["accepted_at"] if acceptance else None,
            "security": {
                "password_hashing": "Argon2id (memory-hard, salted)",
                "vault_encryption": "AES-256-GCM, per-file keys",
                "share_kdf": "PBKDF2-HMAC-SHA256 (600k iterations)",
                "session_storage": "SHA-256 token hashes only",
                "network": "Fully offline — no telemetry",
                "database": "SQLite · WAL · foreign keys · secure delete",
            },
        }

    def accept_policy(
        self,
        user: Dict[str, Any],
        policy_version: str,
        permissions: Optional[Dict[str, Any]],
    ) -> Dict[str, Any]:
        if policy_version != POLICY_VERSION:
            raise ValueError("This privacy policy version is no longer current. Reload and try again.")

        user_id = int(user["id"])
        self.ensure_profile(user_id)
        now = _now_iso()

        clean: Dict[str, bool] = {}
        if permissions:
            for key, value in permissions.items():
                if key in PERMISSION_MAP:
                    clean[key] = bool(value)

        with self.db.connection() as conn:
            conn.execute(
                """
                INSERT INTO privacy_acceptances (user_id, policy_version, accepted_at)
                VALUES (?, ?, ?)
                ON CONFLICT(user_id, policy_version) DO UPDATE SET accepted_at = excluded.accepted_at
                """,
                (user_id, policy_version, now),
            )
            for key, granted in clean.items():
                conn.execute(
                    """
                    INSERT INTO user_permissions (user_id, permission_key, granted, updated_at)
                    VALUES (?, ?, ?, ?)
                    ON CONFLICT(user_id, permission_key) DO UPDATE SET
                        granted = excluded.granted, updated_at = excluded.updated_at
                    """,
                    (user_id, key, 1 if granted else 0, now),
                )
            conn.execute(
                "UPDATE user_profiles SET onboarding_completed = 1, updated_at = ? WHERE user_id = ?",
                (now, user_id),
            )
            write_audit(
                conn,
                user_id,
                "privacy.accept",
                target=policy_version,
                detail="granted=" + ",".join(sorted(k for k, v in clean.items() if v)),
                actor_username=user.get("username"),
            )

        return self.get_policy(user)

    # ── Audit trail ──────────────────────────────────────────────────────────

    def log_action(
        self,
        user: Dict[str, Any],
        action: str,
        target: Optional[str] = None,
        detail: Optional[str] = None,
    ) -> None:
        with self.db.connection() as conn:
            write_audit(
                conn,
                user.get("id"),
                action,
                target=target,
                detail=detail,
                actor_username=user.get("username"),
            )

    def list_audit(self, user: Dict[str, Any], limit: int = 50) -> List[Dict[str, Any]]:
        limit = max(1, min(int(limit or 50), 200))
        with self.db.connection() as conn:
            if user.get("role") == "admin":
                rows = conn.execute(
                    "SELECT * FROM audit_log ORDER BY id DESC LIMIT ?", (limit,)
                ).fetchall()
            else:
                rows = conn.execute(
                    "SELECT * FROM audit_log WHERE user_id = ? ORDER BY id DESC LIMIT ?",
                    (user["id"], limit),
                ).fetchall()
        return [
            {
                "id": r["id"],
                "user_id": r["user_id"],
                "actor_username": r["actor_username"] or "",
                "action": r["action"],
                "target": r["target"] or "",
                "detail": r["detail"] or "",
                "created_at": r["created_at"],
            }
            for r in rows
        ]

    def storage_usage(self, user: Dict[str, Any]) -> Dict[str, Any]:
        with self.db.connection() as conn:
            row = conn.execute(
                """
                SELECT COALESCE(SUM(encrypted_size), 0) AS used, COUNT(*) AS items
                FROM vault_items WHERE user_id = ?
                """,
                (user["id"],),
            ).fetchone()
            profile = conn.execute(
                "SELECT storage_quota_bytes FROM user_profiles WHERE user_id = ?",
                (user["id"],),
            ).fetchone()
        used = int(row["used"]) if row else 0
        quota = int(profile["storage_quota_bytes"]) if profile else 1073741824
        return {
            "used_bytes": used,
            "quota_bytes": quota,
            "item_count": int(row["items"]) if row else 0,
        }
