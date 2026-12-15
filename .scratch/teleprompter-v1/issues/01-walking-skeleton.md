# 01: Walking skeleton

**What to build:** The presenter launches the app, opens a `.txt` Script with File > Open, and sees it in an editor window and, unscrolled, in a Prompter window. Both windows request Screen-share exclusion. The crate has its final module layout (`script`, `reading`, `settings`, `hotkeys`, `platform`, `ui`, `app`) and per-module error types, and CI runs on macOS and Windows.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] `cargo run` opens the editor window and the Prompter window
- [ ] File > Open loads a UTF-8 `.txt` file. A read failure shows a visible notice instead of panicking
- [ ] Both windows send `ContentProtected(true)`
- [ ] Unit tests cover loading a Script from bytes
- [ ] GitHub Actions on macOS and Windows runs `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test`
