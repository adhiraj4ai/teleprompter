# Exclusion spike (throwaway)

Checks two things on macOS before the teleprompter build starts:

1. Do egui/eframe windows with screen-share exclusion stay out of Zoom, Google Meet (Chrome) and Teams shares?
2. Is slow scrolling smooth on a 60 Hz display and on a 120 Hz ProMotion display?

## Run

Needs Rust (https://rustup.rs). From this folder:

    cargo run --release

Two windows open: **Spike: Script editor** (controls and the Script) and **Spike: Prompter** (the scrolling text). In the Prompter window: Space pauses, Up and Down change the speed.

The editor window shows median fps, the worst frame time and a hitch count (frames over 1.5× the median), so smoothness is measured as well as judged by eye.
