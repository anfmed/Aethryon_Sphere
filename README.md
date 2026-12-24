# Aethryon

An independent, lightweight, Rust-first desktop ecosystem for Windows 10/11 x64.

**Early development (Milestone 1).** | Program | What it does |
|---|---|
| `aethryon-shell.exe` | a bar above the Windows taskbar with window buttons and app search; Win+Alt+arrows arrange windows |
| `aethryon-files.exe` | browse, copy, rename, recycle, search, folder sizes, duplicates |
| `aethryon-system.exe` | processes, services, startup entries |
| `aethryon-calc.exe` | calculator with history |
| `aethryon-notepad.exe` | text editor |
| `aethryon-settings.exe` | choose the style (Aurora, Glass, Paper, Circuit, Bloom) and light or dark |
| `aethryon-terminal.exe` | PowerShell or another console program |
| `aethryon-clipboard.exe` | text clipboard history, memory only |
| `aethryon-screenshot.exe` | full-screen capture to Pictures\Screenshots |
| `aethryon-photos.exe`, `aethryon-emoji.exe` | photo viewer; emoji and symbols |
| `aethryon-gallery.exe`, `aethryon.exe` | design gallery and diagnostics |

Keep the programs in one folder. Explorer is not replaced; the bar's Exit button removes it. These are early versions: try them on files you can afford to lose.

Builds happen in GitHub Actions. Download `aethryon-windows-x64` from a successful CI run, then run either program. The binaries are not code-signed.

## License

[Apache-2.0](LICENSE). Redistributions and derived works must keep the attribution in [NOTICE](NOTICE), which links to this repository.

See [docs/MILESTONES.md](docs/MILESTONES.md), [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md) and [docs/ROADMAP.md](docs/ROADMAP.md).
