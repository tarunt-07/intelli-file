# Contributing to IntelliFile

Thanks for helping improve a private, offline-first tool. Please keep changes
aligned with the project's core constraint: **no required network access at
runtime**.

## Before you start

- Read [README.md](README.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and
  [SECURITY.md](SECURITY.md).
- For security issues, follow [SECURITY.md](SECURITY.md) instead of opening a
  public issue.
- By participating, you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Development setup

Prerequisites:

- Rust (stable) with the `wasm32-unknown-unknown` target
- Trunk (`cargo install trunk` or a release binary)
- A native linker (MSVC build tools, or MinGW-w64 for the GNU toolchain)
- Python 3 and Node.js 20+ for the optional verification scripts

```powershell
rustup target add wasm32-unknown-unknown

cd ui
trunk build --release
cd ..

cargo build --release
.\target\release\intellifile.exe
```

The app opens at `http://127.0.0.1:8765` and stores data in
`%LOCALAPPDATA%\IntelliFileRust` unless `INTELLIFILE_DATA_DIR` is set.

## What to work on

Good first contributions:

- Documentation fixes and clearer error messages
- Accessibility improvements in the Yew UI
- Tests for auth, privacy, vault and parser edge cases
- Performance work that does not add runtime network calls
- Careful improvements to text extraction within existing resource caps

Please open an issue before starting large features or schema changes so the
design can be discussed first. Unsupported features (OCR, embeddings, cloud
sync, permissions beyond member/admin roles) should not be implied in docs.

## Code guidelines

- **Rust:** run `cargo fmt` and keep release builds warning-free. Avoid
  panicking on user input (use `chars()`-safe truncation, not byte slices).
- **Yew/WASM:** preserve the existing view and CSS conventions; keep assets
  bundled locally. No CDN, remote fonts, or external APIs.
- **Database:** every schema change must be additive and idempotent
  (`CREATE TABLE IF NOT EXISTS`, guarded `ALTER TABLE`). Never drop user data
  in a migration. Keep FTS triggers synchronized with files rows.
- **Crypto:** do not invent primitives. Use existing Argon2id, AES-256-GCM and
  PBKDF2 patterns. Any container format change needs a version bump and
  backward-compatible parsing. Do not lower PBKDF2 iterations.
- **Filesystem:** keep indexing read-only, never follow symlinks, preserve
  canonical path checks and extraction size caps.
- Never log passwords, decryption keys, tokens, plaintext vault contents or
  personal file paths.

## Testing

Run the verification suites before opening a PR:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\\api_suite.ps1
powershell -ExecutionPolicy Bypass -File scripts\ui_test.ps1
```

`scripts\\api_suite.ps1` expects `dist\IntelliFile.exe` or a release build; pass
`-Exe` to point at another binary. `scripts\ui_test.ps1` needs headless Chrome.

If you add a feature, add a focused test where practical. If you cannot run a
suite in your environment, say so in the PR.

## Pull requests

- Keep the diff focused and explain the user-visible outcome.
- Include reproduction steps for bug fixes.
- Update docs and `CHANGELOG.md` when behavior changes.
- Do not include personal databases, scanned files, keys or build artifacts
  other than the documented `ui/dist` bundle and release zip.
