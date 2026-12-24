# Batch 1: five milestones, delivered together

A milestone is done only when every line in it works and has a test. No zip until all five are done.

| # | Milestone | Done means | Status |
|---|---|---|---|
| 1 | Files operations | move; multi-select (Ctrl, Shift); copy/move/recycle with progress and cancel; tabs | Written |
| 2 | Files content | zip create and extract; text and image preview; properties | Written |
| 3 | Monitoring | total CPU, RAM, disk and network rates, GPU where Windows reports it; history graphs | Written |
| 4 | Calculator | expression input, precedence, percent, history, keyboard | Written |
| 5 | Notepad | multi-line editing, open/save, encodings, find and replace, undo, unsaved-change prompt | Written |

"Written" means logic tests pass on Linux and Windows code passes Clippy for MSVC. **None of the Windows
code has run yet**, so no item is verified until CI and a hands-on try.

## Limitations
- Notepad: files up to 5 MB; UTF-8 and UTF-16 only; no word wrap; columns are approximate for
  non-Latin scripts; screen readers get only the visible lines.
- Preview shows the first screen of a text file, without scrolling.
- Zip cannot read encrypted or non-deflate archives.

## UI redesign (after the batch)
All windows and the dock moved to the "Aurora" design: written, previewed on Linux, not yet run on Windows.
