# Verify Screen-share exclusion on a real call on Windows

Type: task
Status: claimed
Blocked by: none

## Question

Run the same spike as the macOS check ([spike-exclusion](../../../spike-exclusion/README.md)) on Windows 10 2004+ or Windows 11, and repeat the checklist from [Verify Screen-share exclusion on a real call on macOS](04-verify-exclusion-on-mac.md) in Zoom, Meet (Chrome) and Teams. Needs access to a Windows machine.

## Checklist (for Jugal)

1. On Windows 10 version 2004 or later, or Windows 11 (`winver` shows the build, which must be 19041 or higher), install Rust from https://rustup.rs. Accept the Visual Studio C++ build tools when it offers them.
2. Unzip `spike-exclusion.zip` and run `cargo run --release` in the folder.
3. Repeat steps 2 to 5 of the macOS checklist in [Verify Screen-share exclusion on a real call on macOS](04-verify-exclusion-on-mac.md) for Zoom, Meet in Chrome and Teams: entire screen, single window, then exclusion off as the control.
4. Also note whether a black box appears where the window should be hidden. A black box means the build is older than 2004.

## Results

| App (version) | Entire screen: hidden? | Single window: hidden? | Exclusion off: visible? |
|---|---|---|---|
| Zoom | | | |
| Meet in Chrome | | | |
| Teams | | | |

Windows version/build:
Smoothness:
