# Which OS mechanisms exclude a window from screen sharing, and which calls honor them?

Type: research
Status: resolved
Blocked by: none

## Question

For macOS and Windows, what is the API that excludes a window from capture (macOS `NSWindow.sharingType = .none`, Windows `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`), what OS versions does it need, and does it hold against the capture paths Zoom, Google Meet in Chrome and Microsoft Teams actually use (including ScreenCaptureKit on macOS 14/15+ and Windows Graphics Capture)? Note known failures and workarounds, and how to call each API from Rust.

## Answer

Windows: `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` hides the window from capture on Windows 10 2004+ (older builds fall back to a black box). Microsoft says this covers Windows Graphics Capture too. Zoom, Teams and Meet behaviour is reported by a third party but not confirmed by the vendors. It leaks over Remote Desktop and in some VMs.

macOS: `NSWindow.sharingType = .none` is now a legacy flag. ScreenCaptureKit ignores it from macOS 15 (around 15.4+), and Apple says there is no public API to block capture. Zoom and Teams likely capture the window. Meet in Chrome may still use the old path, but that is unverified and fragile.

Rust: winit, Tauri and egui all expose a `content_protected` setting. The raw calls are one line each through `objc2-app-kit` or the `windows` crate.

Implication: the core promise holds on Windows and is doubtful on macOS. Set the flag anyway, and design for it failing.

Detail: [research/01-screen-share-exclusion-apis.md](../../../research/01-screen-share-exclusion-apis.md)
