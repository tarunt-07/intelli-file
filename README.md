<p align="center">
  <img src="assets/banner.svg" alt="IntelliFile — private offline file intelligence, pure Rust engine, v1.0.0" width="100%">
</p>

<p align="center">
  <img src="assets/ticker.svg" alt="FTS5 search · AES-256-GCM vault · Argon2id · pure Rust + WASM · host and origin guard · PBKDF2 600K · zero telemetry · single executable" width="100%">
</p>

<p align="center">
  <a href="dist/IntelliFile-windows-x64.zip"><img src="assets/btn-download.svg" alt="Download IntelliFile for Windows — v1.0.0 x64 zip" width="260" height="60"></a>
  &nbsp;&nbsp;
  <a href="docs/showcase.html"><img src="assets/btn-tour.svg" alt="Open the live animated interactive tour" width="260" height="60"></a>
</p>

<h3 align="center">Private, offline file search, gallery, vault and audit workspace — one Rust executable, reactive WebAssembly UI, zero network calls.</h3>

<p align="center">
  <a href="#live-workspace">Live workspace</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#vault-visually">Vault flow</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="docs/showcase.html">Interactive tour</a> ·
  <a href="docs/ARCHITECTURE.md">Architecture</a> ·
  <a href="docs/PRIVACY.md">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="#testing">Testing</a>
</p>

> **Every animation above is a local SVG** — no scripts, no external assets, no trackers. The ticker, terminal, diagrams and buttons all loop offline inside the repository.

## What is IntelliFile?

IntelliFile is a local-only desktop web application for finding and protecting files on your own machine. It indexes folders you choose, extracts searchable text, shows a visual gallery, stores secrets in an AES-256-GCM vault, and keeps a local audit trail. Everything runs on `127.0.0.1` from one embedded executable — no cloud, no telemetry, no Python, no Node, no external fonts or CDNs.

The entire stack was rewritten in **Rust**:

- **Backend:** Axum 0.8 + Tokio + Rusqlite (bundled SQLite) with FTS5 full-text search.
- **Frontend:** Yew 0.21 compiled to WebAssembly by Trunk, embedded into the binary with `rust-embed`.
- **Distribution:** `IntelliFile.exe` (~5 MB) with a ready-to-run Windows zip in [`dist/`](dist/) and reproducible source build.

> **Try it without installing:** open [`docs/showcase.html`](docs/showcase.html) in any browser for an offline, self-contained interactive tour of the privacy gate, live search and secure vault share flow.

## Live workspace

<p align="center">
  <img src="assets/terminal.svg" alt="Animated IntelliFile terminal: startup checks, bounded scanning progress, FTS5 search for vault with matching snippets, encrypted vault card with scrambling per-file key, privacy gate checklist and offline status bar" width="100%">
</p>

The animated terminal above shows the real flow: startup guards, bounded indexing, ranked search, one-time-key vault encryption and the privacy gate. The interactive tour goes further — type a query and it actually filters, seal a note with real WebCrypto, then decrypt it with the right key and watch a wrong key get rejected.

**[Open the live animated tour →](docs/showcase.html)**

## How it works

<p align="center">
  <img src="assets/pipeline.svg" alt="Animated local pipeline: folders flow through the bounded safe extractor into SQLite plus FTS5 and then into the Yew WebAssembly workspace, with limits for text, office parts, files per scan and depth" width="100%">
</p>

```text
Browser (localhost only)
  Yew 0.21 WASM UI ── same-origin /api/* + X-Auth-Token
        │
Rust server (Axum 0.8 / Tokio)
  local_guard (Host + cookie + Origin) → security headers → handlers
  scanner.rs  crypto.rs  db.rs
        │
SQLite (bundled) + FTS5  ──  %LOCALAPPDATA%\IntelliFileRust\intellifile.db
```

- `src/main.rs` — startup, router, guards, validation, embedded SPA serving
- `src/db.rs` — schema, FTS5 triggers, search, sessions, audit, vault, analytics
- `src/crypto.rs` — Argon2id, SHA-256, AES-256-GCM, PBKDF2 600k, share HTML
- `src/scanner.rs` — bounded WalkDir indexer and text extraction
- `ui/src/` — Yew client (`api.rs` fetch wrapper, `main.rs` views/state)
- `ui/dist/` — production Trunk bundle compiled into the server

Deep dive: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) covers lifecycle, schema, API routes, crypto container layout and indexing bounds.

## Vault, visually

<p align="center">
  <img src="assets/vault-flow.svg" alt="Animated vault flow: plaintext document sealed locally with AES-256-GCM and PBKDF2 600,000 iterations, shared as ciphertext-only standalone HTML, then unlocked locally with WebCrypto using password plus one-time key" width="100%">
</p>

A random 32-byte file key encrypts each vault item with AES-256-GCM. That key is wrapped by a key derived from your vault password via PBKDF2-HMAC-SHA256 (600,000 iterations). The share HTML contains **only ciphertext and parameters** — the recipient needs the separate one-time Base64 key and the password, and decryption happens in their browser using WebCrypto. Wrong keys are rejected locally.

## Highlights

<table>
<tr>
<td width="50%" valign="top">

### Search & index
- Choose folders to index; symlinks ignored, files never modified
- FTS5 BM25 ranking with deterministic `LIKE` fallback
- Filters: category, sort, snippets
- Saved searches + recent search history
- Text extraction for plain text/code, PDF literal strings and Office/OpenDocument XML parts

</td>
<td width="50%" valign="top">

### Vault & sharing
- AES-256-GCM with a random per-file key
- Key wrapped by PBKDF2-HMAC-SHA256 (600,000 iterations)
- One-time Base64 decryption key
- Standalone HTML share file decrypts in the recipient's browser via WebCrypto
- Filename escaped for both HTML and JavaScript contexts

</td>
</tr>
<tr>
<td valign="top">

### Accounts & security
- First account becomes admin; Argon2id password hashes
- Random 256-bit sessions stored as SHA-256 hashes; 7-day expiry
- 5 failed logins → 60-second lockout
- Password change revokes all sessions
- Local API cookie + Host validation + same-origin check
- CSP, `nosniff`, frame deny, no-referrer, Permissions-Policy
- Versioned privacy gate (`2026.1`) with recorded acceptances

</td>
<td valign="top">

### Local workspace
- Gallery of indexed images via sandboxed previews
- Storage analytics by category and index size
- Audit log (members see own activity; admins see all)
- Database health, integrity check and maintenance
- Command palette (`Ctrl+K`), responsive dark UI
- Fully offline: no outbound requests at run time

</td>
</tr>
</table>

## Quickstart

### Option A — Ready-to-use Windows build

1. Download [`dist/IntelliFile-windows-x64.zip`](dist/IntelliFile-windows-x64.zip) and verify it against [`dist/SHA256SUMS.txt`](dist/SHA256SUMS.txt).
2. Extract the zip anywhere and double-click **`IntelliFile.exe`**.
3. Your default browser opens `http://127.0.0.1:8765`.
4. Register the first local account (it becomes the workspace admin), review and accept the privacy policy, then add a folder to index.

Data is stored in `%LOCALAPPDATA%\IntelliFileRust\intellifile.db`. No installer or admin rights are required.

<details>
<summary><strong>Release package and checksum</strong></summary>

```
IntelliFile-windows-x64.zip
  SHA-256: see dist/SHA256SUMS.txt

Contains:
  IntelliFile.exe          (~4.9 MB)
  LICENSE                  (Apache-2.0)
  QUICKSTART.txt
  README.md
  assets/                  (animated SVGs used by README.md)
```

</details>

Optional environment variables:

| Variable | Default | Purpose |
|---|---|---|
| `INTELLIFILE_PORT` | `8765` | Local port to bind on `127.0.0.1` |
| `INTELLIFILE_DATA_DIR` | `%LOCALAPPDATA%\IntelliFileRust` | Folder for `intellifile.db` |
| `INTELLIFILE_NO_BROWSER` | unset | Do not auto-open the browser |

### Option B — Build from source

Prerequisites:

