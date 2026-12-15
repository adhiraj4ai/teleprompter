# How should the Prompter window look and behave?

Type: prototype
Status: resolved
Blocked by: 03

## Question

Should Transparency fade the whole window (text included) or only the background while text stays solid? Is the window always on top, click-through during a Reading, frameless, resizable? Is there a reading line or highlight? Mirror mode? Make a rough prototype to react to.

## Comments

Prototype (throwaway, three variants): https://claude.ai/artifact/LMiLWmAjQqonNFoKzcevgj
Source: [prototypes/prompter-window-prototype.html](../../../prototypes/prompter-window-prototype.html)

- A · Top strip: frameless band under the webcam, background-only transparency, reading line.
- B · Floating card: draggable and resizable, whole-window fade, controls on hover.
- C · Focus lens: full-width band, current paragraph highlighted, steps one paragraph at a time.

Jugal approved variant A ("Looks perfect") and asked for three additions.

## Answer

**Variant A, top strip.**

- A frameless band that opens docked just under the webcam at the top of the screen. It can be moved and resized with a drag handle.
- Transparency fades only the background. The text always stays fully opaque.
- A reading line, marked with an arrow, sits about 40% of the way down the window.
- **Always-on-top is a user setting**, on by default.
- **Text colour and background colour are user-chosen** (colour pickers). Transparency applies to the chosen background colour.
- **Mouse-wheel / trackpad scrolling** moves the Script manually, whether the Reading is playing or paused. A wheel scroll during playback pauses auto-scroll (decided in the Scroll speed ticket).
- Click-through is optional. While it is on, the window can't take the mouse wheel or clicks, so a hotkey is needed to switch it back off. See the fog item about controlling a Reading while another app has focus.
- Mirror mode is kept as an option (off by default).
- **Positioning (added by Jugal)**: the presenter decides where the Prompter window sits. They can drag it by its handle, or pick a preset: top-centre under the webcam (the default), top-left, top-right, centre, or bottom-centre. Which display it opens on stays in the Multi-monitor fog.
- **Mouse actions are configurable (added by Jugal)**. Settings decide what the mouse does over the Prompter window:
  - Wheel: *pause and scroll* (default, from the Scroll speed ticket), *scroll and keep playing*, or *change Scroll speed*.
  - Single click: *play/pause* (default) or *nothing*.
  - Double click: *nothing* (default) or *jump to next Section*.

Prototype: https://claude.ai/artifact/LMiLWmAjQqonNFoKzcevgj
