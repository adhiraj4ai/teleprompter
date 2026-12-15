# How is a Reading controlled while another app has focus?

Type: grilling
Status: resolved
Blocked by: none

## Question

During a call the meeting app has focus, not the Prompter window. Which actions get system-wide hotkeys (play/pause, faster/slower, back/forward a paragraph, toggle click-through, show/hide the Prompter window), and what are the default bindings that avoid clashing with Zoom, Meet and Teams? Can users rebind them? Are other input devices in v1 (foot pedal acting as a keyboard, phone remote), or out of scope? Note any OS permission this needs (for example macOS Accessibility or Input Monitoring).

## Answer

- **Space** plays and pauses when the Prompter window has focus. It is never registered globally, because that would break typing in other apps.
- **System-wide hotkeys**, with modifier ⌃⌥ on macOS and Ctrl+Alt on Windows:

  | Action | Key |
  |---|---|
  | Play/pause | Space |
  | Faster / slower | ↑ / ↓ |
  | Back / forward a paragraph | ← / → |
  | Previous / next Section | Page Up / Page Down |
  | Click-through on/off | C |
  | Show/hide Prompter window | H |

  Known clash: macOS VoiceOver uses ⌃⌥, but only while VoiceOver is on.
- **Rebindable** in settings, with a warning when a combination is already taken. Registration failures surface as a visible error, not a silent no-op.
- **Other inputs**: foot pedals and presentation clickers that act as a keyboard work through rebinding. A phone remote is out of scope for v1.
- **Permissions (verified in source, `global-hotkey` 0.11.0)**: on macOS, ordinary key combinations are registered with Carbon `RegisterEventHotKey`, which needs no Accessibility or Input Monitoring permission. The crate uses a `CGEventTap`, which does need permission, only for **media keys**. So v1 allows media keys as bindings only with a prompt that explains why, shown when the presenter first binds one, never at launch. Windows needs no permission (`RegisterHotKey`).
