# How do a few people install and run the app on macOS and Windows?

Type: research
Status: open
Blocked by: none

## Question

For an egui/eframe app shared with a handful of people (not a public release): what's the least-friction way to package and hand it over on macOS (an `.app` bundle in a zip or DMG, ad-hoc signing vs a paid Developer ID, Gatekeeper quarantine and "Open anyway" on macOS 15/26, Apple Silicon and Intel) and on Windows (a plain `.exe` vs an installer, SmartScreen warnings)? Which Rust tools build these (cargo-bundle, cargo-packager, cargo-dist), and can GitHub Actions build both from one repo?
