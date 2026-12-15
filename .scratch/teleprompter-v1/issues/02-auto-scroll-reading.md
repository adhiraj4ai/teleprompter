# 02: Auto-scroll a Reading

**What to build:** The presenter presses play (button or Space in the Prompter window). A 3-2-1 Countdown runs, then the Script scrolls past the Reading line at the chosen Scroll speed level (1 to 20, default 5, scaled by font size, easing over about 250 ms). Scrolling stops when the last line reaches the Reading line, and pause/resume works without re-running the Countdown.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The Reading state machine (Idle → Countdown → Playing ⇄ Paused → Finished) is a pure module, tested first
- [ ] Speed level to px/s is scaled by font size, and easing is tested
- [ ] Countdown can be switched off. Resume skips it
- [ ] Faster/slower controls change the level by ±1, clamped to 1 to 20
- [ ] The Prompter window draws the Reading line and a visible play/pause button
