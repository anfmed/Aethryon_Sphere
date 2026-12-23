# Architecture

| Crate | Role | Unsafe |
|---|---|---|
| aethryon-core | platform-independent logic | forbidden |
| aethryon-platform | the only Win32 access (windows-sys) | documented blocks only |
| aethryon-app | `aethryon.exe` | forbidden |
| aethryon-ui | tokens, widgets, input, draw list | forbidden |
| aethryon-window | window, Direct2D, clipboard, accessibility | documented blocks only |
| aethryon-gallery | `aethryon-gallery.exe` | forbidden |
| aethryon-shell, aethryon-files, aethryon-system | programs; logic is platform independent | forbidden |

Per-user data lives in `%LOCALAPPDATA%\Aethryon`.

Journal: the original value is stored before a write; a failed write is restored; a revert refuses to overwrite a change made by someone else; a pending entry blocks further writes until reverted. Limits: one writer only (guarded by the instance lock), string values only, no automatic startup recovery yet (Milestone 3).
