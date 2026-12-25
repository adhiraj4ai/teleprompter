# Teleprompter

A desktop teleprompter that a presenter reads from during a call while staying invisible to everyone watching the shared screen.

## Language

**Script**:
The text the presenter reads, imported from a `.txt` or `.md` file and editable in the app.
_Avoid_: document, notes, file

**Prompter window**:
The always-on-top window that shows the Script scrolling past for the presenter to read.
_Avoid_: overlay, viewer, reader

**Screen-share exclusion**:
The property that the Prompter window is absent from screen sharing and recording, while still visible to the presenter.
_Avoid_: stealth mode, hidden mode, invisibility

**Transparency**:
How much of the screen behind the Prompter window shows through it.
_Avoid_: opacity (except in code), see-through

**Scroll speed**:
How fast the Script moves through the Prompter window during a Reading, expressed as a level from 1 to 20.
_Avoid_: rate, pace

**Reading line**:
The marked line in the Prompter window where the presenter's eyes rest. The text being spoken sits on it.
_Avoid_: cursor, marker, focus line

**Voice follow**:
Scrolling the Script by recognising what the presenter reads aloud, so the spoken line stays on the Reading line, instead of scrolling at the Scroll speed.
_Avoid_: voice scroll, speech sync, auto-follow

**Presentation mode**:
The stripped-back view for presenting: the Script and the Reading line, a slim control strip, and the topics list, which the window grows to the left to hold when the pointer touches the left edge, so it never covers the Script that fades during a Reading and a hairline of progress. Tips wait until it ends; problems still show.
_Avoid_: full screen, kiosk mode

**Countdown**:
The short pause, shown as 3-2-1, between starting a Reading and the Script beginning to scroll.
_Avoid_: delay, timer

**Reading**:
One pass of the presenter reading a Script in the Prompter window, from start to pause or stop.
_Avoid_: session, run, presentation

**Cue**:
A bracketed all-caps instruction in a Script, such as `[PAUSE]`, shown to the presenter but not spoken.
_Avoid_: marker, tag, direction

**Section**:
The part of a Script that starts at a heading. Sections are the jump points during a Reading.
_Avoid_: chapter, block
