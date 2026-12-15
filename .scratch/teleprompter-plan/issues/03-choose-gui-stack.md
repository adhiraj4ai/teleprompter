# Choose the GUI stack

Type: grilling
Status: resolved
Blocked by: 01, 02

## Question

Given the research on Screen-share exclusion and the Rust GUI options, which stack does v1 use, and why?

## Answer

Use **egui/eframe** (0.38), all in Rust. A web front end does not count as "built in Rust" here.

- The script editor is a plain multi-line text box with undo/redo and copy/paste. Find and replace and markdown highlighting are deferred.
- Editing and prompting use two separate windows: an editor window and the Prompter window. Both set Screen-share exclusion (`ViewportCommand::ContentProtected`).
- The choice is provisional. The macOS real-call test builds with egui and also checks smooth scrolling at 60 Hz and 120 Hz. If scrolling stutters, fall back to Tauri v2.

ADR: [0001-egui-eframe-for-gui](../../../docs/adr/0001-egui-eframe-for-gui.md)
