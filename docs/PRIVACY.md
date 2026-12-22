# Privacy Model

FILE XTRACTOR is designed so that your files, searches, and encrypted vault
stay on the device where the app runs.

## What we collect

Nothing is sent off-device. There is no analytics service, advertising SDK,
crash uploader, remote logging, cloud sync, or account server.

The app stores the following locally:

- Account records (username, display name, optional email, Argon2id password hash)
- Session token hashes and expiry timestamps
- Per-user privacy acceptance and permission choices
- A local audit trail of auth, privacy, and vault events
- File index metadata, extracted text, and embeddings for folders you choose
- Encrypted vault blobs and their metadata

## What leaves the device

Only what you explicitly export:

- A downloaded encrypted `.html` share file (ciphertext only)
- Any decrypted file you choose to save or share
- Optional diagnostic logs, if you enable local diagnostics and copy them yourself

## Runtime network posture

- The API binds to `127.0.0.1` only.
- The frontend is served from the local backend; there are no CDN fonts,
  map tiles, or external scripts.
- Optional AI models run locally. Downloading model weights is a setup step,
  not a runtime call.

## Consent and permissions

After every sign-in, the privacy gate displays:

1. The current policy version and its commitments.
2. The local security stack (Argon2id, AES-256-GCM, hashed sessions, offline mode).
3. Six optional permissions with clear descriptions.

Consent is versioned in `privacy_acceptances`; grants are stored in
`user_permissions`. Turning a permission off disables that local feature; it
does not delete your files or vault.

## Data retention and deletion

- Deleting a vault item removes its metadata row and encrypted blob.
- `secure_delete` is enabled so deleted SQLite pages are overwritten.
- Removing `%LOCALAPPDATA%\IntelliFile` removes the local database and vault.
- Uninstalling the app does not automatically remove that folder.

## Limits

This is a local privacy model, not a guarantee against a compromised operating
system. Use full-disk encryption, a locked screen, and a trusted machine.
The SQLite database is not encrypted at rest; only vault payloads and
password/token hashes receive cryptographic protection.

## Contact

For privacy questions, open a discussion or follow the process in
[SECURITY.md](../SECURITY.md) for sensitive reports.
