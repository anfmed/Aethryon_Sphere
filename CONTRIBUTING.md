# Contributing

- CI must pass: fmt, clippy with warnings denied, tests, cargo-deny.
- Every `unsafe` block needs a `SAFETY:` comment; only `aethryon-platform` and `aethryon-window` may use unsafe.
- After changing dependencies run `python3 scripts/third-party.py`.
- Every Windows setting change goes through the change journal.
- Do not copy code or assets from the reference projects.
