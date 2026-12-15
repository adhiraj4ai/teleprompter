# What is tested automatically, and what is checked by hand?

Type: grilling
Status: resolved
Blocked by: none

## Question

Which parts get automated tests: Script parsing (markdown, Cues, Sections, encodings), the scroll model (speed level to px/s, easing, pause and resume, end-of-Script stop), persistence (load, save, corrupt-file recovery), hotkey conflict detection? Which need a manual release checklist instead (Screen-share exclusion in Zoom, Meet and Teams on each OS, smoothness, transparency)? Is CI wanted, and on which OSes?

## Answer

- **Automated, test-first**: Script parsing (markdown, Cues, Sections, encodings), the scroll model (speed level to px/s, easing, pause and resume, end-of-Script stop), persistence (load, save, corrupt-file recovery, off-screen restore) and hotkey conflict detection. Each lives in a plain Rust module with no egui dependency, so it is fast to test and the GUI stays a thin layer.
- **GUI tests**: a few `egui_kittest` flows: open a Script, edit it and see the Prompter update, play/pause, and the wheel pausing auto-scroll. No pixel snapshots.
- **Manual release checklist** (`RELEASE_CHECKLIST.md` in the repo), run before each shared build: Screen-share exclusion in Zoom, Meet and Teams on each OS, scroll smoothness, transparency and colours, global hotkeys, and first launch from a downloaded zip (Open Anyway / Run anyway).
- **CI**: GitHub Actions on macOS and Windows on every push: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`. The same workflow builds the shareable zips on a version tag.
- **Coverage**: no numeric target. Every logic module ships with tests, and every bug fix adds a regression test.
