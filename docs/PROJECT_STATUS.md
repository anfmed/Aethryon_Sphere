# Project status, 2026-12-23

- Approved: M3, M4, M5. All three are **partially implemented**; see [MILESTONES.md](MILESTONES.md) for every missing phase.
- Latest verified commit: 51eb2ba (CI success). This delivery has not run in CI.
- Local checks: 29 tests on Linux, Clippy for MSVC, cargo-deny, release link for GNU. No Windows code of this delivery has run.
- Reference build: first run failed because plugins were not built first; fixed, not rerun.
- Next: push; fix CI findings; rerun "Reference build"; finish the missing M3 to M5 phases before M6.
- Known limitations: the bar cannot take keyboard focus and covers the primary monitor only; lists move by wheel or PageUp/PageDown; file copy and delete run on the UI thread.
