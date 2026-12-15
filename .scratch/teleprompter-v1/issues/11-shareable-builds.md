# 11: Shareable builds

**What to build:** Pushing a version tag builds a universal (arm64 + x86_64), ad-hoc signed macOS `.app` zipped with `ditto`, and a Windows `.exe` zip, attached to a GitHub release. A recipient note explains "Open Anyway" and "Run anyway". `RELEASE_CHECKLIST.md` lists the manual checks.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Release workflow with a macOS and Windows matrix, archiving the `.app` before upload
- [ ] cargo-packager config for the `.app` bundle
- [ ] `docs/INSTALL.md` (recipient note) and `RELEASE_CHECKLIST.md`
