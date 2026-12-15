# 10: Share-safety on macOS

**What to build:** On macOS the app says the windows are "hidden where macOS allows". On first launch it shows a tip (also under Help): share a window or app, not the entire screen, or keep the Prompter on an unshared display. When exclusion is known not to work (Windows build earlier than 19041), the Prompter shows a "May be visible in shares" badge. On macOS, an opt-in "Test my share" button takes a ScreenCaptureKit screenshot and reports whether the Prompter window appears.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] Exclusion capability from the OS version is a pure function (tests per platform and build)
- [ ] The first-launch tip shows once and is remembered
- [ ] The "Test my share" result handling is tested behind a trait. The real capture lives only in the macOS module
