# Security Policy

## Supported versions

IntelliFile is a local-only application. Security fixes are applied to the
current main/root development branch (and any release built from it). Older
forks or modified builds are not supported.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report privately to the maintainers with:

1. A clear description of the issue and affected component.
2. Reproduction steps or a proof of concept.
3. The impact you believe it has (for example: plaintext exposure, auth bypass,
   vault tampering, path traversal, local API access from a web page).
4. Your environment (OS, Rust version, browser) and any relevant logs.

If GitHub private vulnerability reporting is enabled on the repository, use
**Security → Report a vulnerability**. Otherwise contact the maintainer listed
on the repository profile.

You can expect an acknowledgement as soon as practical. Please allow time for a
fix and coordinated disclosure before publishing details.

## Scope

In scope:

- Authentication, session handling and lockout (`src/main.rs`, `src/crypto.rs`)
- Privacy policy versioning and audit logging (`src/main.rs`, `src/db.rs`)
- Local API boundary: Host validation, local cookie guard, same-origin check,
  response headers and CSP (`src/main.rs`)
- Vault encryption, key derivation, container format and share HTML escaping
  (`src/crypto.rs`, `src/db.rs`)
- File indexing bounds, key handling and text extraction (`src/scanner.rs`)
- Embedded UI handling of tokens and untrusted file metadata (`ui/src/`)

Out of scope:

- Issues requiring an already-compromised operating system or unlocked admin
  account with full filesystem access.
- Denial of service from intentionally enormous local files beyond documented
  limits (for example >512 MB vault items, >25,000 files per scan, 32 MB image
  previews, 2 MB/10 MB extraction caps).
- Missing features documented as unsupported (whole-database encryption, OCR,
  embeddings, cloud sync, multi-device sharing).
- Vulnerabilities in third-party dependencies that are already publicly known;
  report those upstream, but feel free to notify us if they affect this app.

## Security design notes

- The server binds to `127.0.0.1` only and validates the `Host` header against
  loopback names to block DNS rebinding.
- A per-process HttpOnly, `SameSite=Strict` `ifile_session` cookie is required
  for every `/api/*` route except `/api/health`.
- State-changing requests with an `Origin` header must match the local origin.
- Passwords use Argon2id. Session tokens are random 256-bit values stored only
  as SHA-256 hashes and sent via `X-Auth-Token` or Bearer; they expire after
  7 days. Five failed logins trigger a 60-second lockout; password changes
  revoke all sessions.
- Vault payloads use AES-256-GCM with per-file keys and AAD binding
  (`intellifile-v1-wrap`, `intellifile-v1-data`).
- Share passwords derive a wrapping key with PBKDF2-HMAC-SHA256 (600,000
  iterations). Standalone HTML shares contain ciphertext only and decrypt
  locally with WebCrypto using the password and one-time decryption key.
- Share filenames are escaped for HTML and JavaScript contexts; share pages
  write decrypted status with `textContent`.
- Image previews are restricted to raster formats, re-verify paths inside
  indexed roots, and are served with
  `Content-Security-Policy: default-src 'none'; sandbox`.
- SQLite runs in WAL mode with foreign keys, `secure_delete`, `trusted_schema=OFF`
  and a busy timeout. Maintenance only runs `PRAGMA optimize`, `ANALYZE`, `VACUUM`.
- The SQLite database itself is not encrypted at rest; use full-disk encryption
  if your threat model requires it. Only vault items are encrypted.

## Safe harbor

We will not pursue legal action against researchers who act in good faith,
avoid privacy violations and data destruction, and give us reasonable time to
respond before disclosure.
