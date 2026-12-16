# 09: Global hotkeys

**What to build:** With another app focused, the presenter controls the Reading with ⌃⌥ (macOS) or Ctrl+Alt (Windows) plus Space, ↑/↓, ←/→, PgUp/PgDn, C and H. Bindings can be changed in settings, and conflicts are warned about. A failed registration shows a visible error. Space alone is never global. Binding a media key on macOS explains that it needs a permission.

**Blocked by:** 05, 06, 07

**Status:** done

- [x] Default binding table and conflict detection are pure and tested
- [x] A hotkey service trait with a `global-hotkey` adapter. Registration errors become notices
- [x] Bindings persist
