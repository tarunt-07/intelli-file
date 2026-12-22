<p align="center">
  <img src="assets/banner.svg" alt="FILE XTRACTOR — offline multimodal file intelligence" width="100%" />
</p>

<p align="center">
  <a href="https://www.python.org/"><img alt="Python 3.11+" src="https://img.shields.io/badge/Python-3.11%2B-3776AB?logo=python&logoColor=white" /></a>
  <a href="https://react.dev/"><img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=0b0b0d" /></a>
  <a href="https://www.typescriptlang.org/"><img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white" /></a>
  <a href="https://fastapi.tiangolo.com/"><img alt="FastAPI" src="https://img.shields.io/badge/FastAPI-local%20API-009688?logo=fastapi&logoColor=white" /></a>
  <img alt="Privacy: 100% offline" src="https://img.shields.io/badge/privacy-100%25%20offline-22c55e" />
  <img alt="Encryption: AES-256-GCM" src="https://img.shields.io/badge/vault-AES--256--GCM-f4f4f5?labelColor=0b0b0d" />
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue" /></a>
</p>

<h3 align="center">Universal multimodal file intelligence, private sharing vault, and on-device search — with zero cloud dependency.</h3>

<p align="center">
  <a href="#interactive-tour"><b>Interactive tour</b></a> ·
  <a href="#quickstart"><b>Quickstart</b></a> ·
  <a href="#architecture"><b>Architecture</b></a> ·
  <a href="#security--privacy"><b>Security</b></a> ·
  <a href="#repository-map"><b>Repo map</b></a> ·
  <a href="docs/showcase.html"><b>Open showcase</b></a>
</p>

---

## Pick your path

