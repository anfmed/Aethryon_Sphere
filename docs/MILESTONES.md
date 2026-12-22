# Milestones and phases

Status words: **Verified** (ran and passed), **Untested** (written, not yet run), **Blocked**, **Not started**.
Scope and acceptance criteria are in [ROADMAP.md](ROADMAP.md).

## M1 Foundation
| Phase | Status |
|---|---|
| 1.1 Workspace and CI | Verified (run 51146311600, commit 555c444) |
| 1.2 Core: errors, log, config, journal | Verified |
| 1.3 Windows platform layer | Verified (same run) |
| 1.4 Audit: comparison, security, dependency licenses, branches | Verified by static inspection |
| 1.5 Audit: component, settings, shortcut and asset inventory | Done as static scan, not a line-by-line review |
| 1.6 Audit: reference build | Untested: run the "Reference build" workflow |
| 1.7 Audit: runtime behaviour and benchmarks of references | Blocked: needs a Windows 10/11 desktop or VM |

**M1 is not fully closed until 1.6 and 1.7 are resolved.**

## M2 Design system
| Phase | Status |
|---|---|
| 2.1 Tokens: light, dark, high contrast | Verified by contrast tests |
| 2.2 Widgets, focus, keyboard, pointer, text editing | Verified by unit and draw-list tests |
| 2.3 Gallery content | Verified by layout tests |
| 2.4 Direct2D/DirectWrite renderer and window host | Untested (compiles and lints) |
| 2.5 Screen reader bridge (UI Automation) | Untested |
| 2.6 Clipboard, DPI, system theme | Untested |
| 2.7 PNG snapshots, startup and memory measurement | Untested |

## Later
| Milestone | Phases | Status |
|---|---|---|
| M3 Shell | recovery and watchdog; bar; Start; window management; tray and notifications | Not started |
| M4 Files and search | file manager; desktop; search service; storage tools | Not started |
| M5 System tools | Task Manager; Settings; admin consoles | Not started |
| M6 Applications | terminal; editor; calculator; viewers; capture; clipboard | Not started |
| M7 Customization | themes; shortcuts; profiles; reversible tweaks | Not started |
| M8 Distribution | installer; uninstaller; updater; portable and offline | Not started |
| M9 Extensions | plugins; backup; diagnostics | Not started |
| M10 Release | compatibility; performance; security review | Not started |
