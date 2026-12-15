# 06: Prompter window look

**What to build:** The Prompter window is a frameless top strip that opens top-centre under the webcam. It has a drag handle and position presets (top-centre, top-left, top-right, centre, bottom-centre). Transparency fades only the background. Text and background colours are picked by the presenter. Font size runs from 16 to 120 pt (slider plus Cmd/Ctrl + / − / 0). Always-on-top (on by default), mirror and click-through can each be toggled.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Preset position maths is a pure function of the monitor size and window size (tests)
- [ ] Font size clamps to 16 to 120, and the zoom shortcuts are tested
- [ ] Background alpha is applied to the background only, while text alpha stays at 255 (test on the style helper)
- [ ] Toggles send the matching viewport commands