| I want to... | Go to |
| --- | --- |
| See the product in 30 seconds | [Interactive tour](#interactive-tour) |
| Run it locally right now | [Quickstart](#quickstart) |
| Understand how retrieval works | [Architecture](#architecture) |
| Verify the privacy and crypto claims | [Security & privacy](#security--privacy) |
| Change or extend the code | [Repository map](#repository-map) + [CONTRIBUTING.md](CONTRIBUTING.md) |
| Report a vulnerability safely | [SECURITY.md](SECURITY.md) |

> [!NOTE]
> FILE XTRACTOR is **local-first by architecture**: the API binds to `127.0.0.1`, the SPA is served by the local backend, and no telemetry, CDN fonts, cloud map tiles, or external APIs are required at runtime.

---

## Interactive tour

<a id="interactive-tour"></a>

Two ways to explore without touching your real data:

1. **Standalone interactive showcase** — open [`docs/showcase.html`](docs/showcase.html) in any browser. It replays the post-login privacy gate, permission switches, and the browser-side vault password card with the real 2-attempt lockout behaviour (purely simulated data).
2. **Live app** — run `python run.py`, open the local URL, sign in, and walk through the privacy gate and Secure Vault yourself.

```mermaid
journey
    title A first session with FILE XTRACTOR
    section Sign in
      Register or log in locally: 5: User
      Verify Argon2id credential: 4: Backend
    section Privacy gate
      Watch offline checks: 5: User
      Choose permissions: 4: User
      Accept policy: 5: User
    section Workspace
      Index folders on device: 4: User
      Search with hybrid retrieval: 5: User
      Encrypt and share a vault file: 5: User
      Recipient opens HTML in browser: 5: Recipient
```

<details>
<summary><b>Open the interactive feature checklist</b> (click to expand)</summary>

- [x] Offline user accounts with Argon2id password hashing
- [x] Hashed session tokens and automatic account lockout
- [x] Versioned privacy policy gate with per-user permissions
- [x] Append-only audit trail for auth, privacy, and vault events
- [x] Local hybrid search (FTS5 + dense vectors + vision + OCR)
- [x] AES-256-GCM vault with browser-openable encrypted HTML share files
- [x] Self-contained frontend served by the local FastAPI backend

</details>

---

## Quickstart

### Prerequisites

- Python **3.11+**
- Optional: Node.js **18+** only if you want to rebuild the frontend (a prebuilt
  bundle is included in `frontend/dist/`)
- Optional: Tesseract OCR on `PATH` for scanned-document extraction
- Optional: local model weights in `models/` for the full vision/VLM stack
  (the app degrades gracefully when optional AI extras are missing)

### 1. Install requirements (first time only)

Double-click **`requirements.bat`**.

It creates a local `.venv`, installs every Python package from
`requirements.txt`, verifies the required imports, and checks the bundled
frontend. The first run downloads packages and may take several minutes.

### 2. Run the app

Double-click **`run.bat`**.

The launcher starts the local backend and opens the app in your default
browser at **http://127.0.0.1:8765**. If `run.bat` is started before setup, it
stops with a clear reminder to run `requirements.bat` first.

<details>
<summary><b>Manual / developer commands</b></summary>

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt
python run.py

# Rebuild the frontend after source edits
cd frontend
npm install
npm run build
cd ..

# Run only the API + served SPA
$env:PYTHONPATH = "src"
python -m intellifile.api.server
```

</details>

The local server listens on **http://127.0.0.1:8765**. The first account registered becomes the local administrator; every later account is a member.

<details>
<summary><b>Other launch modes</b></summary>

```powershell
# Legacy PySide6 desktop interface
python run.py --legacy

# Helper batch files on Windows
run.bat
run_browser.bat
run_intellifile.bat
```

</details>

<details>
<summary><b>Where your data lives</b></summary>

| Item | Path |
| --- | --- |
| SQLite database | `%LOCALAPPDATA%\IntelliFile\intellifile.sqlite3` |
| Encrypted vault blobs | `%LOCALAPPDATA%\IntelliFile\vault\` |
| Frontend production build | `frontend/dist/` |
| Local model weights | `models/` (git-ignored) |

No data is written outside the machine. To start fresh, close the app and remove that folder.

</details>

---

## Architecture

<a id="architecture"></a>

```mermaid
flowchart LR
    subgraph UI["Frontend · React 19 + Vite + TypeScript"]
      LP["Login portal"]
      PG["Privacy & permissions gate"]
      WS["Workspace / Search / Gallery"]
      VV["Secure Vault"]
    end

    subgraph API["Backend · FastAPI on 127.0.0.1"]
      AUTH["Auth service<br/>Argon2id · hashed sessions"]
      PRIV["Privacy service<br/>policy · permissions · audit"]
      VAULT["Vault service<br/>AES-256-GCM · PBKDF2"]
      SEARCH["Retrieval engine<br/>FTS5 · vectors · OCR · VLM"]
      DB[("SQLite · WAL<br/>foreign keys · secure delete")]
    end

    subgraph SHARE["Recipient side"]
      HTML["Encrypted .html share file"]
      BROWSER["Any modern browser<br/>WebCrypto PBKDF2 + AES-GCM"]
    end

    LP --> AUTH
    AUTH --> DB
    PG --> PRIV
    PRIV --> DB
    WS --> SEARCH
    SEARCH --> DB
    VV --> VAULT
    VAULT --> DB
    VAULT --> HTML
    HTML --> BROWSER
```

### Hybrid retrieval

| Branch | Technique | Purpose |
| --- | --- | --- |
| 1a | CLIP image embeddings | Visual similarity over photos and diagrams |
| 1b | Local VLM document understanding | High-level tags, titles, objects |
| 2 | SQLite FTS5 (BM25) | Fast lexical search over text and OCR |
| 3 | Acronym & term expansion | `DBMS`, `DSA`, `OS`, etc. |
| 4 | Filename & entity fuzzy match | Exact and near-name discovery |
| 5 | Dense SBERT vectors | Semantic similarity in 384 dimensions |

### Secure vault flow

```mermaid
sequenceDiagram
    autonumber
    participant S as Sender (app)
    participant V as Vault service
    participant D as SQLite + blob store
    participant R as Recipient (browser)

    S->>V: Upload file + share password
    V->>V: Generate per-file key + nonces
    V->>V: AES-256-GCM encrypt payload
    V->>V: PBKDF2-SHA256 (600k) wraps file key
    V->>D: Store ciphertext + metadata
    V-->>S: Vault item + decryption key
    S->>R: Send .html share file + password (separate channel)
    R->>R: Enter password (2 attempts)
    R->>R: WebCrypto unwrap key + decrypt + SHA-256 verify
    R-->>R: Save original file locally
```

---

## Security & privacy

<a id="security--privacy"></a>

FILE XTRACTOR is built for local, offline use and applies defense-in-depth to local data:

| Layer | Implementation |
| --- | --- |
| Passwords | Argon2id (memory-hard, per-password salt) |
| Sessions | Random 256-bit bearer tokens stored only as SHA-256 hashes |
| Brute force | Account lockout after 5 failed attempts for 60 seconds |
| Vault files | AES-256-GCM, unique per-file key and nonces, AAD-bound |
| Share password | PBKDF2-HMAC-SHA256, 600,000 iterations (WebCrypto compatible) |
| Recipient decrypt | Client-side WebCrypto only; plaintext never sent to a server |
| Vault share attempts | Exactly 2 password attempts, then locked overlay + tab close/blank |
| Integrity | SHA-256 verification after decryption |
| Database | SQLite WAL, `foreign_keys=ON`, `secure_delete=ON`, parameterized queries |
| Privacy consent | Versioned policy acceptance + per-user permissions |
| Audit | Append-only local trail for auth, privacy, and vault events |

<details>
<summary><b>Permissions you control after login</b></summary>

| Permission | Default | What it enables |
| --- | --- | --- |
| Local file indexing | On | Scan folders you choose into the on-device index |
| Document text extraction | On | Text + OCR extraction for searchable documents |
| Image & media analysis | Off | Local thumbnails and media metadata |
| Encrypted vault storage | On | AES-256-GCM encrypted files in the local vault |
| Local diagnostics | Off | On-device logs for troubleshooting |
| Local usage insights | Off | Private on-device usage statistics |

Permissions are stored per user in `user_permissions` and can be changed on the next sign-in.

</details>

<details>
<summary><b>Threat model and honest limits</b></summary>

- The app is designed for a trusted local workstation. Anyone with OS-level access to your user profile and the unlocked app can read indexed metadata; full-disk encryption is recommended.
- The SQLite database is not itself encrypted; only vault payloads and password/token hashes are protected cryptographically.
- The recipient's `.html` share file runs locally in the browser. If the file is modified in transit, AES-GCM authentication fails and decryption is rejected.
- No software is perfectly secure. See [SECURITY.md](SECURITY.md) for coordinated disclosure.

</details>

---

## Repository map

<a id="repository-map"></a>

```text
.
├── README.md                  # this file
├── LICENSE                    # Apache-2.0
├── NOTICE                     # attribution notice
├── SECURITY.md                # responsible disclosure
├── CONTRIBUTING.md            # development workflow
├── CODE_OF_CONDUCT.md         # community standards
├── CHANGELOG.md               # notable changes
├── requirements.txt           # Python runtime dependencies
├── run.py                     # official entry point
├── assets/
│   └── banner.svg             # README hero art
├── docs/
│   ├── ARCHITECTURE.md        # deeper engineering notes
│   ├── PRIVACY.md             # privacy model in plain language
│   └── showcase.html          # standalone interactive UI demo
├── frontend/
│   └── src/
│       ├── api/               # typed client + shared types
│       └── components/
│           ├── auth/          # LoginPortal
│           ├── security/      # PrivacyOnboarding gate
│           ├── vault/         # VaultView
│           └── ...            # search, preview, gallery, persons
├── src/intellifile/
│   ├── api/server.py          # FastAPI routes + SPA hosting
│   ├── auth_service.py        # accounts, hashed sessions, lockout
│   ├── privacy_service.py     # policy, permissions, audit trail
│   ├── vault_service.py       # AES-GCM vault + container parsing
│   ├── vault_html.py          # browser-openable encrypted HTML
│   ├── database.py            # SQLite schema + hardening pragmas
│   └── ...                    # retrieval, OCR, vision, persons
└── tests/                     # verification + benchmark suites
```

---

## Testing

The repository ships with local verification suites. Run them from the project root:

```powershell
python tests\run_all_tests.py
python tests\test_realworld_regressions.py
python tests\test_offline_verification.py
```

Frontend type-check and production build:

```powershell
cd frontend
npm run build
```

> [!TIP]
> Optional AI extras (Torch, sentence-transformers, OpenCV, local GGUF/VLM weights) are imported lazily. Missing extras reduce capability but never crash the core app.

---

## FAQ

<details>
<summary><b>Does anything leave my machine?</b></summary>

No. Runtime code has no telemetry, no external font/CDN requests, and the API binds to loopback only. The only way an encrypted file leaves is when you explicitly download and send a vault `.html` share file.
</details>

<details>
<summary><b>How does the recipient decrypt an encrypted share file?</b></summary>

They open the `.html` file in any modern browser, enter the share password, and the original file is decrypted locally with WebCrypto and downloaded. They get exactly two attempts; after two failures the page locks and closes or blanks the tab. No decryption key is needed in the browser flow.
</details>

<details>
<summary><b>What if I forget the share password?</b></summary>

The vault is zero-knowledge with respect to your share password: there is no recovery backdoor. You can still decrypt in-app if you have both the `FXK-...` decryption key and the password. Otherwise re-encrypt the original file from the source.
</details>

<details>
<summary><b>Can I use it on a machine without a GPU?</b></summary>

Yes. CPU-only operation is supported. Heavy vision and embedding branches are optional and degrade gracefully.
</details>

<details>
<summary><b>Why Apache-2.0 instead of MIT?</b></summary>

Apache-2.0 is permissive like MIT, but adds an explicit patent grant, trademark guidance, and a clear warranty/liability disclaimer — a safer fit for a security-focused project. See [LICENSE](LICENSE).
</details>

---

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening a pull request. For security issues, follow [SECURITY.md](SECURITY.md) instead of filing a public issue.

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

<p align="center">
  <sub>Built local-first. Your files stay yours.</sub>
</p>
