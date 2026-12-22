# Security audit (Milestone 1, self-review only)

- No network code, telemetry, services, persistence or elevation.
- Third-party code: the Microsoft windows crates, AccessKit and their dependencies; see THIRD_PARTY_LICENSES.txt.
- Clipboard is read only on Ctrl+V in a text field.
- CI token is read-only; actions are pinned by commit SHA.
- Open: config and journal are plain files writable by the user; a future elevated component must never trust them. Temp file names are predictable inside the user's own data folder.
- No independent review has been done.
