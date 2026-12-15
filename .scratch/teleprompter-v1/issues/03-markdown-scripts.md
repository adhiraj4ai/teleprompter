# 03: Markdown Scripts

**What to build:** Opening a `.md` Script renders CommonMark plus GFM (headings, emphasis, lists, quotes, code, tables, strikethrough, task lists, links styled but inert, images relative to the file, with alt text as the fallback) in the Prompter window. `[CAPS CUES]` render in an accent colour in both `.md` and `.txt`. Headings start Sections. `.txt` stays plain, with paragraphs split on blank lines.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The parser turns a Script into blocks with inline spans, Cues and Sections. Tests cover each element
- [ ] `.txt` files are never markdown-parsed (test)
- [ ] Cue detection only matches bracketed all-caps text (tests for near-misses)
- [ ] The Prompter renders the blocks with distinct styles
