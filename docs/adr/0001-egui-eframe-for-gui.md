# egui/eframe for the GUI, not Tauri

Status: accepted (provisional on the macOS real-call test)

v1 uses egui/eframe for both windows, so the whole app stays in Rust. Tauri v2 had the better script editor and markdown options, but the presenter asked for an all-Rust app, scripts are short prose that only need a plain editor, and egui's GPU rendering suits smooth scrolling. If the macOS test shows scrolling stutter, we switch to Tauri v2. Its window API (including content protection) is the closest match.
