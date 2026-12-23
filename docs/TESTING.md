# Testing

| Set | Status |
|---|---|
| Core 9, UI unit 3, UI interaction/snapshot 5, gallery 2 | passed (Linux); gallery and UI also run in CI |
| Platform: 2 unit, 1 registry | passed in CI run 51146311600 |
| PNG snapshots with background pixel check | CI, not yet run |
| UI Automation smoke test (find, invoke, close) | CI, not yet run |

This delivery: 29 tests pass on Linux. New Windows tests (processes, services, registry types) and UI Automation checks for every program run first in CI.

Update the draw-list snapshot after an intended visual change: `UPDATE_SNAPSHOT=1 cargo test -p aethryon-ui`.
