# Teleprompter v1: build spec

Status: ready to build. Two confirmation checks are still pending (see [Pending checks](#pending-checks)), and neither blocks starting.
Map: [map.md](map.md). Glossary: [CONTEXT.md](../../CONTEXT.md). Decisions live in the linked tickets; this spec gathers them in one place.

## Goal

A desktop teleprompter, written in Rust, that a presenter reads from during a video call. It stays out of what the call's viewers see. It imports `.txt` and `.md` Scripts, lets the presenter edit them in the app, and scrolls them in a translucent, always-on-top Prompter window.

- **Platforms**: macOS first, then Windows 10 2004+ / 11. Linux is out of scope.
- **Audience**: the author and a few people it's shared with. Not a public release.

## Windows

The app has two windows. Both request Screen-share exclusion.

### Editor window

A normal window. It holds:

- a plain multi-line text editor for the Script, with undo/redo and copy/paste;
- the controls;
- the settings.

### Prompter window

The window the presenter reads from. Source: [How should the Prompter window look and behave?](issues/05-prompter-window-behavior.md).

- **Layout**: a frameless "top strip" that opens docked top-centre, under the webcam.
  - It can be dragged by a handle, resized, and snapped to presets: top-centre, top-left, top-right, centre, bottom-centre.
- **Transparency**: fades **only the background**. Text stays fully opaque.
  - Text colour and background colour are chosen by the presenter.
- **Reading line**: a marked line with an arrow, about 40% of the way down.
- **Font size**: 16 to 120 pt, default 40. Set with a slider or Cmd/Ctrl + / − / 0.
- **Window options**:
  - always-on-top: toggle, on by default;
  - click-through: toggle, always starts off;
  - mirror: toggle, off by default.
- **Visible play/pause button**. **Space** toggles play/pause while this window has focus.
- **Mouse actions are configurable**:

  | Input | Options | Default |
  |---|---|---|
  | Wheel | pause and scroll, scroll and keep playing, change Scroll speed | pause and scroll |
  | Single click | play/pause, nothing | play/pause |
  | Double click | nothing, jump to next Section | nothing |

## Script

Source: [What is a Script, and how is it edited?](issues/07-script-model-and-editing.md).

- **`.md` files**: parsed as CommonMark plus the GitHub extensions (tables, strikethrough, task lists, autolinks) and rendered formatted.
  - Links are styled but not clickable during a Reading.
  - Images load relative to the Script file. A missing image shows its alt text.
- **`.txt` files**: plain text with no markdown parsing. Blank lines separate paragraphs.
- **Cues**: `[TEXT IN CAPS]` renders in an accent colour and is not meant to be spoken. Cues work in both formats.
- **Sections**: each heading starts a Section. Sections are the jump points.
- **Opening**:
  - File > Open;
  - drag-and-drop onto either window;
  - the 10 most recent Scripts.
- **Saving**:
  - Save writes back to the original file. Save As writes a new file.
  - A new Script defaults to `.md`.
  - The app warns about unsaved changes before closing.
- **Live editing**: edits show in the Prompter window immediately and keep the current position.
- **Encodings**: UTF-8 (with or without BOM) and UTF-16 with BOM. Anything else shows a clear error with an "open anyway (lossy)" option.

## Reading and Scroll speed

Source: [How does Scroll speed work during a Reading?](issues/06-scroll-speed-model.md).

- **Scroll speed**:
  - a level from 1 to 20, default 5, step ±1;
  - changes ease in over about 250 ms;
  - mapped to px/s **scaled by font size**, so the reading pace doesn't change when the font does.
- **Controls**:
  - play/pause;
  - faster/slower;
  - back or forward one paragraph;
  - previous or next Section;
  - jump to top.
- **Countdown**: 3-2-1 before scrolling starts. On by default and can be switched off. It does not run on resume.
- **End of Script**: scrolling stops when the last line reaches the Reading line.
- **Mouse wheel**: with the default action, the wheel pauses auto-scroll and moves the text. Play resumes it.

States: `Idle → Countdown → Playing ⇄ Paused → Finished`. Jumps and wheel moves are allowed in every state except Countdown.

## Control while another app has focus

Source: [How is a Reading controlled while another app has focus?](issues/09-global-control.md).

Global hotkeys use the modifier ⌃⌥ on macOS and Ctrl+Alt on Windows. All of them can be rebound, and the app warns about conflicts.

| Action | Key |
|---|---|
| Play/pause | Space |
| Faster / slower | ↑ / ↓ |
| Back / forward a paragraph | ← / → |
| Previous / next Section | PgUp / PgDn |
| Click-through on/off | C |
| Show/hide Prompter window | H |

- Space on its own is never registered globally.
- If a hotkey fails to register, the app shows a visible error.
- No macOS permission is needed: the app uses Carbon `RegisterEventHotKey`.
- Binding a **media key** needs Accessibility permission. The app asks only when the presenter binds one.
- Keyboard-style foot pedals and clickers work through rebinding.

## Screen-share exclusion

Sources:
- [Which OS mechanisms exclude a window from screen sharing, and which calls honor them?](issues/01-screen-share-exclusion-apis.md)
- [What does the app promise on macOS when capture exclusion fails?](issues/08-macos-exclusion-fallback.md)

**Mechanism**: both windows send `egui::ViewportCommand::ContentProtected(true)`. That maps to:
- `NSWindow.sharingType = .none` on macOS;
- `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` on Windows.

**Windows**: a real promise on build 19041 or later.

**macOS**: the app says "hidden where macOS allows". ScreenCaptureKit on macOS 15+ can capture the window anyway.
- A first-launch tip (also under Help) says to share a window or app rather than the entire screen, or to keep the Prompter window on a display that isn't shared.
- An opt-in **"Test my share"** button takes a ScreenCaptureKit screenshot and reports whether the Prompter window appears in it.
  - It asks for Screen Recording permission only when clicked.
  - It is labelled as a signal, not proof.
- When exclusion is known not to work (Windows earlier than 2004, or an unsupported OS), the Prompter window shows a **"May be visible in shares"** badge.

## Persistence

Source: [What does the app remember between launches, and where?](issues/10-persistence.md).

- **`settings.toml`** (human-editable) stores every setting above **except click-through**, which always starts off.
- **`state.json`** stores the recent Scripts and a per-Script last position (Section and offset). Reopening a Script offers "Resume from Section X?".
- **Location**:
  - macOS: `~/Library/Application Support/Teleprompter`;
  - Windows: `%APPDATA%\Teleprompter`.
- **Missing file**: the app uses defaults silently.
- **Corrupt file**: the app renames it to `*.bad`, uses defaults and shows a one-line notice.
- **Off-screen window**: reset to the top-centre preset on the main display.

## Architecture

Source: [Choose the GUI stack](issues/03-choose-gui-stack.md). ADR: [0001](../../docs/adr/0001-egui-eframe-for-gui.md).

**Stack**: egui/eframe 0.38, all Rust. Fallback if scrolling stutters: Tauri v2.

**Principle**: domain logic lives in plain modules with **no egui dependency**. The GUI is a thin layer, and platform code sits behind traits. Modules depend on abstractions, not on egui or OS APIs.

| Module | Responsibility | Depends on |
|---|---|---|
| `script` | Decode bytes (encodings); parse `.md`/`.txt` into a `Script` of blocks, Cues and Sections; save | `pulldown-cmark` |
| `reading` | State machine, Scroll speed level → px/s, easing, Countdown, end-of-Script; pure `tick(dt)` | `script` (Section offsets via a layout trait) |
| `settings` | `Settings` / `AppState` types, defaults, `SettingsStore` trait, `FileStore` with corrupt-file recovery | `serde`, `toml`, `serde_json`, `directories` |
| `hotkeys` | `Action` enum, `Binding`, conflict detection, `HotkeyService` trait, `global-hotkey` adapter | `global-hotkey` 0.11 |
| `platform` | `CaptureExclusion` capability check (OS/build detection), macOS share self-test | `objc2-*`, `windows` |
| `ui` | Editor window, Prompter window (renders the parsed Script with LayoutJobs, Cues, Reading line), settings panel | `eframe`, `rfd` (file dialogs) |
| `app` | Composition root: wires the stores, services and windows | all |

- **Prompter rendering**: render the parsed `Script` directly into egui `LayoutJob`s, so Cue colouring, Section offsets and scroll positions are under our control. Use `egui_commonmark` only if it can expose those.
- **Error handling**:
  - one `thiserror` error enum per module;
  - no `unwrap`/`expect` outside tests;
  - every user-facing failure becomes a visible notice in the UI, never a silent no-op or a crash.

## Quality

Source: [What is tested automatically, and what is checked by hand?](issues/12-testing-strategy.md).

- **Test-first** for `script`, `reading`, `settings` and hotkey conflict detection.
- **`egui_kittest` flows**:
  - open, edit and see the Prompter update;
  - play/pause;
  - wheel pauses auto-scroll.
- **No pixel snapshots.**
- **`RELEASE_CHECKLIST.md`** (manual): exclusion in Zoom, Meet and Teams per OS, smoothness, transparency and colours, hotkeys, first launch from a downloaded zip.
- **CI**: GitHub Actions on macOS and Windows: `fmt --check`, `clippy -D warnings`, `test`.

## Distribution

Source: [How do a few people install and run the app on macOS and Windows?](issues/11-distribution.md).

- **Packaging**: cargo-packager. macOS ships a universal `.app` (arm64 + x86_64 via `lipo`), ad-hoc signed, in a zip made with `ditto`. Windows ships an unsigned `.exe` in a zip.
- **Release builds**: a version tag triggers them in the same Actions workflow.
- **Recipient note**: covers macOS "Open Anyway" and Windows "Run anyway". Windows 11 Smart App Control blocks unsigned apps; paid signing is the escape hatch if that comes up.

## Pending checks

These confirm or adjust the spec. They don't block starting work.

- [Verify Screen-share exclusion on a real call on macOS](issues/04-verify-exclusion-on-mac.md): may drop "Test my share" or harden the macOS wording. It also confirms smooth scrolling in egui, which decides whether egui is kept over Tauri.
- [Verify Screen-share exclusion on a real call on Windows](issues/13-verify-exclusion-on-windows.md): confirms the Windows promise.

## Out of scope (v1)

- Linux.
- Public release: notarization, store, auto-update.
- Richer editing: find/replace, syntax highlighting.
- Phone remote.
