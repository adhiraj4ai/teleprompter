# Map: Rust teleprompter that hides from screen sharing

Label: wayfinder:map

## Destination

A build-ready spec and architecture for v1 of the teleprompter (macOS first, then Windows), with every platform and tech decision settled, so that you or an agent can start implementing without further decisions.

**Build spec:** [spec.md](spec.md) gathers every decision below. Status: ready to build. The macOS and Windows call checks are still pending and only confirm it.

## Notes

- Domain: desktop app in Rust. Glossary in [CONTEXT.md](../../CONTEXT.md); use its terms.
- v1 platforms: macOS (primary, Jugal is on a Mac) and Windows.
- Screen-share exclusion must hold on Zoom, Google Meet in Chrome, and Microsoft Teams, for both full-screen and single-window sharing.
- Audience: Jugal plus a few people it's shared with. Not a public release.
- Tracker: local markdown (no GitHub repo yet). Move to GitHub Issues if a `teleprompter` repo gets added to the project.
- Standing preferences: clean code, SOLID principles, proper error handling.
- Skills for grilling tickets: grilling + domain-modeling.

## Decisions so far

<!-- one line per resolved ticket: [title](issues/NN-slug.md): gist -->

- [Which OS mechanisms exclude a window from screen sharing, and which calls honor them?](issues/01-screen-share-exclusion-apis.md): reliable on Windows 10 2004+. On macOS 15+ ScreenCaptureKit ignores the flag and no public API blocks capture.
- [Which Rust GUI stacks can host the Prompter window?](issues/02-rust-gui-stack-options.md): all five can. egui/eframe leads, Tauri v2 is runner-up because of its editor and markdown.
- [Choose the GUI stack](issues/03-choose-gui-stack.md): egui/eframe, all Rust, with an editor window separate from the Prompter window. Provisional on the macOS test, with Tauri v2 as the fallback.
- [How should the Prompter window look and behave?](issues/05-prompter-window-behavior.md): a top strip under the webcam where only the background fades, with a reading line. Always-on-top can be toggled, text and background colours can be picked, and the mouse wheel scrolls. Click-through and mirror are optional. Position can be dragged or set from presets, and mouse actions are configurable.
- [How does Scroll speed work during a Reading?](issues/06-scroll-speed-model.md): a 1 to 20 level scaled by font size, starting at 5 and eased in steps of 1. Five controls, the mouse wheel pauses auto-scroll, a 3-second countdown, stop at the end, one global last-used speed.
- [What is a Script, and how is it edited?](issues/07-script-model-and-editing.md): full CommonMark plus GFM rendering, `.txt` as plain text. `[CAPS]` cues and heading jump points. Live editing during a Reading, save back to the original file, UTF-8/UTF-16, font size 16 to 120 pt set by the user.
- [How is a Reading controlled while another app has focus?](issues/09-global-control.md): Space works in the Prompter window only. Global hotkeys use ⌃⌥ or Ctrl+Alt plus keys, can be rebound, and work with keyboard-style pedals. No macOS permission is needed unless media keys are bound.
- [What does the app remember between launches, and where?](issues/10-persistence.md): all settings except click-through, which always starts off. Per-Script resume position, `settings.toml` and `state.json` in the OS config directory, safe fallback when a file is corrupt, off-screen windows moved back to the default spot.
- [How do a few people install and run the app on macOS and Windows?](issues/11-distribution.md): free ad-hoc/unsigned zips built by cargo-packager in one Actions matrix, with an "Open Anyway" note. Pay for signing only if Smart App Control or Gatekeeper friction bites.
- [What is tested automatically, and what is checked by hand?](issues/12-testing-strategy.md): GUI-free logic modules tested first, a few egui_kittest flows, a manual release checklist for screen-share hiding, and CI on macOS and Windows (fmt, clippy -D warnings, tests, tagged zips).
- [What does the app promise on macOS when capture exclusion fails?](issues/08-macos-exclusion-fallback.md): "hidden where macOS allows", a first-launch tip to share a window and not the whole screen, an opt-in "Test my share" check, and a badge when exclusion is known not to work.

## Not yet specified

_Nothing left in the fog. The remaining work is the open tickets._


## Out of scope

- Linux support: neither X11 nor Wayland can exclude a window from capture, so the core promise can't be kept there.
- Public release: notarization, store listing, auto-update.
- Richer script editing (find and replace, markdown highlighting): deferred until after v1, see [Choose the GUI stack](issues/03-choose-gui-stack.md).
- Phone remote control: ruled out of v1 in [How is a Reading controlled while another app has focus?](issues/09-global-control.md). Keyboard-style pedals and clickers cover the need.
