# How does Scroll speed work during a Reading?

Type: grilling
Status: resolved
Blocked by: none

## Question

Is Scroll speed set in pixels per second, lines per minute or words per minute? What are the controls (start, pause, faster, slower, jump back a paragraph, jump to a marker), and what are the default speed and the range? Does speed persist per Script? How does manual mouse-wheel scrolling (decided in the Prompter window ticket) interact with auto-scroll: does it pause it, or does it carry on from the new position?

## Answer

- **Unit**: Scroll speed is shown as a level from 1 to 20. Internally the level maps to pixels per second scaled by font size, so changing the font does not change the reading pace.
- **Controls**: play/pause, faster/slower, back one paragraph, forward one paragraph, jump to top. Play/pause is a visible button on the Prompter window and also works with the Space key whenever the Prompter window has focus. Jumping to cue markers depends on the Script format.
- **Default and step**: start at level 5, step ±1 per press, and ease to the new speed over about 250 ms instead of jumping.
- **Mouse wheel during playback** (the default; other wheel actions can be set in the Prompter window settings): it **pauses** auto-scroll and moves the position. Auto-scroll resumes only when the presenter presses play, with no Countdown on resume. (Jugal changed this from the original suggestion.)
- **Start and end**: a 3-second countdown before scrolling, on by default and can be switched off. Scrolling stops when the last line reaches the reading line. No looping.
- **Persistence**: the app remembers one global last-used speed. Per-Script speed is left to the Persistence fog.
