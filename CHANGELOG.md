# Changelog

Versions are by month: `2026.12.0` is the December 2026 release.

## Unreleased

### Reading
- **Voice follow**: the Script scrolls with your voice. Turn on **Voice** beside the speed
  controls (or Settings › Reading), press Play and read aloud: the line you're reading
  stays on the Reading line, the Script waits when you pause or ad-lib, and it catches up
  when you skip ahead or go back over a line. Jumping or scrolling by hand carries on
  from the new place. Speech is recognised on your computer with a Whisper model file
  you choose once (for example `ggml-base.en.bin`); nothing is sent anywhere.

## 2026.12.1 (December 2026)

### Mac
- The main window has Mac-style red, yellow and green buttons at the top left (quit,
  minimise, full screen), matching the Script and Settings windows.

### Screen sharing
- **Hide from screen sharing** can now be turned off, in Settings › Screen sharing, the
  ☰ menu or View in the menu bar, to show the Prompter to your audience on purpose. It's
  on by default and applies at once. While it's off, a "Visible in shares" badge stays on
  the Prompter.

## 2026.12.0 (December 2026)

The first release.

### Reading
- One window, like a media player: the Script scrolls in the middle, with play controls
  below and a topics list on the left that follows the Reading.
- Adjustable speed, text size, mirroring, transparency and a reading line.
- A talk timer: set a target length to see whether you're ahead or behind, and
  **Fit speed** to finish on time.
- Pauses when you click outside the Prompter, and carries on when you come back (both
  can be turned off in Settings).
- **Under the Camera** (⌥⌘C) places a short strip right below the built-in camera, so
  you look at your audience while reading.
- Presentation clickers work out of the box (Page Down / Up, F5, Esc, B), or set your
  own keys.
- A system interface font, and a choice of reading fonts: Atkinson Hyperlegible,
  San Francisco or New York.

### Writing
- A built-in Script editor that styles Markdown as you type, with a Preview, word count
  and reading time.
- Opens `.txt` and `.md` Scripts, by menu, drag and drop or the recent list.
- Saves by itself 1.5 s after you stop typing; an untitled Script is kept and offered
  back at the next launch.
- Reloads the Script when another app changes its file, keeping your place.

### Screen sharing
- Hidden from screen shares and recordings in Zoom, Teams and Meet, even while on top.
- **Help › Test my share** checks it on your own Mac.

### Mac
- A native menu bar, and pop-up menus drawn the macOS way, left-aligned and sized to fit.
- Global hotkeys, including ⌃⌥F to bring the Prompter back to the front.
- Its own app icon, shown in the Dock and in the Prompter's top-left corner.
- A DMG installer; `scripts/package-macos.sh` builds it from a checkout.
