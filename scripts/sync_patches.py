#!/usr/bin/env python3
"""Regenerate the thin `[patch]` crates from patches/*.patch.

Upstream (/workspace/blitz) stays pristine: every source file in a patch crate
is a symlink into the upstream crate except the files touched by the patches,
which are materialized with the patches applied in order.

Usage: python3 scripts/sync_patches.py [--upstream /workspace/blitz]
"""

import argparse
import os
import re
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PATCHES = [
    ROOT / "patches/blitz-canvas-bitmap.patch",
    ROOT / "patches/blitz-web-compat.patch",
]
PATCHED_CRATES = {
    "blitz-dom": "packages/blitz-dom",
    "blitz-paint": "packages/blitz-paint",
}


def apply_hunks(original: str, hunks: list[list[str]]) -> str:
    lines = original.splitlines(keepends=True)
    out: list[str] = []
    pos = 0
    for hunk in hunks:
        header = hunk[0]
        m = re.search(r"@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@", header)
        if not m:
            raise ValueError(f"bad hunk header: {header}")
        old_count = int(m.group(1) or 1)
        start = int(re.search(r"@@ -(\d+)", header).group(1)) - 1
        out.extend(lines[pos:start])
        pos = start
        seen = 0
        for line in hunk[1:]:
            if line.startswith(" "):
                out.append(line[1:])
                seen += 1
                pos += 1
            elif line.startswith("-"):
                seen += 1
                pos += 1
            elif line.startswith("+"):
                out.append(line[1:])
            elif line.startswith("\\"):
                continue
            else:
                raise ValueError(f"bad diff line: {line}")
        if seen != old_count:
            raise ValueError(f"hunk context mismatch: expected {old_count}, got {seen}")
    out.extend(lines[pos:])
    return "".join(out)


def parse_patch(path: Path) -> dict[str, list[list[str]]]:
    text = path.read_text()
    files: dict[str, list[list[str]]] = {}
    current_file = None
    current_hunk = None
    for line in text.splitlines(keepends=True):
        if line.startswith("diff --git "):
            m = re.search(r" b/(.+)$", line.rstrip("\n"))
            current_file = m.group(1) if m else None
            current_hunk = None
            if current_file:
                files[current_file] = []
        elif line.startswith("@@ ") and current_file:
            current_hunk = [line]
            files[current_file].append(current_hunk)
        elif current_hunk is not None and line.startswith((" ", "-", "+", "\\")):
            current_hunk.append(line)
        elif line.startswith("--- ") or line.startswith("+++ "):
            continue
    result = {}
    for rel, hunks in files.items():
        if not hunks:
            continue
        result[rel] = hunks
    return result


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--upstream", default="/workspace/blitz")
    args = ap.parse_args()
    upstream = Path(args.upstream).resolve()
    # Group hunks per patch so each patch is applied against the result of the
    # previous one (line numbers are relative to the file at that step).
    hunks_by_file: dict[str, list[list[list[str]]]] = {}
    for patch in PATCHES:
        for rel, hunks in parse_patch(patch).items():
            hunks_by_file.setdefault(rel, []).append(hunks)

    for crate, upstream_rel in PATCHED_CRATES.items():
        upstream_src = upstream / upstream_rel / "src"
        patch_dir = ROOT / "patches" / crate
        dst_src = patch_dir / "src"
        if patch_dir.exists():
            shutil.rmtree(patch_dir)
        patch_dir.mkdir(parents=True)

        # Cargo.toml uses `*.workspace = true`; it inherits from our workspace.
        shutil.copy2(upstream / upstream_rel / "Cargo.toml", patch_dir / "Cargo.toml")

        # Link non-source roots such as `assets/` referenced by include_str!.
        upstream_crate = upstream / upstream_rel
        for entry in upstream_crate.iterdir():
            if entry.name in ("Cargo.toml", "src"):
                continue
            dst = patch_dir / entry.name
            dst.symlink_to(os.path.relpath(entry, patch_dir))

        dst_src.mkdir()

        # Link every upstream source entry, then replace the patched files with
        # materialized copies so no upstream file is ever modified.
        for entry in upstream_src.rglob("*"):
            rel = entry.relative_to(upstream_src)
            dst = dst_src / rel
            if entry.is_dir():
                dst.mkdir(parents=True, exist_ok=True)
            else:
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.symlink_to(os.path.relpath(entry, dst.parent))

        prefix = upstream_rel + "/src/"
        for rel, hunks in hunks_by_file.items():
            if not rel.startswith(prefix):
                continue
            src_rel = rel[len(prefix):]
            content = (upstream_src / src_rel).read_text()
            for patch_hunks in hunks:
                content = apply_hunks(content, patch_hunks)
            dst = dst_src / src_rel
            dst.unlink()
            dst.write_text(content)
            print(f"patched {crate}/{src_rel}")

    print("patch crates synced; upstream untouched")


if __name__ == "__main__":
    main()
