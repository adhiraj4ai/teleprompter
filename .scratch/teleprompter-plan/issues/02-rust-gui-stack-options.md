# Which Rust GUI stacks can host the Prompter window?

Type: research
Status: resolved
Blocked by: none

## Question

Compare Rust GUI options (Tauri v2, egui/eframe, Slint, iced, plain winit plus a renderer) on: access to the native window handle (to set Screen-share exclusion), per-window Transparency with readable text, always-on-top, click-through, smooth 60fps scrolling, a usable multi-line text editor for the Script, markdown rendering, macOS and Windows maturity, and bundle size.

## Answer

All five stacks give access to the native window handle. Tauri, egui/eframe and winit have a built-in content-protection (capture exclusion) setting. All five support transparency, always-on-top and click-through. Text stays readable when only the background is made translucent.

Lead candidate: egui/eframe 0.38. It has GPU rendering, a small binary, `egui_commonmark` for markdown and all the window flags built in. Its weak spot is the text editor.

Runner-up: Tauri 2.13. It has the best editor and markdown (any web editor), but it brings in a web stack and scrolls in the system webview.

Slint 1.19 is viable. iced 0.14 changes its API often. Scrolling at 60 fps was not benchmarked.

Detail: [research/02-rust-gui-stack-options.md](../../../research/02-rust-gui-stack-options.md)
