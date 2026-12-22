# Aethryon roadmap (proposed)

Every milestone requires: all tasks done, Windows CI green, tests added, docs and feature matrix updated, then explicit approval before the next one.

| M | Objective and phases | Depends on | Security and tests | Deliverables and acceptance |
|---|---|---|---|---|
| 1 Foundation | (a) finish audit and licenses; (b) workspace and CI; (c) `core`: errors, logging, config, change journal; (d) Windows platform layer skeleton | write access | pinned actions, read-only token, fmt, clippy, unit tests, cargo-deny (includes RustSec advisories); journal rollback tests | CI green on a clean commit; portable test exe artifact; audit complete |
| 2 Design system | tokens, renderer, widgets, accessibility, gallery app | 1 | render snapshots, keyboard and high-contrast checks | gallery artifact; measured startup and memory |
| 3 Shell | recovery and watchdog first, then bar, Start, window management, tray, notifications | 2 | VM kill and crash-loop tests | Explorer restore proven; shell is opt-in |
| 4 Files and search | file manager, desktop, search service, storage tools | 2, 3 | privileged IPC validation; destructive tests on temp volumes | file operations and search tests pass |
| 5 System tools | Task Manager, Settings, admin consoles | 2 | elevation per action; backup before change | each control verified against Windows state |
| 6 Applications | terminal, editor, calculator, viewers, capture, clipboard | 2 | malformed-input tests; clipboard privacy | each app usable end to end |
| 7 Customization and productivity | themes, shortcuts, profiles, reversible tweaks | 3 to 6 | every change journaled and restorable | restore test passes |
| 8 Distribution | installer, uninstaller, updater, portable, offline | 1 to 7 | signature, hash, downgrade and interruption tests | install, update, rollback, uninstall pass on Win10 and Win11 VMs |
| 9 Extensions | plugin permissions and signing, backup, diagnostics | 8 | isolation claimed only if verified | sample plugin; export/import round trip |
| 10 Release | compatibility, 4 GB/HDD performance, benchmarks against references, security review | all | full suite | documented results; release candidate |

GitHub-hosted Windows runners are not a substitute for Windows 10/11 desktop VMs or for the i5-6200U/HDD reference PC. Shell, installer and performance acceptance need those.
