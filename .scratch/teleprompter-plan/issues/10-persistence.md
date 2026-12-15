# What does the app remember between launches, and where?

Type: grilling
Status: resolved
Blocked by: none

## Question

Settled so far: one global last-used Scroll speed and font size, plus a recent-Scripts list. What else persists (window position and size, colours, Transparency, always-on-top, click-through, mirror, Countdown on/off, last position in each Script)? Is any of it per Script rather than global? Where is it stored (an OS-standard config directory, file format), and what happens if it is missing or corrupt?

## Answer

- **Remembered globally**: Prompter window position and size, text and background colours, Transparency, always-on-top, mirror, Countdown on/off, font size, Scroll speed, mouse actions, hotkeys, and the 10 most recent Scripts. **Click-through always starts off**, so the app can never launch as a window you can't click.
- **Per Script**: only the last position, stored as a Section and offset. When you reopen a Script, the app offers "Resume from Section X?".
- **Storage**: `settings.toml` (human-editable) and `state.json` (recent Scripts and per-Script positions, keyed by absolute path) in the OS config directory: `~/Library/Application Support/Teleprompter` on macOS, `%APPDATA%\Teleprompter` on Windows.
- **Missing or corrupt files**: a missing file means defaults are used silently. A corrupt file is renamed to `*.bad`, defaults are used, and a one-line notice is shown. Load never crashes the app.
- **Off-screen restore**: if the saved position is not on any connected display, the window moves to the default top-centre preset on the main display.
