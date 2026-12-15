# Teleprompter

A desktop teleprompter, written in Rust with egui, that stays out of your screen share while you present.

- Build spec: [.scratch/teleprompter-plan/spec.md](.scratch/teleprompter-plan/spec.md)
- Build tickets: [.scratch/teleprompter-v1/issues/](.scratch/teleprompter-v1/issues/)
- Glossary: [CONTEXT.md](CONTEXT.md)

## Run

    cargo run --release

## Screen sharing

The window asks the OS to keep it out of screen shares and recordings.

- Windows 10 version 2004 (build 19041) and later: they are hidden.
- macOS: "hidden where macOS allows". On macOS 15 and later, apps that use ScreenCaptureKit
  can still capture them when you share the entire screen. Share a window or app instead, or
  keep the Prompter on a display you don't share. Settings › Screen sharing › Test my share checks your Mac.
- Older Windows and Linux: the Prompter shows a "May be visible in shares" badge.

## Where settings are kept

Settings live in `settings.toml` and recent Scripts in `state.json`, in the OS config folder:

- macOS: `~/Library/Application Support/Teleprompter/`
- Windows: `%APPDATA%\Teleprompter\config\`
- Linux: `~/.config/teleprompter/`

Delete them to reset. A file that can't be read is renamed to `*.bad` and defaults are used.

## Share a build

Push a version tag (`git tag v0.1.0 && git push origin v0.1.0`). The Release workflow
builds a universal, ad-hoc signed macOS `.app` and a Windows `.exe`, zips them, and
attaches both to a GitHub release. Send recipients [docs/INSTALL.md](docs/INSTALL.md), and
run through [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) before sharing.

## Develop

    cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test

## Fonts

The Prompter uses [Atkinson Hyperlegible](https://brailleinstitute.org/freefont) by the Braille Institute, bundled under the SIL Open Font License (`assets/fonts/OFL.txt`).
