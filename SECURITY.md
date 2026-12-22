# Security Policy

## Supported versions

This project is developed as a local-first application. Security fixes are
applied to the current `main` branch. Older forks or modified builds are not
supported.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Instead, report privately to the maintainers with:

1. A clear description of the issue and affected component.
2. Reproduction steps or a proof of concept.
3. The impact you believe it has (for example: plaintext exposure, auth bypass,
   vault tampering, path traversal).
4. Your environment (OS, Python version, browser) and any relevant logs.

If GitHub private vulnerability reporting is enabled on the repository, use
**Security → Report a vulnerability**. Otherwise contact the maintainer listed
on the repository profile.

You can expect an acknowledgement as soon as practical. Please allow time for a
fix and coordinated disclosure before publishing details.

## Scope

In scope:

- Authentication and session handling (`src/intellifile/auth_service.py`)
- Privacy policy, permissions, and audit logging (`privacy_service.py`)
- Vault encryption, key derivation, and share-file decryption
  (`vault_service.py`, `vault_html.py`)
- API authorization and local server exposure (`src/intellifile/api/server.py`)
- Database handling and schema migrations (`database.py`)

Out of scope:

- Issues requiring an already-compromised operating system or unlocked admin
  account with full filesystem access.
- Denial of service from intentionally enormous local files beyond documented
  limits.
- Missing features that are explicitly documented as optional or unsupported.
- Vulnerabilities in third-party dependencies that are already publicly known;
  report those upstream, but feel free to notify us if they affect this app.

## Security design notes

- The API binds to `127.0.0.1` and is intended for a single trusted workstation.
- Passwords use Argon2id; session tokens are stored only as SHA-256 hashes.
- Vault payloads use AES-256-GCM with per-file keys and AAD binding.
- Share passwords derive a wrapping key with PBKDF2-HMAC-SHA256 (600k rounds).
- Browser share files decrypt locally with WebCrypto and verify SHA-256.
- SQLite runs in WAL mode with foreign keys and `secure_delete` enabled.
- The SQLite database itself is not encrypted at rest; use full-disk encryption
  if your threat model requires it.

## Safe harbor

We will not pursue legal action against researchers who act in good faith,
avoid privacy violations and data destruction, and give us reasonable time to
respond before disclosure.
