# 01: Screen-share exclusion APIs (macOS and Windows)

Researched: 2026-12-15. Sources were read between Oct and Dec 2026. Claims we did not confirm against a primary source are marked **[UNVERIFIED]**.

## Conclusion

- **Windows: the promise holds in normal conditions.** Use `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`. It needs Windows 10 version 2004 (build 19041) or later. On older builds the same call acts like `WDA_MONITOR`, which shows a black box in captures instead of hiding the window. DWM leaves the window out of the composed frame that capture reads, so the capture APIs that Zoom, Teams and Chrome/Meet use do not see it. Microsoft says plainly that this is "not a security feature or DRM". It fails open when DWM is not composing (RDP sessions, some VMs). Code injected into our process, or a kernel driver, can remove it.
- **macOS: the promise does NOT hold.** Apple's own docs now describe `NSWindow.SharingType.none` as "a legacy constant that macOS no longer uses" and say "Don't use this value to hide or omit content from being captured." Apple staff (DTS) wrote in July 2025: "At this time there are no public APIs for preventing screen capture." The flag affects only the legacy CGWindow capture path (`CGWindowListCreateImage`). It does not affect ScreenCaptureKit. From macOS 15 (reports point at 15.4+) windows marked `.none` show up in SCK captures. SCK is what QuickTime, macOS screenshots and, we believe, Zoom and Teams use today. Whether Chrome (Google Meet) still captures through a path that respects the flag could not be confirmed.
- **Product implication:** on macOS, "invisible in screen share" cannot be guaranteed with a public API as of Dec 2026. Set the flag anyway (it costs nothing and helps with legacy capturers). Design the UX around it not working:
  - steer users to share a single window or a different display,
  - ship an in-app "test your share" check,
  - do not market hard invisibility on macOS.
- **Rust:** both calls are one line.
  - winit: `Window::set_content_protected` / `WindowAttributes::with_content_protected`.
  - tao/Tauri: `content_protected` / `set_content_protected`.
  - egui/eframe: `ViewportCommand::ContentProtected(bool)`.
  - Raw: `objc2-app-kit` `NSWindow::setSharingType(NSWindowSharingType::None)` and the `windows` crate `SetWindowDisplayAffinity`.

## Details

### Windows: `SetWindowDisplayAffinity`

API (Microsoft Learn, winuser.h):

| Value | Hex | Meaning (verbatim) |
|---|---|---|
| `WDA_NONE` | 0x00 | "Imposes no restrictions on where the window can be displayed." |
| `WDA_MONITOR` | 0x01 | "The window content is displayed only on a monitor. Everywhere else, the window appears with no content." (black) |
| `WDA_EXCLUDEFROMCAPTURE` | 0x11 | "The window is displayed only on a monitor. Everywhere else, the window does not appear at all." Introduced in Windows 10 Version 2004. |

- **OS versions:** the function itself goes back to Windows 7 / Server 2008 R2. `WDA_EXCLUDEFROMCAPTURE` needs Win10 2004 (build 19041). Before that it "will behave as if WDA_MONITOR is applied", so the window shows as a black rectangle and the API gives no error. To get the "invisible" behavior, require a minimum Windows build or check it at runtime.
- **Constraints (Learn):**
  - `hWnd` must be a **top-level** window owned by the **calling process**. The call returns FALSE for non-top-level windows.
  - It "works only when the Desktop Window Manager (DWM) is composing the desktop."
  - Microsoft states there is no guarantee of strict protection: it is not DRM.
- **Which capture paths it hides from:**
  - Microsoft's 2019 Windows Developer blog says that with `WDA_EXCLUDEFROMCAPTURE` "the window will be removed from capture entirely". The same post covers Windows.Graphics.Capture (WGC), so the flag was designed alongside WGC.
  - IOActive (Sept 2026) lists PrtSc, Snipping Tool, Zoom/Teams/Meet screen share, OBS (desktop duplication) and Recall snapshots as all excluded.
  - Exclusion happens in DWM composition. That means GDI BitBlt of the desktop, DXGI Desktop Duplication and WGC all read an already-filtered frame. Microsoft has not published a per-API statement **[partially UNVERIFIED]**.
  - Chrome on Windows (Meet) uses WGC or DXGI duplication. Zoom and Teams use similar OS paths **[UNVERIFIED which exactly; the flag should cover all of them]**.
