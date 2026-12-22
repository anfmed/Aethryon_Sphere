# Testing

| Set | Count | Status before first push |
|---|---|---|
| Core unit tests | 9 | passed (Linux host) |
| Windows platform tests | 2 unit, 1 registry round trip | compiled, **never run** |
| Smoke test of aethryon.exe | 1 | **never run** |

The registry test writes under `HKCU\Software\AethryonTest` and removes its value; empty keys remain.
