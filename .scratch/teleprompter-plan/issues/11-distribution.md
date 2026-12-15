# How do a few people install and run the app on macOS and Windows?

Type: research
Status: resolved
Blocked by: none

## Question

For an egui/eframe app shared with a handful of people (not a public release): what's the least-friction way to package and hand it over on macOS (an `.app` bundle in a zip or DMG, ad-hoc signing vs a paid Developer ID, Gatekeeper quarantine and "Open anyway" on macOS 15/26, Apple Silicon and Intel) and on Windows (a plain `.exe` vs an installer, SmartScreen warnings)? Which Rust tools build these (cargo-bundle, cargo-packager, cargo-dist), and can GitHub Actions build both from one repo?

## Answer

- **macOS**: a universal (arm64 + x86_64) `.app`, ad-hoc signed, zipped with `ditto` or put in a DMG. Since macOS 15, Control-click > Open no longer bypasses Gatekeeper. Recipients use System Settings > Privacy & Security > Open Anyway once per app. The paid upgrade path, if needed, is Developer ID plus notarization (99 USD/yr), shipped as a stapled DMG.
- **Windows**: an unsigned `.exe` in a zip, where SmartScreen offers "Run anyway". Windows 11 **Smart App Control** blocks unsigned apps outright. A recipient who has it on needs Microsoft Artifact Signing (from 9.99 USD/month).
- **Tooling**: cargo-packager 0.11.8 (`.app`/DMG, NSIS/MSI). The universal binary needs a manual `lipo`. cargo-bundle is alpha, and dist targets command-line tools.
- **CI**: one GitHub Actions matrix (`macos-latest`, `windows-latest`). Archive the `.app` before uploading, because upload-artifact drops file permissions.
- **Recommendation**: free ad-hoc and unsigned zips plus a one-page "how to open" note for recipients. Pay for signing only if that friction becomes a problem.

Detail: [research/11-distribution.md](../../../research/11-distribution.md)