- **Known failures and bypasses:**
  - RDP and other contexts where DWM is off, plus some VMs without GPU acceleration: the window renders normally and the protection fails open (IOActive).
  - Another process cannot clear the flag (`ERROR_ACCESS_DENIED`, even when elevated). But `CreateRemoteThread` into the owning process can clear it silently. This was demonstrated against Signal Desktop, which uses Electron `setContentProtection` → `WDA_EXCLUDEFROMCAPTURE` (IOActive, Aug 2026).
  - A kernel driver (DWMShield PoC) can call the undocumented `GreProtectSpriteContent` routine directly.
  - IOActive says "some DXGI or direct-GPU capture paths may still capture flagged windows on certain GPU and driver combinations" **[UNVERIFIED; no specific combo named]**.
  - `PrintWindow` reportedly ignores the flag. Behavior over RDP is unpredictable. Setting the flag before the window is shown is advised. All three come from a vendor blog (JobPath/Product Hunt), not Microsoft **[UNVERIFIED]**.
  - Phone camera pointed at the screen (obviously).
- **For a teleprompter:** these failure modes come from an adversary or a remote session, not from a normal Zoom, Meet or Teams share. Remind users that Remote Desktop and VMs break it.

### macOS: `NSWindow.sharingType`

- **API:** `NSWindow.sharingType` with values `.none`, `.readOnly`, `.readWrite`. It has been available since macOS 10.5. The CoreGraphics equivalent is `kCGWindowSharingState` = `kCGWindowSharingNone` (0).
- **Apple's current docs (`NSWindow.SharingType.none`):** "A legacy constant that macOS no longer uses." Discussion: "`NSWindowSharingNone` can cause content to not be available in certain sharing situations. Don't use this value to hide or omit content from being captured. Instead, use FairPlay Streaming (FPS)." FairPlay only applies to protected video playback, so it does not help a text teleprompter.
- **Apple DTS, forum thread 760234 (July 2024, Kevin Elliott):**
  - `kCGWindowSharingState`/`NSWindowSharingNone` "only changes how window content is handled at the CGWindow level". `CGWindowListCreateImage` composites black or fails.
  - Screen recording and remote control apps "operate below the window level, so kCGWindowSharingState has no effect on them". He calls this deliberate.
  - "I don't know of any (good) way that an app can prevent its content from being captured." The only exceptions are DVD Player and HLS/FairPlay playback, through private mechanisms.
- **Apple DTS, forum thread 792152 (July 2025):** the question was "On macOS 15.4+, NSWindow with kCGWindowSharingStateSharingNone still captured by ScreenCaptureKit". The answer: "At this time there are no public APIs for preventing screen capture." DTS suggested filing a Feedback request.
- **Forum thread 859592 (2026, macOS 26.3.1):** a developer again reports that `.none` no longer excludes windows from SCK on macOS 15 and later. No Apple reply was seen.
- **Forum thread 808016:** SCK sample apps *initially* omit a `NSWindowSharingNone` app, which then appears after the filter is changed. QuickTime (SCK) captures it right away. Apple DTS asked for a bug report (FB21115847). In short, SCK's handling is inconsistent, and the overall direction is to ignore the flag.
- **What this means on 14 vs 15+:**
  - On macOS 14 (Sonoma), `CGWindowListCreateImage` was deprecated in favor of SCK (SCScreenshotManager).
  - From macOS 15, SCK captures `.none` windows per the reports above. The exact cutover version (15.0 vs 15.4) is **[UNVERIFIED]**.
  - On macOS 26 (current) the flag still does not hide windows from SCK (thread 859592).
  - Behavior on macOS 14 against SCK is **[UNVERIFIED]**.
