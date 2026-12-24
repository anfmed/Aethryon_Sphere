# Security audit (Milestone 1, self-review only)

- No network code, telemetry, services, persistence or elevation.
- Third-party code: the Microsoft windows crates, AccessKit and their dependencies; see THIRD_PARTY_LICENSES.txt.
- Clipboard is read on Ctrl+V in a text field, and continuously by the clipboard history while it is open
  (memory only; entries marked private by password managers are skipped).
- The terminal runs a shell with the user's own rights. The screenshot tool writes to the user's Pictures folder.
- The System tool reads events, registry and devices; it never writes to the registry except startup entries.
- CI token is read-only; actions are pinned by commit SHA.
- Open: config and journal are plain files writable by the user; a future elevated component must never trust them. Temp file names are predictable inside the user's own data folder.
- No independent review has been done.
