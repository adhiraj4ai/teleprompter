# Teleprompter

A desktop teleprompter, written in Rust with egui, that stays out of your screen share while you present.

- Build spec: [.scratch/teleprompter-plan/spec.md](.scratch/teleprompter-plan/spec.md)
- Build tickets: [.scratch/teleprompter-v1/issues/](.scratch/teleprompter-v1/issues/)
- Glossary: [CONTEXT.md](CONTEXT.md)

## Run

    cargo run --release

## Develop

    cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test

## Fonts

The Prompter uses [Atkinson Hyperlegible](https://brailleinstitute.org/freefont) by the Braille Institute, bundled under the SIL Open Font License (`assets/fonts/OFL.txt`).
