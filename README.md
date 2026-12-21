# Teleprompter

A desktop teleprompter, written in Rust with egui, that stays out of your screen share while you present.

- Build spec: [.scratch/teleprompter-plan/spec.md](.scratch/teleprompter-plan/spec.md)
- Build tickets: [.scratch/teleprompter-v1/issues/](.scratch/teleprompter-v1/issues/)
- Glossary: [CONTEXT.md](CONTEXT.md)

## Run

    cargo run --release

## Screen sharing

Both windows ask the OS to keep them out of screen shares and recordings.

- Windows 10 version 2004 (build 19041) and later: they are hidden.
- macOS: "hidden where macOS allows". On macOS 15 and later, apps that use ScreenCaptureKit
  can still capture them when you share the entire screen. Share a window or app instead, or
  keep the Prompter on a display you don't share. Help › Test my share checks your Mac.
- Older Windows and Linux: the Prompter shows a "May be visible in shares" badge.

## Voice follow

Turn on **Voice** (left of the speed slider, or Settings › Reading) and the Script scrolls
with your voice instead of at a fixed speed. Speech is recognised on your computer with
[whisper.cpp](https://github.com/ggml-org/whisper.cpp); nothing leaves it. The first time,
choose a Whisper model file, such as `ggml-base.en.bin` (English, 142 MB) or the faster
`ggml-tiny.en.bin` (75 MB), from
[whisper.cpp's models](https://huggingface.co/ggerganov/whisper.cpp/tree/main).

Building it compiles whisper.cpp, which needs CMake and a C++ compiler. Build without it
with `cargo build --no-default-features`.

## Where settings are kept

Settings live in `settings.toml` and recent Scripts in `state.json`, in the OS config folder:

- macOS: `~/Library/Application Support/Teleprompter/`
- Windows: `%APPDATA%\Teleprompter\config\`
- Linux: `~/.config/teleprompter/`

Delete them to reset. A file that can't be read is renamed to `*.bad` and defaults are used.

## Share a build

Versions are by month: `2026.12.0` is the December 2026 release. Push a version tag
(`git tag v2026.12.0 && git push origin v2026.12.0`). The Release workflow builds a
universal, ad-hoc signed macOS `.app` (as a DMG and a zip) and a Windows `.exe` (zipped),
and attaches them to a GitHub release. `scripts/package-macos.sh` builds the DMG locally. Send recipients [docs/INSTALL.md](docs/INSTALL.md), and
run through [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) before sharing.

## Develop

    cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test

## Fonts

The Prompter uses [Atkinson Hyperlegible](https://brailleinstitute.org/freefont) by the Braille Institute, bundled under the SIL Open Font License (`assets/fonts/OFL.txt`).
