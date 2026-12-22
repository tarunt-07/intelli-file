# Contributing to FILE XTRACTOR

Thanks for helping improve a local-first, privacy-focused tool. Please keep
changes aligned with the project's core constraint: **no required network
access at runtime**.

## Before you start

- Read [README.md](README.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and
  [SECURITY.md](SECURITY.md).
- For security issues, follow [SECURITY.md](SECURITY.md) instead of opening a
  public issue.
- By participating, you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Development setup

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt

cd frontend
npm install
npm run build
cd ..

$env:PYTHONPATH = "src"
python -m intellifile.api.server
```

The app is served at `http://127.0.0.1:8765`.

## What to work on

Good first contributions:

- Documentation fixes and clearer error messages
- Accessibility improvements in the React UI
- Tests for auth, privacy, and vault edge cases
- Performance work that does not add runtime network calls
- Graceful handling of missing optional AI dependencies

Please open an issue before starting large features or schema changes so the
design can be discussed first.

## Code guidelines

- Python: standard library style, type hints where practical, no new runtime
  network dependencies. Keep optional heavy imports lazy.
- TypeScript/React: preserve the existing component and styling conventions;
  prefer the existing `FigmaIcon` registry and design tokens.
- Database: every schema change must be additive and idempotent
  (`CREATE TABLE IF NOT EXISTS`, guarded `ALTER TABLE`). Never drop user data
  in a migration.
- Crypto: do not invent primitives. Use the existing AES-256-GCM + PBKDF2 /
  Argon2id patterns. Any change to container formats needs a version bump and
  backward-compatible parsing.
- Never log passwords, decryption keys, tokens, plaintext vault contents, or
  personal file paths at info level.

## Testing

Run the Python verification suites and the frontend build before opening a PR:

```powershell
python tests\run_all_tests.py
python tests\test_offline_verification.py

cd frontend
npm run build
```

If you add a feature, add a focused test where practical. If you cannot run a
suite because optional model weights are missing, say so in the PR.

## Pull requests

- Keep the diff focused and explain the user-visible outcome.
- Include reproduction steps for bug fixes.
- Update docs and `CHANGELOG.md` when behavior changes.
- Do not include secrets, local databases, vault blobs, or model weights.
- Do not bump the license or add dependencies with incompatible terms without
  discussion.

## Commit style

Use clear, imperative summaries. Conventional prefixes such as `feat:`, `fix:`,
`docs:`, `test:`, and `chore:` are welcome but not required.
