# Changelog

All notable changes to FILE XTRACTOR are documented here. The project uses
date-based sections; add new entries at the top.

## 2026-12-22

### Added

- Local user accounts with Argon2id password hashing and role-aware sessions.
- Post-login privacy and permissions gate with an animated security loader,
  versioned policy acceptance, and six revocable permissions.
- Secure data schema: `user_profiles`, `privacy_acceptances`,
  `user_permissions`, and append-only `audit_log`.
- Secure Vault with AES-256-GCM encryption, PBKDF2-SHA256 key wrapping, and
  per-file keys.
- Browser-openable encrypted share files (`.html`) that decrypt locally with
  WebCrypto, allow exactly two password attempts, then lock and close/blank.
- API endpoints for auth, privacy policy/acceptance/audit/storage, and vault
  encrypt/list/download/verify/decrypt/delete.
- Repository documentation: interactive README, architecture and privacy docs,
  standalone showcase, security policy, contributing guide, code of conduct,
  issue/PR templates, and Apache-2.0 licensing.
- Additive UI layer: command palette (`Ctrl+K`) with navigation, actions, recent
  files and library search; keyboard shortcut sheet (`?`); privacy shortcut
  (`Ctrl+Shift+L`); and a compact floating quick dock.
- One-click Windows onboarding: `requirements.bat` creates `.venv`, installs
  Python dependencies, verifies imports, and writes a readiness marker;
  `run.bat` checks setup and shows a clear message when requirements are
  missing. The prebuilt frontend bundle is now tracked in Git so end users do
  not need Node.js to run the app.

### Changed

- Session tokens are now stored only as SHA-256 hashes; existing sessions are
  migrated in place.
- Vault share downloads now return a self-contained HTML file instead of a
  custom binary container (legacy containers still decrypt in-app).
- Database connections now enforce WAL, foreign keys, `secure_delete`, and a
  busy timeout.

### Security

- Added account lockout after five failed sign-ins for 60 seconds.
- Added audit logging for authentication, privacy acceptance, and vault actions.
- Added SHA-256 integrity verification for decrypted vault content.

## Earlier

- Initial IntelliFile V3 multimodal retrieval engine, desktop UI, OCR pipeline,
  person grouping, and legacy Qt fallback.
