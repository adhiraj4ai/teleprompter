# 04: Edit and save

**What to build:** Edits in the editor window appear immediately in the Prompter window without losing the reading position. The presenter can Save (back to the original file), Save As, or start a new Script (defaults to `.md`). They are warned before closing or opening with unsaved changes, and can drag a file onto either window to open it. UTF-8 (with or without BOM) and UTF-16 with BOM load. Other bytes show an error with "open anyway (lossy)".

**Blocked by:** 02

**Status:** ready-for-agent

- [ ] Decoding tests cover the UTF-8 BOM, UTF-16 LE/BE BOM, invalid UTF-8 → error, and lossy fallback
- [ ] Saving round-trips text and preserves the original's encoding choice (UTF-8)
- [ ] Re-parsing after an edit keeps the scroll offset (test on the reading model)
- [ ] Dirty-state tracking is tested. The close/open guard shows a prompt