- **Which path each conferencing app uses (macOS):**
  - **Zoom (desktop) and Microsoft Teams (new):** a vendor blog (JobPath, early 2026) reports that both, plus QuickTime and system screenshots, *capture* the `.none` window on macOS 15. No first-party release note was found confirming that Zoom or Teams use SCK **[UNVERIFIED that the mechanism is SCK; the observed failure comes from a secondary source]**.
  - **Google Meet in Chrome:**
    - Chromium has a ScreenCaptureKit capture device (`content/browser/media/capture/screen_capture_kit_device_mac.mm`, macOS 13.2+). It passes `excludingWindows:@[]` and uses `initWithDesktopIndependentWindow:` for window capture.
    - WebRTC added an SCK screen capturer in June 2024 ("not yet enabled" at the time).
    - Chromium's `kUseSCContentSharingPicker` reportedly uses the system picker only on macOS 26.4+ **[UNVERIFIED decoding of source]**.
    - The JobPath blog claims Chrome getDisplayMedia still used CoreGraphics in early 2026, so Meet-in-Chrome would respect the flag **[UNVERIFIED; fragile; assume Chrome is moving to SCK]**.
  - **Safari:** SCK only, so the flag does not hide the window **[secondary source]**.
- **Workarounds (none hide the window from SCK):**
  1. Keep setting `.none`. It still hides the window from legacy CG capturers and costs nothing.
  2. UX: tell users to share a **single window** (the teleprompter is then not part of the share) or a **different display**. Many conferencing apps also offer "share portion of screen" or app-only sharing.
  3. A "share test" button: capture with SCK ourselves (needs Screen Recording permission) and show the user what a viewer would see. **[design idea, not tested]**
  4. Positioning on a non-shared display, or a separate device such as an iPad or phone as the display.
  5. There is no public API to make our window opt out of other apps' SCK streams. `SCContentFilter` exclusions are chosen by the *capturing* app, not the captured app.

### Rust

**Raw macOS (objc2 + objc2-app-kit):** this is the pattern tao uses (docs.rs, tao 0.35.0, `platform_impl/macos/window.rs`):

```rust
unsafe {
    ns_window.setSharingType(if enabled {
        NSWindowSharingType::None
    } else {
        NSWindowSharingType::ReadOnly
    });
}
```

You need the `NSWindow` (and `NSResponder`) cargo features of `objc2-app-kit` (0.3.x). Whether `setSharingType` is `unsafe` in the latest objc2-app-kit, and its exact feature gate, are **[UNVERIFIED]** (docs page truncated). Call it on the main thread.

**Raw Windows (`windows` crate):**

```rust
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};
unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)?; }
```

`WINDOW_DISPLAY_AFFINITY(pub u32)` lives in `windows::Win32::UI::WindowsAndMessaging` (windows 0.62.2). It needs the `Win32_UI_WindowsAndMessaging` cargo feature (standard naming; **[exact Result-vs-BOOL return type in 0.62 UNVERIFIED]**). Pass the top-level HWND, which you can get from `raw-window-handle` `Win32WindowHandle.hwnd`.

