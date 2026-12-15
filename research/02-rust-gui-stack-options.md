# 02 – Rust GUI stack options for the teleprompter

Researched 2026-12-15. Versions checked on crates.io that day: **tauri 2.13.1** (3.0.0-alpha.7 is in pre-release), **eframe/egui 0.38.1**, **slint 1.19.1**, **iced 0.14.0** (released 2025-12-07, with no newer stable version), and **winit 0.30.13** (0.31.0-beta.5 is in pre-release).

## Conclusion

- **Every candidate can reach the native window handle.** Each one gives you a `raw-window-handle` 0.6 handle. Tauri also has `ns_window()` and `hwnd()` methods. Screen-share exclusion is therefore possible with any of them, using a few lines of `objc2`/`windows` code if the framework does not do it for you.
- **The framework sets content protection itself in three cases: Tauri (`set_content_protected` / `content_protected`), egui/eframe (`ViewportCommand::ContentProtected`), and plain winit (`Window::set_content_protected`).** Slint and iced have no such setting. You would call winit (Slint, through `slint::winit_030::WinitWindowAccessor`) or the OS API through the raw handle (iced).
- **The OS feature is the real limit, not the framework.** On Windows every implementation calls `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, which works on Windows 10 2004 and later. On macOS every implementation sets `NSWindowSharingNone`, and Apple DTS says that on macOS 15.4+ ScreenCaptureKit can still capture such windows: "At this time there are no public APIs for preventing screen capture." This needs its own spike on the target macOS versions and with Zoom, Meet, Teams and OBS.
- **Recommendation: egui/eframe** is the best overall fit for a single-window overlay with an editor. It has every window flag we need built in, including content protection and mouse passthrough. It repaints continuously and its GPU renderer suits smooth scrolling. It has a multi-line `TextEdit`, and `egui_commonmark` (0.27.0) handles markdown. The binary is small because there is no webview. Its weakness is text editing: the editor is basic (no undo by default, no syntax highlighting, and IME quirks).
- **Runner-up: Tauri v2.** It has the most complete window API: content protection, always-on-top, click-through and transparency are all exposed. Its editor and markdown options are the richest, because any web editor such as CodeMirror can run in it. The costs are a two-language stack and smooth scrolling that depends on the system webview (WKWebView on macOS, WebView2 on Windows). Choose Tauri if the editor UX matters more than a pure-Rust stack.
- **Slint 1.19** is a solid choice too. It has `TextEdit` with undo/redo and `StyledText` + `@markdown` (added in 1.16/1.17). Click-through and content protection need the winit accessor. Note its GPL/royalty-free/commercial licensing.
- **iced 0.14** has everything we need, including `text_editor`, the `markdown` widget, and mouse passthrough tasks. But it has no content-protection call, it has gone a year without a release, and its API changes a lot between versions.
- **Plain winit plus a renderer** gives the most control and the smallest binary. It also means building the text editor and markdown layout ourselves, which is not worth it here.

## Comparison table

Legend: **Built-in** = first-party API. **Via handle** = possible with your own platform code through the raw handle. "(unverified)" = not confirmed in a primary source for this note.

| Criterion | Tauri v2 (2.13.1) | egui/eframe (0.38.1) | Slint (1.19.1) | iced (0.14.0) | winit 0.30.13 + renderer |
|---|---|---|---|---|---|
| Native handle (NSWindow/HWND) | Built-in: `Window::ns_window()` (macOS), `Window::hwnd()` (Windows), `HasWindowHandle` | `CreationContext`/`Frame` implement `HasWindowHandle` | `Window::window_handle()` (feature `raw-window-handle-06`); `WinitWindowAccessor::with_winit_window` | `window::run(id, \|&dyn Window\|)`, which implements `HasWindowHandle` | `Window` implements `HasWindowHandle` |
| Content protection / capture exclusion | **Built-in**: `set_content_protected(bool)`, builder `content_protected`, config `contentProtected` | **Built-in**: `ViewportCommand::ContentProtected(bool)`, which calls winit's `set_content_protected` | Not exposed; call winit through `WinitWindowAccessor` | Not exposed; use the raw handle with OS calls | **Built-in**: `set_content_protected` (macOS, Windows) |
| Transparent window | `transparent(true)` + CSS rgba background | `with_transparent(true)` (on macOS also `with_has_shadow(false)`) | Translucent `background` brush (changelog transparency fixes in 1.18/1.19) | `Settings.transparent` | `with_transparent` (the docs call it a hint) |
| Readable text over transparency | Yes: alpha on the background only | Yes: paint a semi-transparent panel and draw opaque text | Yes (same approach) | Yes (same approach) | Yes (your own renderer) |
| Always-on-top | `set_always_on_top` | `with_always_on_top()` / `WindowLevel` | `always-on-top` Window property | `Settings.level` / `window::set_level` | `WindowLevel::AlwaysOnTop` |
| Click-through | `set_ignore_cursor_events` | `with_mouse_passthrough` | Through winit `set_cursor_hittest` | `window::enable_mouse_passthrough` | `set_cursor_hittest(false)` |
| Smooth 60 fps scroll | Webview rAF/CSS (WKWebView, WebView2): usually fine, not benchmarked | GPU (wgpu/glow), continuous repaint: well suited, not benchmarked | GPU/software renderers, animation API: well suited, not benchmarked | wgpu + `window::frames()` subscription: well suited, not benchmarked | Yes, but you build it |
| Multi-line script editor | Any web editor (textarea, CodeMirror, Monaco) | `TextEdit::multiline`: basic | `TextEdit` widget with `undo()`/`redo()` | `text_editor` widget (cosmic-text based) | Build it yourself (cosmic-text helps) |
| Markdown rendering | Any JS markdown library, or Rust `pulldown-cmark` producing HTML | `egui_commonmark` 0.27.0 (third party) | `StyledText` + `@markdown`, runtime parsing API (1.16/1.17+) | `markdown` widget (feature `markdown`) | `pulldown-cmark` (0.13.6) + your own layout |
| macOS/Windows maturity | High; widely used | High; used in many tools (e.g. Rerun) | High; commercially backed | Medium; pre-1.0, breaking changes each release | winit is the base layer for most of these |
| Bundle size | Officially "a minimal Tauri app can be less than 600KB" (relies on the system webview) | A few MB (unverified; no official figure) | A few MB (unverified) | A few MB (unverified) | Smallest (unverified) |
| Licence | MIT/Apache-2.0 | MIT/Apache-2.0 | GPLv3, royalty-free, or commercial (unverified) | MIT | Apache-2.0 (unverified) |

## Details

### Screen-share exclusion: what the frameworks actually call

- **winit 0.30.13** `Window::set_content_protected`. Its doc says it "Prevents the window contents from being captured by other apps." It is unsupported on iOS, Android, X11, Wayland, Web and Orbital. The macOS note says it "doesn't completely prevent all apps from reading the window content". The source code shows:
  - **Windows:** `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE | WDA_NONE)`.
  - **macOS:** `setSharingType(NSWindowSharingNone | NSWindowSharingReadOnly)`.
- **tao** (Tauri's windowing fork) `set_content_protection` makes the same calls (`WDA_EXCLUDEFROMCAPTURE` on Windows; the macOS delegate on the main thread). In Tauri 2.13.1, `Window::set_content_protected` and `WindowBuilder::content_protected` are both documented "Prevents the window contents from being captured by other apps." and have no platform cfg gate.
- **egui-winit** (main branch) maps `ViewportCommand::ContentProtected(v)` to `window.set_content_protected(v)`, so eframe gets the winit behaviour.
- **Slint** and **iced** have no matching API (searched the source and docs). Workarounds:
  - Slint: `app.window().with_winit_window(|w| w.set_content_protected(true))` (winit backend).
  - iced: `window::run(id, |w| /* raw handle -> objc2/windows call */)`.
- **Windows OS facts (Microsoft Learn).** `WDA_EXCLUDEFROMCAPTURE` was "Introduced in Windows 10 Version 2004". On earlier versions it "behave[s] as if WDA_MONITOR is applied", which shows as a black box. It works only on a top-level window owned by the calling process. IOActive (2026) notes it is not a security control: RDP sessions, injection into the owning process, and kernel-level capture can all get around it. For a teleprompter this is acceptable, because the goal is only keeping the window out of ordinary screen shares.
- **macOS OS facts.** Apple's Developer Forums thread 792152 reports that `NSWindowSharingNone` windows are still captured by ScreenCaptureKit on macOS 15.4+. The accepted DTS answer says: "At this time there are no public APIs for preventing screen capture." **Exclusion on current macOS is therefore not guaranteed by any framework.** Behaviour in Zoom, Teams, Meet and OBS on macOS 15/26 is unverified and needs testing.

### Transparency with readable text

- Every option supports a transparent window surface. For readable text, make only the background translucent (an rgba fill) and keep the text fully opaque. Do not use whole-window alpha, which would also fade the text.
- Tauri:
  - The builder doc says: "writing colors with alpha values different than `1.0` will produce a transparent window". On Windows, `no_redirection_bitmap` avoids a white flash.
  - `set_background_color` has platform caveats: the alpha channel is ignored on the Windows window layer, and it is "not implemented for the webview layer" on macOS.
  - The config reference says `app.macOSPrivateApi` (which enabled the transparent background API) is a "No-op in Tauri 2.12.1+ because the APIs are always enabled now". Whether this affects Mac App Store acceptance is unverified.
- egui: `with_transparent` docs say to combine it with `with_has_shadow(false)` on macOS to avoid ghosting. If it still does not work, set transparency through eframe (renderer support).
- Slint 1.19 changelog entries:
  - "Fixed transparent windows with Skia, and with FemtoVG WGPU on Direct3D".
  - 1.18: "macOS: windows are now only transparent when their background brush is translucent or they have no decorations."

### Always-on-top and click-through

- Every framework supports both (see the table).
- winit says `set_window_level` is "just a hint to the OS". Unsupported platforms for `WindowLevel` are iOS, Android, Web and Wayland, so macOS and Windows are fine.
- `set_cursor_hittest(false)` passes events "through the window such that any other window behind it receives them".
- Usability note for click-through: once the window ignores the mouse, it needs a global hotkey or tray toggle to become interactive again. None of these frameworks provide one by default. Tauri has a global-shortcut plugin. For the others, use a crate such as `global-hotkey` (not researched here).

### Smooth scrolling

- None of the frameworks publishes a fps guarantee, and we have not benchmarked any of them.
- egui: immediate mode, repaints on `request_repaint`, wgpu/glow backends.
- iced: `window::frames()` subscription produces items at the window's refresh rate (doc comment in `runtime/src/window.rs`).
- Slint 1.19: changelog says animations "are no longer limited to about 60 FPS on high-refresh displays" (in the web-backend section).
- Tauri: `requestAnimationFrame` or CSS transforms in the system webview.
- Recommendation: build a small prototype that scrolls long text at sub-pixel speeds on a 60 Hz and a 120 Hz ProMotion display before committing to a stack.

### Script editor and markdown

- **Tauri:** the strongest option. A full web editor such as CodeMirror 6 runs in the webview, and markdown rendering uses JS libraries or `pulldown-cmark` output.
- **egui:**
  - `TextEdit::multiline` is serviceable for plain text.
  - For markdown, use `egui_commonmark` 0.27.0, a third-party crate.
  - Rich editing features (syntax highlighting, robust undo) are limited (unverified in detail).
- **Slint:**
  - `TextEdit` gained `undo()`/`redo()` and `has-selection` in 1.19, and a copy/paste context menu earlier.
  - `StyledText` with the `@markdown(...)` macro arrived in 1.16.0 (2026-04-16), and a runtime markdown parsing API arrived in 1.17.0 (2026-06-24).
- **iced:** `text_editor` widget plus `markdown` widget behind the `markdown` feature.

### Maturity and bundle size

- **Tauri:**
  - 2.x is stable, with frequent releases (2.13.1 published 2026-12-13).
  - 3.0 is in alpha (3.0.0-alpha.7). Expect a migration within the app's lifetime.
  - Officially, a minimal app can be under 600KB because it uses the OS webview. WebView2 is preinstalled on current Windows (not re-verified here).
- **egui:** frequent releases (0.38.1 on 2026-12-15). Still 0.x, with breaking changes each minor version.
- **Slint:** 1.x semver-stable (1.19.1, 2026-11-24).
- **iced:** 0.14.0 dates from 2025-12-07, with no 0.15 on crates.io as of this writing.
- **winit:** 0.31 is in beta. egui and iced pin 0.30.
- Binary sizes for egui, Slint, iced and winit are not officially published. Treat "a few MB" as an estimate to verify with a release build.

## Sources

- crates.io API, versions as of 2026-12-15: https://crates.io/api/v1/crates/tauri, https://crates.io/api/v1/crates/eframe, https://crates.io/api/v1/crates/slint, https://crates.io/api/v1/crates/iced, https://crates.io/api/v1/crates/winit, https://crates.io/api/v1/crates/egui_commonmark, https://crates.io/api/v1/crates/pulldown-cmark
- Tauri `Window` docs: https://docs.rs/tauri/latest/tauri/window/struct.Window.html
- Tauri `WebviewWindow` docs: https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html
- Tauri window source (`ns_window`, `hwnd`, `set_content_protected`): https://docs.rs/tauri/latest/src/tauri/window/mod.rs.html
- Tauri 2.13.1 source: https://github.com/tauri-apps/tauri/blob/tauri-v2.13.1/crates/tauri/src/window/mod.rs
- Tauri config reference (`macOSPrivateApi`): https://v2.tauri.app/reference/config/
- Tauri overview (600KB claim): https://v2.tauri.app/docs/
- Tauri window customization: https://v2.tauri.app/learn/window-customization/
- Original Tauri content-protection PR: https://github.com/tauri-apps/tauri/pull/5132
- tao Windows implementation: https://github.com/tauri-apps/tao/blob/master/src/platform_impl/windows/window.rs
- tao macOS implementation: https://github.com/tauri-apps/tao/blob/master/src/platform_impl/macos/window.rs
- winit 0.30.13 window docs/source: https://docs.rs/winit/latest/x86_64-apple-darwin/src/winit/window.rs.html
- winit Windows implementation: https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/window.rs
- winit macOS implementation: https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/macos/window_delegate.rs
- egui `ViewportBuilder`: https://docs.rs/egui/latest/egui/viewport/struct.ViewportBuilder.html
- egui-winit (`ContentProtected` mapping): https://github.com/emilk/egui/blob/main/crates/egui-winit/src/lib.rs
- egui viewport source: https://github.com/emilk/egui/blob/main/crates/egui/src/viewport.rs
- eframe `HasWindowHandle` implementation: https://github.com/emilk/egui/blob/0.38.1/crates/eframe/src/epi.rs
- iced 0.14 runtime window API (`run`, `enable_mouse_passthrough`, `set_level`, `Window: HasWindowHandle`): https://github.com/iced-rs/iced/blob/0.14.0/runtime/src/window.rs
- iced window settings: https://github.com/iced-rs/iced/blob/0.14.0/core/src/window/settings.rs
- iced widgets (`text_editor`, `markdown`): https://github.com/iced-rs/iced/blob/0.14.0/widget/src/lib.rs
- Slint `WindowHandle` / raw-window-handle: https://github.com/slint-ui/slint/blob/v1.19.1/internal/core/api.rs
- Slint `winit_030::WinitWindowAccessor`: https://github.com/slint-ui/slint/blob/v1.19.1/api/rs/slint/lib.rs
- Slint changelog: https://github.com/slint-ui/slint/blob/v1.19.1/CHANGELOG.md
- Slint Window element: https://docs.slint.dev/latest/docs/slint/reference/window/window/
- Microsoft `SetWindowDisplayAffinity`: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity
- Apple Developer Forums 792152 (NSWindowSharingNone vs ScreenCaptureKit, macOS 15.4+): https://developer.apple.com/forums/thread/792152
- IOActive, "The DRM flag that isn't DRM" (2026): https://www.ioactive.com/the-drm-flag-that-isnt-drm/
