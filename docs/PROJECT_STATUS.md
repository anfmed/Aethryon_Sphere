# Project status, 2026-12-23

- Current milestone: M2 (approved), with the M1 audit remainder. See [MILESTONES.md](MILESTONES.md).
- Latest verified commit: 555c444. Latest CI result: success (run 51146311600), M1 code only.
- Implemented but untested: all Windows code of M2 and the new CI steps.
- Local checks before delivery: 19 tests on Linux, Clippy for MSVC, cargo-deny. Windows tests could not run locally.
- Blocked: reference runtime audit and benchmarks (needs Windows desktop/VM).
- License: Apache-2.0 with NOTICE attribution.
- Next: push, send any CI log, review snapshots, run "Reference build". M3 needs explicit approval.