**winit (0.30.x):** `WindowAttributes::with_content_protected(bool)` and `Window::set_content_protected(bool)`. Docs: "Prevents the window contents from being captured by other apps." macOS note: "`NSWindowSharingNone` is used but doesn't completely prevent all apps from reading the window content, for instance, QuickTime." Unsupported or ignored on iOS, Android, X11, Wayland, Web and Orbital. (The docs' macOS line reads "if `false`", which appears to be a doc typo for `true`.) On Windows it maps to `SetWindowDisplayAffinity` **[mapping to WDA_EXCLUDEFROMCAPTURE vs WDA_MONITOR not verified in winit source]**.

**Tauri v2 (2.13) / tao:** `WebviewWindowBuilder::content_protected(bool)`, `Window::set_content_protected(bool)`, the JS `setContentProtected`, and the config key `contentProtected`. Added via tauri-apps/tauri#5132 (closed Dec 13, 2022), upstream in tao. tao on macOS uses `setSharingType(None)`, so it has the same SCK caveat.

**egui / eframe (0.34):** `ViewportCommand::ContentProtected(bool)` (sent with `ctx.send_viewport_cmd`). `ViewportBuilder` in 0.34.3 has no `with_content_protected` field, so send the command after the window is created. It forwards to winit.

**Electron, for reference:** `BrowserWindow.setContentProtection(true)` maps to `WDA_EXCLUDEFROMCAPTURE` on Windows (electron PR #24274) and to `NSWindowSharingNone` on macOS.

## Sources

Primary (Apple / Microsoft):
- Microsoft Learn, SetWindowDisplayAffinity: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity
- Windows Developer Blog, "New ways to do screen capture" (2019-09-16): https://blogs.windows.com/windowsdeveloper/2019/09/16/new-ways-to-do-screen-capture/
- Microsoft Q&A, ScreenCapture shows content in Discord (2022): https://learn.microsoft.com/answers/questions/1076070/critical-bug-screencapture-shows-content-in-discor.html
- Apple, NSWindow.SharingType: https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum
- Apple, NSWindow.SharingType.none: https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none
- Apple Developer Forums 760234 "App content protection failure" (Jul 2024, DTS): https://developer.apple.com/forums/thread/760234
- Apple Developer Forums 792152 "On macOS 15.4+, NSWindow with kCGWindowSharingStateSharingNone still captured by ScreenCaptureKit" (Jul 2025, DTS): https://developer.apple.com/forums/thread/792152
- Apple Developer Forums 808016 "ScreenCaptureKit sample initially omits application with NSWindowSharingNone": https://developer.apple.com/forums/thread/808016
- Apple Developer Forums 859592 "Detecting or restricting ScreenCaptureKit capture" (2026, macOS 26.3.1): https://developer.apple.com/forums/thread/859592

Source code / crates:
- Chromium screen_capture_kit_device_mac.mm: https://chromium.googlesource.com/chromium/src/+/e22d865c269ec9c30b51f52fb2d974890b0147e3/content/browser/media/capture/screen_capture_kit_device_mac.mm
- Chromium media_switches.cc (kUseSCContentSharingPicker): https://chromium.googlesource.com/chromium/src/+/main/media/base/media_switches.cc
- WebRTC SCK screen capturer commit (Jun 2024): https://webrtc.googlesource.com/src/+/d4a6c3f76fc3b187115d1cd65f4d1fffd7bebb7c
- WebRTC "Disable CGDisplayStreamCreate on Sonoma" (Jan 2024): https://webrtc.googlesource.com/src/+/fb99c6ebb57754e4b764a63dfae7f62ec272ba6b
- winit window.rs (set_content_protected docs): https://docs.rs/winit/latest/x86_64-apple-darwin/src/winit/window.rs.html
- tao macOS window.rs: https://docs.rs/crate/tao/0.35.0/source/src/platform_impl/macos/window.rs
- Tauri WebviewWindowBuilder: https://docs.rs/tauri/2/tauri/webview/struct.WebviewWindowBuilder.html
- Tauri content protection issue/PR #5132: https://www.github.com/tauri-apps/tauri/pull/5132
- egui viewport.rs (ViewportCommand::ContentProtected): https://docs.rs/egui/0.34.3/src/egui/viewport.rs.html
- objc2-app-kit NSWindow: https://docs.rs/objc2-app-kit/0.3.1/objc2_app_kit/struct.NSWindow.html
- windows crate WINDOW_DISPLAY_AFFINITY: https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/WindowsAndMessaging/struct.WINDOW_DISPLAY_AFFINITY.html
- Electron "support exclude from capture on Windows" (#24274): https://ayakael.net/mirrors/electron/commit/bf68405a2f2a1be6218076186118b16b74a687b5

Secondary (lower trust, used only where marked):
- IOActive, "The DRM flag that isn't DRM" (Sep 2026): https://www.ioactive.com/the-drm-flag-that-isnt-drm/
- IOActive, Signal Windows Desktop content-protection bypass (Aug 2026): https://www.ioactive.com/signal-windows-desktop-contentprotection-bypass
- DWMShield PoC: https://github.com/ahossu/DWMShield
- JobPath / Product Hunt, "How apps hide windows from screen capture and what broke in macOS 15" (vendor blog, early 2026): https://www.producthunt.com/p/jobpath/how-apps-hide-windows-from-screen-capture-and-what-broke-in-macos-15
- Nonstrict, "A look at ScreenCaptureKit on macOS Sonoma": https://nonstrict.eu/blog/2023/a-look-at-screencapturekit-on-macos-sonoma/
- Meziantou, "Exclude your Windows app from screen capture and Recall" (Jun 2025): https://www.meziantou.net/how-to-exclude-your-windows-app-from-screen-capture-and-recall.htm
