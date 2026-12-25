## Summary

Describe the user-visible change and why it is needed.

## Type

- [ ] Bug fix
- [ ] Feature / improvement
- [ ] Documentation
- [ ] Build / packaging / tests
- [ ] Refactor with no behavior change

## Verification

Describe how you tested the change, including commands run:

- [ ] `powershell -ExecutionPolicy Bypass -File scripts\build.ps1` (or explain why not)
- [ ] `powershell -ExecutionPolicy Bypass -File scripts\api_suite.ps1`
- [ ] `powershell -ExecutionPolicy Bypass -File scripts\ui_test.ps1` (if UI changed)

## Checklist

- [ ] Changes stay offline-only (no runtime network calls, CDNs, remote fonts or telemetry).
- [ ] No passwords, decryption keys, tokens, vault plaintext or private paths are logged or committed.
- [ ] Schema changes are additive/idempotent and never drop user data.
- [ ] Crypto/container changes bump the version and remain backward compatible (or are called out explicitly).
- [ ] Documentation and `CHANGELOG.md` are updated when behavior changes.
- [ ] Release artifacts (`dist/IntelliFile-windows-x64.zip`, `dist/SHA256SUMS.txt`) are refreshed if the executable or UI bundle changed.
