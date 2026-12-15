# What does the app promise on macOS when capture exclusion fails?

Type: grilling
Status: resolved
Blocked by: none (Jugal chose to plan this before the macOS call test; the test confirms or adjusts it)

## Question

ScreenCaptureKit (macOS 15+) ignores the window-sharing flag, and there is no public API to block capture. Given the results of the real-call check on your Mac, what does v1 do on macOS? For example: rely on sharing a single window, put the Prompter window on a second display, add an in-app "test your share" check, warn the user, or drop the promise on macOS and lead with Windows.

## Answer

- **Promise**: on macOS the app *requests* Screen-share exclusion and calls it "hidden where macOS allows". It never claims invisibility. On Windows 10 2004+ the exclusion is a real promise.
- **Safe-setup tip**: shown on first launch on macOS, and kept under Help: "Share a window or app, not your entire screen, or keep the prompter on a display you don't share."
- **"Test my share"**: an opt-in settings button. It takes a ScreenCaptureKit screenshot and reports whether the Prompter window appears in it. It asks for Screen Recording permission only when clicked, and is labelled as a good signal but not proof. Drop it from v1 if the macOS call test shows exclusion holds everywhere.
- **Platform order**: macOS first, then Windows.
- **Known-unsupported badge**: when exclusion can't work (an unsupported OS version, or Windows earlier than 2004, detected by build number), the Prompter window shows a small "May be visible in shares" badge.

The macOS call test may tighten or relax this. It does not block the spec.
