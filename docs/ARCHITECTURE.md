# Architecture

FILE XTRACTOR is a local-first application with three cooperating layers:

1. **React 19 + Vite + TypeScript frontend** (`frontend/`) rendered inside the
   desktop shell or a local browser tab.
2. **FastAPI backend** (`src/intellifile/api/server.py`) bound to `127.0.0.1`,
   serving both the JSON API and the production SPA bundle.
3. **SQLite database** (`%LOCALAPPDATA%\IntelliFile\intellifile.sqlite3`) plus
   an encrypted blob directory (`...\IntelliFile\vault\`).

Nothing in the runtime path requires an internet connection.

## Request flow

```text
Browser / Electron renderer
        │  fetch (same-origin, loopback)
        ▼
FastAPI routes ──► services ──► SQLite / vault blobs
        │
        └── StaticFiles(frontend/dist)
```

## Service boundaries

| Module | Responsibility |
| --- | --- |
| `auth_service.py` | Registration, Argon2id verification, hashed sessions, lockout, login/logout audit |
| `privacy_service.py` | Policy metadata, versioned acceptance, per-user permissions, profiles, audit trail |
| `vault_service.py` | AES-256-GCM encryption, PBKDF2 key wrapping, container parsing, vault CRUD |
| `vault_html.py` | Self-contained encrypted HTML share file with WebCrypto decryption UI |
| `database.py` | SQLite schema, FTS5, connection hardening pragmas |
| `scanner.py`, `search_worker.py` | Folder scanning and incremental indexing |
| `ai_agent.py`, `embedding_provider.py`, `vector_store.py` | Hybrid retrieval and semantic ranking |
| `layout_ocr.py`, `extractors.py`, `vision_search.py` | OCR, text extraction, vision features |
| `person_service.py`, `face_service.py` | Optional on-device person/face grouping |
| `privacy_engine.py` | File-level privacy states for protected content |

## Database layout

```text
app_users              local accounts (Argon2id hashes, roles, lockout counters)
app_sessions           SHA-256 hashes of bearer tokens, expiry, last-seen
user_profiles          per-user preferences, quota, onboarding state
privacy_acceptances    versioned policy consent per user
user_permissions       explicit permission grants (6 known capabilities)
audit_log              append-only auth/privacy/vault activity trail
vault_items            encrypted file metadata (never plaintext)
files / indexed_folders / content_pages / embeddings / ...
                       search index and extraction metadata
```

### Connection hardening

Every application connection applies:

```sql
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA synchronous = NORMAL;
PRAGMA secure_delete = ON;
```

The database is initialized in WAL mode. Deleting a vault item removes its
metadata row and encrypted blob file.

## Vault cryptography

Encryption:

1. Generate a random 256-bit per-file key and 96-bit nonces.
2. Encrypt file bytes with AES-256-GCM, AAD `FXVAULT1:<vault_uid>`.
3. Derive a key-encryption key (KEK) from the share password with
   PBKDF2-HMAC-SHA256, 600,000 iterations, 16-byte salt.
4. Wrap the file key with AES-256-GCM, AAD `wrap:<vault_uid>`.
5. Store header metadata (KDF parameters, nonces, wrapped key, SHA-256) with
   the ciphertext.

Decryption mirrors this process. Legacy scrypt-based containers remain
decryptable in-app. Browser share files embed the header + ciphertext as JSON
and perform the same steps with WebCrypto, then verify SHA-256 before download.

## Frontend gating

```text
App boot
  └─ validate local session (/api/auth/status)
       ├─ no user ──► LoginPortal
       └─ user ─────► PrivacyOnboarding (/api/privacy/policy)
                        └─ accept (/api/privacy/accept)
                             └─ workspace
```

The privacy gate is intentionally shown after every sign-in and is backed by
server-side acceptance records, not just client state.

## Optional dependencies

Heavy components are imported lazily and may be absent:

- `sentence-transformers` / Torch for dense embeddings
- OpenCV for some vision paths
- Local GGUF / VLM weights for document understanding
- Tesseract for OCR

Missing extras reduce capability but do not prevent startup or core search,
auth, privacy, or vault functionality.
