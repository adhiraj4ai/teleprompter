# Verify Screen-share exclusion on a real call on macOS

Type: task
Status: claimed
Blocked by: 01, 03

## Question

Build a throwaway egui/eframe app (see Choose the GUI stack): a Prompter window scrolling a long Script, plus an editor window, both with Screen-share exclusion set and check it on Jugal's Mac in Zoom, Google Meet (Chrome) and Teams, sharing the whole screen and a single window. Also judge scroll smoothness at slow speeds on a 60 Hz display and a 120 Hz ProMotion display. Record what was visible to the other side, with macOS and app versions. The answer decides whether the core promise is feasible as planned and whether egui stays (otherwise fall back to Tauri v2).

## Checklist (for Jugal)

Spike code: [spike-exclusion/](../../../spike-exclusion/README.md) (also `spike-exclusion.zip`). It compiles cleanly with clippy on Linux but has not yet run on macOS.

1. Unzip, then `cargo run --release` in the folder. Note your macOS version.
2. Start a call with a second device or person as the viewer, or record a meeting and watch the recording.
3. For each of Zoom, Google Meet in Chrome and Teams:
   a. Share the **entire screen**. Can the viewer see the Prompter window or the editor window?
   b. Share **one other window** (e.g. a browser) with the Prompter on top of it. Can the viewer see the Prompter?
   c. Untick "Screen-share exclusion" and repeat (a). The windows should now appear. This confirms the test is valid.
4. Smoothness: at speeds of 10, 30 and 60 px/s, does the text glide or step/judder? Note the fps, worst frame and hitch count shown in the editor window, on the built-in display (120 Hz if ProMotion) and on an external 60 Hz display if you have one.
5. Note anything odd: black box instead of hidden, flicker, transparency not working.

## Results

| App (version) | Entire screen: hidden? | Single window: hidden? | Exclusion off: visible? |
|---|---|---|---|
| Zoom | | | |
| Meet in Chrome | | | |
| Teams | | | |

Smoothness:
