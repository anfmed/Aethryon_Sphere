# Milestones and phases

Status words: **Verified** (ran and passed), **Untested** (written, not yet run), **Partial**, **Missing**, **Blocked**, **Not started**.

| Milestone | State |
|---|---|
| M1 Foundation | Open: reference audit items 1.6, 1.7 |
| M2 Design system | Verified in CI (commit 51eb2ba) |
| M3 Shell | **Partial** |
| M4 Files and search | **Partial** (batch 1 items 1 and 2 added) |
| M5 System tools | **Partial** |
| M6 to M10 | Not started |

## M1 Foundation
| Phase | Status |
|---|---|
| 1.1 to 1.4 Workspace, CI, core, platform layer, comparison audit | Verified |
| 1.5 Component, settings, asset inventory | Static scan only |
| 1.6 Reference build | Workflow fixed (plugins are built first); untested |
| 1.7 Runtime behaviour and benchmarks of references | Blocked: needs a Windows desktop or VM |

## M2 Design system
Phases 2.1 to 2.7 (tokens, widgets, gallery, renderer, UI Automation, system theme, snapshots) passed CI.

## M3 Shell
| Phase | Status |
|---|---|
| 3.1 Crash restart with loop limit; Explorer never replaced | Restart policy verified; supervisor untested |
| 3.2 Bar: window buttons, activate/minimize, clock, docking | Untested |
| 3.3 Start: application search | Ranking verified; window untested |
| 3.4 Snap, maximize, minimize, close; Win+Alt+arrows | Untested |
| 3.5 Virtual desktops, Task View, tiling, Alt+Tab | Missing |
| 3.6 Tray, notifications, quick settings, calendar, reminders | Missing |
| 3.7 Jump lists, previews, pinning, multi-monitor bars | Missing |
| 3.8 Opt-in shell replacement, safe-mode restore, VM kill tests | Missing |

## M4 Files and search
| Phase | Status |
|---|---|
| 4.1 Browse, open, new folder, rename, copy/paste, Recycle Bin | Logic verified; Windows calls untested |
| 4.2 Name search, folder sizes, duplicate finder | Verified on temp folders |
| 4.3 Move, multi-select, tabs, progress and cancel | Written; Windows untested |
| 4.4 Zip, preview, properties | Written; Windows untested |
| 4.4b Associations, recent files, quick access | Missing |
| 4.5 NTFS index service, disk map, temporary file cleanup, drive health | Missing |
| 4.6 Desktop icons and context menus | Missing |

## M5 System tools
| Phase | Status |
|---|---|
| 5.1 Process list, CPU and memory, end task with confirmation | Logic verified; Windows calls untested |
| 5.2 Services list (read only) | Untested |
| 5.3 Current-user startup entries: disable and restore through the journal | Untested |
| 5.4 System summary | Untested |
| 5.5 CPU, memory, disk, network, GPU graphs | Written; Windows untested |
| 5.5b Service control; machine-wide startup | Missing |
| 5.6 Settings pages (display, audio, network, Bluetooth, power, apps, environment) | Missing |
| 5.7 Registry, Event Viewer, Device and Disk Management | Missing |

## Later
| Milestone | Phases |
|---|---|
| M6 Applications | calculator and editor written; terminal, viewers, capture, clipboard not started |
| M7 Customization | themes; shortcuts; profiles; reversible tweaks |
| M8 Distribution | installer; uninstaller; updater; portable and offline |
| M9 Extensions | plugins; backup; diagnostics |
| M10 Release | compatibility; performance; security review |
