# Changelog

## 1.0.0 — Rust rewrite

### Replaced
- Full replacement of the Python/FastAPI/React application with a pure Rust
  backend (Axum 0.8, Tokio, Rusqlite bundled SQLite) and a Yew 0.21
  WebAssembly UI compiled by Trunk and embedded with `rust-embed`.
- Removed Python runtime, Node toolchain, external model downloads, and CDN
  assets; distribution is a single Windows executable and a self-contained
  offline UI bundle.
- Replaced earlier `permissions`/hybrid AI retrieval concepts with an accurate
  implementation: SQLite FTS5 full-text search with BM25 ranking and a safe
  `LIKE` fallback, bounded text extraction for plain text/code, PDF literal
  strings and Office/OpenDocument XML parts.

### Added
- Local auth portal with first-account admin role, Argon2id password hashes,
  random 256-bit sessions stored as SHA-256 hashes, 7-day expiry, 5-failure /
  60-second lockout and password-change session revocation.
- Versioned privacy gate (policy `2026.1`) with recorded acceptance timestamps.
- Folder indexing with strict bounds: max depth 14, 25,000 files/scan, hidden
  and system directory skips, no symlink following, 2 MB text read cap, 10 MB
  per Office part with `take(cap+1)`, 200,000-character cap, SHA-256 for files
  ≤ 5 MB.
- FTS5 search with category filters, sort options, snippets, saved searches and
  search history.
- Gallery with sandboxed inline image previews for raster formats up to 32 MB,
  served with strict CSP and path re-verification.
- AES-256-GCM vault with random per-file keys, PBKDF2-HMAC-SHA256 600,000
  iterations key wrapping, AAD-bound container format, one-time Base64 key and
  standalone WebCrypto share HTML with HTML/JavaScript-safe filename escaping.
- Storage analytics, activity/audit log with role scoping, database health and
  admin maintenance (`PRAGMA optimize; ANALYZE; VACUUM`).
- Command palette (`Ctrl+K`), toast notifications, responsive dark UI and
  offline interactive showcase (`docs/showcase.html`).
- Hardened local API: Host validation, per-process HttpOnly `SameSite=Strict`
  local cookie, same-origin guard for state-changing requests, CSP, `nosniff`,
  frame deny, no-referrer, Permissions-Policy and `Cache-Control: no-store`.
- Verification scripts: 22-group API/security smoke test, Node WebCrypto
  standalone share verifier, and 13-group headless Chrome CDP UI test.
- Ready-to-use Windows x64 release zip with SHA-256 checksum.

### Fixed
- FTS5 initial rebuild now runs once via the `meta.fts_ready` flag instead of on
  every startup.
- LIKE fallback search no longer references the FTS-only `rank` column and
  returns deterministic ordering; backslash/percent/underscore escapes fixed.
- Unicode-safe content truncation replaced byte-index `String::truncate`.
- Office ZIP extraction now enforces hard per-entry read caps before reading.
- Standalone share HTML placeholders fully replaced (`__FILENAME_HTML__`,
  `__FILENAME_JS__`, `__BLOB__`, `__UID__`) with filename escaped in both HTML
  and JavaScript contexts.
- Removed unsupported `interest-cohort=()` from Permissions-Policy.

## Earlier releases

The pre-rewrite Python/React history (secure vault, privacy gate, onboarding,
local auth portal, embeddings experiments and UI redesigns) remains available
in the repository history.
