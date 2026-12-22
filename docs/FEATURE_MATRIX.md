# Feature matrix (preliminary)

Evidence: README, roadmap and module names. **"Yes" means code appears present, not that it works.** All Aethryon rows: Not started. All tests: none.

| Feature | Primary | Fork | Better reference (provisional) | Aethryon plan | Milestone |
|---|---|---|---|---|---|
| Taskbar, previews, jump lists, tray | Yes | Yes | Fork | Rewrite on own UI crate | M3 |
| Start menu, app tabs, pins | Yes | Yes (full screen) | Fork | Redesign | M3 |
| Virtual desktops, Task View, snapping, tiling, Alt+Tab | Yes | Yes | Compare | Rewrite | M3 |
| Quick settings, notifications, calendar, reminders, alarms | Yes | Yes | Fork | Rewrite | M3 |
| Shell replacement and watchdog | Yes | Yes | Compare | Opt-in, recovery first | M3 |
| Desktop icons, context menus, layouts | Yes | Yes | Compare | Rewrite | M4 |
| Wallpaper, live wallpaper | Yes (rs-wallpaper) | Partial (deskwall) | Primary | Static first, live optional | M7 |
| File manager, tabs, archives, preview, Recycle Bin | Yes | Yes | Compare | Rewrite | M4 |
| NTFS (MFT) search, Run box, calculator row | Yes | Yes | Compare | Unprivileged UI, small index service | M4 |
| Disk map | Yes (wiztree) | Yes (winrust-disk) | Fork | Rewrite | M4 |
| Cache cleanup with quarantine | Yes | Yes | Compare | Rewrite | M4 |
| Task Manager, startup impact, priority rules | Yes | Yes | Fork | Rewrite | M5 |
| Settings (display, audio, network, Bluetooth, power, apps) | Yes | Yes | Fork | Rewrite | M5 |
| Registry, Event Viewer, Device and Disk Management | Yes (wintools) | Yes (separate crates) | Fork | Separate programs, backups | M5 |
| Notepad, Calculator | Yes | Yes | Fork | Rewrite | M6 |
| Terminal | No dedicated crate | Yes (rust-term) | Fork | ConPTY terminal | M6 |
| Photo viewer | Yes | Yes | Fork | Rewrite | M6 |
| Video/media player | Yes (wintools) | Yes (videoview) | Fork | Media Foundation | M6 |
| Screenshot, screen recording | Yes | Yes | Compare | Rewrite | M6 |
| Clipboard history, emoji and symbols | Yes | Yes | Compare | Rewrite | M6 |
| Themes, accents, saved looks, bar layouts | Yes (9 styles) | Yes | Primary for breadth | Original Aethryon tokens | M2, M7 |
| Languages | 12 | 5 | Primary | English first, i18n from M1 | all |
| Configurable shortcuts | Yes (rust-shortcuts) | Partial | Primary | Central registry | M7 |
| Mods (Rhai), mod store | Yes | No crate seen | Primary | Permissions and signing | M9 |
| Debloat (telemetry, ads, Copilot, Recall) | Yes | Yes | Compare | Reversible items only | M7 |
| Installer, rollback, signed updates | Yes | Yes | Compare | Redesign | M8 |
| Disable Memory Integrity/VBS; Defender exclusions | Yes | Yes | n/a | **Excluded (security)** | n/a |
| Irreversible app purge | Yes | Yes | n/a | **Excluded as implemented** | n/a |

Not found yet in either (to confirm): file hashing, QR tools, color picker, duplicate finder, workspace profiles, settings import/export.
