# What is a Script, and how is it edited?

Type: grilling
Status: resolved
Blocked by: none

## Question

Which markdown elements render in the Prompter window (headings, bold, italics, lists, cue markers such as `[PAUSE]`)? Is the editor plain text or rendered? Can the Script be edited during a Reading? Does saving write back to the original `.txt`/`.md` file or to an app copy? Which encodings are accepted?

## Answer

- **Markdown is parsed fully**, as CommonMark plus the GitHub extensions (tables, strikethrough, task lists, autolinks), and rendered as formatted output in the Prompter window. That covers headings, emphasis, lists, block quotes, links (styled, not clickable during a Reading), code blocks, tables and images. Images load from paths relative to the Script file, and a missing image shows as its alt text. Jugal asked for this, replacing the original suggestion of a limited subset.
- **Cue markers**: any `[TEXT IN CAPS]` renders in an accent colour as a non-spoken cue. **Headings are jump points**, so you can skip to the next or previous section.
- **`.txt` files** are treated as plain text with no markdown parsing. Blank lines separate paragraphs, and cue markers still work.
- **Editing during a Reading**: allowed. Changes show in the Prompter window right away and keep the current position.
- **Saving**: Save writes back to the original file and Save As writes to a new file. A new Script defaults to `.md`. The app warns about unsaved changes before closing.
- **Opening**: File > Open, drag-and-drop onto either window, and a recent-Scripts list (its storage is left to the Persistence fog).
- **Encodings**: UTF-8 (with or without BOM) and UTF-16 with BOM. Anything else shows a clear error with an "open anyway" option that replaces unreadable characters.
- **Font size** (Prompter window): user-controlled with a slider and Cmd/Ctrl + / − / 0, from 16 to 120 pt, default 40 pt. Scroll speed stays scaled to font size, so the reading pace doesn't change. The app remembers one global last-used size.

Q2 to Q7 were accepted as suggested. Q1 was changed and font size was added, both by Jugal.