- Rust (stable) with the `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`
- [Trunk](https://trunkrs.dev/) (`cargo install trunk` or a release binary)
- A working native linker (MSVC build tools, or MinGW-w64 on Windows GNU toolchains)
- Python 3 (only for the API smoke test) and Node 20+ (only for share/UI verification)

```powershell
# 1. Build the Yew/WASM UI into ui/dist
cd ui
trunk build --release
cd ..

# 2. Build the Rust server with the embedded UI
cargo build --release

# 3. Run it
.\target\release\intellifile.exe
```

Or use the helper scripts:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1       # UI + server + dist zip
powershell -ExecutionPolicy Bypass -File scripts\api_suite.ps1   # API/security smoke tests
powershell -ExecutionPolicy Bypass -File scripts\ui_test.ps1     # headless Chrome UI E2E
```

On Windows, `run.bat` starts the built executable from `dist\` or `target\release\`.

## Using IntelliFile

<details>
<summary><strong>1. Create an account and pass the privacy gate</strong></summary>

The first registration creates the local administrator. Passwords are hashed with Argon2id and never stored or logged in plaintext. On first login (and whenever the policy version changes), the privacy gate shows the local privacy promise; the workspace opens only after you explicitly accept `2026.1`.

</details>

<details>
<summary><strong>2. Add folders and search</strong></summary>

Open **Folders**, enter an absolute folder path, and IntelliFile scans it on a background task. Hidden folders, `.git`, `node_modules`, `target`, symlinks and system folders are skipped; scans cap at 25,000 indexed files and depth 14.

Back in **Search files**, query names, paths and extracted text. Narrow by category (`DOCUMENT`, `IMAGE`, `VIDEO`, `AUDIO`, `CODE`, `ARCHIVE`, `OTHER`) and sort by relevance, date, size or name. Save useful queries for later.
`Open` and `Reveal` hand the indexed file to your OS; deleting a result removes only the index record, never the file on disk.

</details>

<details>
<summary><strong>3. Browse the gallery and inspect storage</strong></summary>

**Gallery** shows image previews streamed through a sandboxed local endpoint with strict headers (`Content-Security-Policy: default-src 'none'; sandbox`, `nosniff`). Previews are allowed only for raster formats up to 32 MB and only after re-verifying that the path is inside an indexed folder.
**Storage** summarizes indexed size and category breakdowns from local metadata.

</details>

<details>
<summary><strong>4. Encrypt items in the vault and share them</strong></summary>

In **Secure vault**, choose a file, enter a vault password and encrypt it. IntelliFile returns a one-time Base64 decryption key — copy it before leaving. The encrypted blob lives in your local SQLite database (`secure_delete` enabled).

**Share file** downloads a standalone HTML page containing only the ciphertext. Send that page to the recipient, then send the decryption key and password through separate channels. The recipient opens the HTML locally; WebCrypto derives the wrapping key with 600,000 PBKDF2 iterations, decrypts the file key and file, and downloads the original. Nothing is uploaded.

</details>

<details>
<summary><strong>5. Review activity and maintain the database</strong></summary>

**Activity** shows the local audit trail: registration, login success/failure, logout, password changes, privacy acceptance, folder changes, search history changes, vault actions and maintenance. Members see their own entries; admins see all.

**Settings** lets you change your password (revokes old sessions), inspect privacy acceptances, view local database health and — for admins — list users and run `PRAGMA optimize; ANALYZE; VACUUM`.

</details>

## Security model

| Control | Implementation |
|---|---|
| Local-only binding | Server binds `127.0.0.1:{port}`; no LAN exposure |
| DNS-rebinding protection | `Host` must be `127.0.0.1`, `localhost` or `[::1]` with optional port |
| Cross-site request protection | Per-process HttpOnly `SameSite=Strict` `ifile_session` cookie required for all `/api/*` except `/api/health`; non-GET requests with an `Origin` header must match the local origin |
| Session token handling | Random 256-bit token; only SHA-256 hash stored; sent via `X-Auth-Token` or Bearer; 7-day expiry; rotated on password change |
| Password storage | Argon2id (random salt, PHC string) |
| Lockout | 5 failed attempts → 60-second account lockout |
| Response headers | CSP, `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, restrictive `Permissions-Policy`, `Cache-Control: no-store` |
| Preview isolation | Image previews sent with `Content-Disposition: inline` and `Content-Security-Policy: default-src 'none'; sandbox` |
| Vault cryptography | AES-256-GCM per-file key; PBKDF2-HMAC-SHA256 600,000 iterations wrapping; AAD-bound container; standalone HTML decrypts with WebCrypto |
| Output encoding | HTML escaping + JSON/JS escaping for share filenames; `textContent` only in share page |
| SQL | Parameterized queries; static FTS5 `MATCH`; escaped `LIKE` fallback |
| Filesystem | Canonicalized indexed roots; path prefix re-verification before preview/open/reveal; symlinks not followed |
| Extraction bounds | 2 MB text read, 10 MB per Office part with `take(cap+1)`, 200k chars max, 25k files/scan, 32 MB preview cap, 512 MB vault cap |
| Resource cleanup | Folder deletion cascades index rows and FTS entries; `secure_delete` on SQLite |

**Honest threat model:** IntelliFile protects a shared/local workspace boundary and vault artifacts; it is not a defense against malware or someone with full access to your Windows account. The SQLite database is not whole-database encrypted; only vault items are encrypted. Indexed source files retain their OS permissions. See [`docs/PRIVACY.md`](docs/PRIVACY.md) and [`SECURITY.md`](SECURITY.md).

## Repository map

```text
├─ src/                    Rust backend (Axum server, crypto, DB, scanner)
├─ ui/                     Yew + WASM client and Trunk build output
├─ docs/
│  ├─ ARCHITECTURE.md      Technical design and API reference
│  ├─ PRIVACY.md           Full local privacy policy (v2026.1)
│  └─ showcase.html        Interactive offline tour (single file)
├─ assets/
│  ├─ banner.svg           Animated hero header
│  ├─ ticker.svg           Scrolling capability strip
│  ├─ terminal.svg         Animated live workspace preview
│  ├─ pipeline.svg         Indexing + search pipeline diagram
│  ├─ vault-flow.svg       Encryption / share / unlock diagram
│  ├─ btn-download.svg     Animated download button
│  └─ btn-tour.svg         Animated tour button
├─ scripts/
│  ├─ build.ps1            Build UI/server and package release zip
│  ├─ api_suite.ps1        API/security smoke test (22 groups)
│  ├─ smoke_test.py        Python smoke test client
│  ├─ ui_test.ps1          Start server + headless Chrome CDP harness
│  ├─ ui_test.mjs          UI E2E flow (13 groups)
│  └─ verify_share.mjs     Node WebCrypto standalone-share verifier
├─ dist/                   Ready-to-run Windows release zip + SHA-256
├─ .github/                Issue templates
├─ Cargo.toml              Server crate + workspace
├─ run.bat                 One-click launcher for built executable
└─ LICENSE, SECURITY.md, CONTRIBUTING.md, CODE_OF_CONDUCT.md
```

## Testing

Both suites start a throwaway server with a temporary data directory and non-default port so your real database is untouched.

```powershell
# API + security smoke suite (22 groups)
powershell -ExecutionPolicy Bypass -File scripts\api_suite.ps1

# UI end-to-end in headless Chrome via CDP (13 groups)
powershell -ExecutionPolicy Bypass -File scripts\ui_test.ps1
```

The smoke suite covers local guards, headers, auth validation, lockout, privacy acceptance, folder scanning (including Unicode filenames and Office/PDF extraction), FTS filters/snippets/sorting, saved searches, history, storage analytics, vault encrypt/decrypt/share, password-change session revocation, audit scoping, admin role checks, cascade cleanup and logout. It also verifies the standalone share HTML decrypts correctly in Node WebCrypto. The UI suite drives registration, privacy consent, folder scan, search, gallery image preview, vault encryption/decryption download, storage, activity, maintenance and logout with zero browser errors.

**Current verification:** 22/22 API-security groups passed, 13/13 UI groups passed, and the interactive showcase passed real WebCrypto encrypt/decrypt plus wrong-key rejection checks offline.

## Privacy

IntelliFile does not collect, transmit or sell any data. It makes no outbound network calls at run time, includes no analytics or crash reporting, and embeds every asset locally. See [`docs/PRIVACY.md`](docs/PRIVACY.md) for exactly what is stored locally and the honest limits of the design.

## Contributing and security

Contributions are welcome — see [`CONTRIBUTING.md`](CONTRIBUTING.md). Please do **not** open public issues for vulnerabilities; follow [`SECURITY.md`](SECURITY.md) for private reporting.

## License

Apache License 2.0 — see [`LICENSE`](LICENSE).
