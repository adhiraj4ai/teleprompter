# What does the app promise on macOS when capture exclusion fails?

Type: grilling
Status: open
Blocked by: 04

## Question

ScreenCaptureKit (macOS 15+) ignores the window-sharing flag, and there is no public API to block capture. Given the results of the real-call check on your Mac, what does v1 do on macOS? For example: rely on sharing a single window, put the Prompter window on a second display, add an in-app "test your share" check, warn the user, or drop the promise on macOS and lead with Windows.
