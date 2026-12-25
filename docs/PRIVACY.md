# IntelliFile Privacy Promise

**Policy version:** `2026.1`  
**Applies to:** IntelliFile `1.0.0` (Rust engine)

IntelliFile is a local-first desktop web application. It runs on your computer, listens only on loopback (`127.0.0.1`), and never sends your files, queries, account details, or usage data anywhere.

## 1. Offline by design

- No telemetry, analytics, crash reporting, advertising identifiers, or update pings.
- No cloud sync, remote map tiles, CDN scripts, remote fonts, or third-party APIs.
- The UI bundle, icons, fonts, and compiled WebAssembly are embedded in the executable.
- The server binds to `127.0.0.1` by default. It is not exposed to your local network.
- The only network request is your browser talking to the local IntelliFile server on this machine.

## 2. Your files stay yours

- IntelliFile reads only folders **you explicitly add**.
- Folder indexing is read-only: files on disk are never modified, moved, renamed, or deleted.
- The local SQLite index stores filenames, paths, sizes, timestamps, categories, extracted text snippets, and (for files up to 5 MB) SHA-256 hashes.
- Extracted text is capped (plain text/code: first 2 MB, Office/OpenDocument parts: 10 MB each, PDF literal strings) and limited to 200,000 characters per file.
- Removing a folder deletes its index records only. Files on disk are untouched.
- Deleting a file record removes the index entry, not the original file.

## 3. Accounts and sessions

- Passwords are hashed with **Argon2id** (PHC string, random salt). Plaintext passwords are never stored or logged.
- Sessions use random 256-bit tokens. Only their SHA-256 hashes are stored in the local database.
- Sessions expire after **7 days**.
- **Five failed login attempts** trigger a **60-second lockout** for that account.
- Changing your password revokes all existing sessions for that account.
- The first registered account becomes the workspace administrator. Additional members have their own scope for saved searches, history, vault items, and audit visibility.

## 4. Vault encryption

- Vault items are encrypted locally with **AES-256-GCM** using a random per-file key.
- The per-file key is wrapped with **PBKDF2-HMAC-SHA256 (600,000 iterations)** derived from your vault password, then encrypted with AES-256-GCM.
- The container uses authenticated encryption with associated data (`intellifile-v1-wrap` and `intellifile-v1-data`). Tampering causes decryption to fail.
- Each encrypted item gets a standalone HTML share file. The recipient decrypts it entirely in their own browser using WebCrypto — no server is involved.
- The share file contains ciphertext only. You must transmit the decryption key and password separately to the recipient.
- SQLite `secure_delete` is enabled so deleted vault blobs and metadata are overwritten in the database file.

## 5. Audit and control

- Security-relevant actions are recorded in a local audit log (registration, login success/failure, logout, password change, policy acceptance, folder add/remove/rescan, vault encrypt/decrypt/delete, saved searches, search history clears, maintenance).
- Members see only their own audit entries. Administrators see all entries.
- You can clear search history, delete saved searches, remove folders, delete vault items, and inspect storage/database health from the UI.
- Database maintenance runs `PRAGMA optimize`, `ANALYZE`, and `VACUUM` from the Settings page (admin only).

## 6. Local storage locations

| Data | Location |
|---|---|
| SQLite database | `%LOCALAPPDATA%\IntelliFileRust\intellifile.db` (or `$INTELLIFILE_DATA_DIR\intellifile.db`) |
| Settings/overrides | `INTELLIFILE_PORT`, `INTELLIFILE_DATA_DIR`, `INTELLIFILE_NO_BROWSER` environment variables |
| Vault ciphertext | Inside the local SQLite database |
| Standalone share files | Wherever you save/download them |

## 7. Honest limits

- The SQLite database itself is **not** whole-database encrypted. Extracted text snippets and metadata are readable by anyone with access to your Windows account and the database file.
- Only vault items receive AES-256-GCM encryption.
- Vault decryption happens on the local server and returns plaintext to the browser for download; the local machine must be trusted.
- Indexed files remain in their original locations and are protected by your operating system permissions, not by IntelliFile.
- “Open” and “Reveal in folder” hand a path to your operating system; the associated application then handles the file.
- There is no OCR, image recognition, embedding model, or AI classification. Search is FTS5 full-text plus a `LIKE` fallback over extracted text, filenames, and paths.
- Clearing search history/removing data in the app does not erase SQLite free-page remnants outside the configured `secure_delete` behavior, backups, or Windows file history.

## 8. Acceptance and changes

The app displays this policy (`2026.1`) before the workspace opens and records your acceptance locally with a timestamp. Material changes will increment the policy version and require a new acceptance.

Questions or reports: open a private security report as described in [SECURITY.md](../SECURITY.md).
