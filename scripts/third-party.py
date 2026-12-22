#!/usr/bin/env python3
"""Regenerates THIRD_PARTY_LICENSES.txt from the locked Windows dependencies."""
import json, pathlib, subprocess

meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked",
    "--filter-platform", "x86_64-pc-windows-msvc"]))
out = ["Third-party software used to build Aethryon", ""]
for p in sorted((p for p in meta["packages"] if p["source"]), key=lambda p: p["name"]):
    out += ["=" * 70, f"{p['name']} {p['version']}  ({p['license']})", p.get("repository") or ""]
    root = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in root.iterdir() if f.is_file()
                   and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNICODE")))
    if not files:
        out.append("(no license file in the published package)")
    for f in files:
        out += ["", f"--- {f.name}", f.read_text(encoding="utf-8", errors="replace").strip()]
    out.append("")
out += ["=" * 70, "AccessKit repository notices (its published crates omit them)",
        pathlib.Path("scripts/accesskit-notices.txt").read_text(encoding="utf-8")]
pathlib.Path("THIRD_PARTY_LICENSES.txt").write_text("\n".join(out), encoding="utf-8", newline="\n")
print("no license file:", [p["name"] for p in meta["packages"] if p["source"] and not any(
    pathlib.Path(p["manifest_path"]).parent.glob("[Ll][Ii][Cc][Ee]*"))])
