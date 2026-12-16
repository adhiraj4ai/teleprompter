# 10: Share-safety on macOS

**What to build:** On macOS the app says the windows are "hidden where macOS allows". On first launch it shows a tip (also under Help): share a window or app, not the entire screen, or keep the Prompter on an unshared display. When exclusion is known not to work (Windows build earlier than 19041), the Prompter shows a "May be visible in shares" badge. On macOS, an opt-in "Test my share" button takes a ScreenCaptureKit screenshot and reports whether the Prompter window appears.

**Blocked by:** 07

**Status:** done

- [x] Exclusion capability from the OS version is a pure function (tests per platform and build)
- [x] The first-launch tip shows once and is remembered
- [x] The "Test my share" result handling is tested behind a trait. The real capture lives only in the macOS module

**Implementation note:** "Test my share" asks ScreenCaptureKit for the list of windows it
can capture and checks whether the Prompter is on it, rather than comparing screenshot
pixels. A listed window is one an entire-screen share can show. It still asks for Screen
Recording permission only when clicked, and still reads as a signal, not proof.
