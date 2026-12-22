# Repository audit (preliminary), 2026-12-22

**Status: partially complete.** Static inspection only. Nothing was compiled, run, tested or benchmarked.

Primary: HuhDept/WinRust at de8533a. Fork: limeflash/winrust-re at c0e2909.
Destination: anfmed/Aethryon_Sphere (anonymous clone works, repository is empty; no write access from this session).

| Measure (static counts) | Primary | Fork |
|---|---|---|
| Commits on default branch | 838 | 930 |
| Commits not in the other, since merge base fb1688a6 (2026-11-25) | 756 | 848 |
| Rust lines | 158,061 | 231,539 |
| `#[test]` attributes (not executed) | 1,403 | 2,391 |
| Occurrences of the word `unsafe` | 3,433 | 2,581 |
| Packages in root Cargo.lock (other lockfiles not counted) | 422 | 133 |

## Architecture
Both: one installer exe with embedded plugin programs, Win32, release profile `opt-level="s"`, LTO, `panic="abort"`.
The fork has its own UI crate (`ui/`: Direct2D, DirectWrite, DirectComposition) with headless rendering, self-tests and frame benchmarks. It is the better reference for UI architecture.
The primary has a Rhai mod system with signed reviews, a GPU glass renderer (`vendor/rust-glass`) and more languages.

## Security findings
1. Both contain code that can turn off virtualization-based security and Memory Integrity (primary `common/src/tweaks.rs`, fork `plugins/debloat`). **Exclude from Aethryon.**
2. Both `debloat` plugins can add Microsoft Defender exclusions. **Exclude.**
3. Both run the auto-updater as SYSTEM (S-1-5-18). Redesign: unprivileged check and download, minimal elevated apply step.
4. Both include an irreversible `purge` of Windows apps. Do not ship it as is; only a reversible, per-user removal is acceptable.
5. GitHub Actions are referenced by tag, none by commit SHA.
6. Both READMEs say the executable is not code-signed.

## Licensing
- Both repositories carry MIT and Apache-2.0 license files; the MIT text names "Copyright (c) 2026 Lemxy". Reused code needs these notices.
- Primary carries an "AI training refusal" notice addressed to Anthropic (added 2026-12-21). It restricts training use; recommendation: write Aethryon independently and copy no primary code or assets.
- Fork ships Inter with its OFL file (`ui/fonts`).
- **Not yet audited:** icons, screenshots, themes, `vendor/`, mods.

## Still to do
Line-by-line review of each component; full inventory of settings and shortcuts; non-main branches, releases and issues; asset licenses; CI build of both references; runtime classification and benchmarks.

## Added: dependency licenses (`cargo metadata`, declared fields only)
- Primary: 402 external packages; winrust-re: 109. Every package declares a license; each has at least one permissive option. License texts were not individually verified.
- Primary: 4 branches, 29 tags. Fork: 2 branches, 30 tags. Their contents are not yet reviewed.
- Both ship many icons and images with provenance not yet established. Aethryon copies none.

## Update at current heads (2026-12-23)
- Primary ab27558, fork cd012a75. Both moved after the first pass (fork by 318 commits since c0e2909), so the size table above is historical.
- Branches: primary `dev` (27 commits not in the old baseline) and three small or documentation branches; fork `obsidian-bar` is an older line with 135 own commits, not reviewed in detail.
- Inventories: [audit/COMPONENTS.md](audit/COMPONENTS.md), [audit/SETTINGS.md](audit/SETTINGS.md).
- Assets: no per-asset provenance or license statement was found by keyword search. Treat icons, themes and screenshots as not reusable.
- Not established: line-by-line behaviour, runtime status of features, benchmarks.
