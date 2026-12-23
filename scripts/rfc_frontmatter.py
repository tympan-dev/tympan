#!/usr/bin/env python3
"""Every RFC's frontmatter uses the README's values.

Each RFC (not the template, index or a linked grooming companion) has a `status` and
an `implementation` from the lists in docs/rfcs/README.md ("Field rules"),
and its row in the README's index, when it has one, says the same two
values. Prints `RFC_FRONTMATTER ok: N files` or each fault, and exits 1 on
a fault. `--self-test` checks that a file with `implementation: done` and a
row that disagrees are refused.
"""
from __future__ import annotations

import re
import sys
import tempfile
from pathlib import Path

STATUS = {"draft", "accepted", "rejected", "superseded"}
IMPLEMENTATION = {"not-started", "in-progress", "partial", "complete", "removed", "n/a"}
SKIP = {"0000-template.md", "README.md"}
ROW = re.compile(r"^\| \[[^\]]*\]\(([^)]+\.md)\) \|.*\| ([a-z/-]+) \| ([a-z/-]+) \| [^|]*\|\s*$")


def front(text: str) -> dict[str, str]:
    """The `key: value` lines between the first two `---` lines."""
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}
    out: dict[str, str] = {}
    for line in lines[1:]:
        if line.strip() == "---":
            break
        key, sep, value = line.partition(":")
        if sep:
            out[key.strip()] = value.strip()
    return out


def faults(root: Path) -> tuple[list[str], int]:
    rfcs = root / "docs/rfcs"
    found: list[str] = []
    seen: dict[str, tuple[str, str]] = {}
    files = sorted(p for p in rfcs.glob("*.md") if p.name not in SKIP)
    # Governance puts review notes next to their RFC; a note is not a second proposal.
    # An orphan with this suffix is still checked rather than silently skipped.
    files = [p for p in files if not (p.name.endswith("-grooming.md")
             and p.with_name(p.name.removesuffix("-grooming.md") + ".md").is_file())]
    for path in files:
        meta = front(path.read_text(encoding="utf-8"))
        status, impl = meta.get("status"), meta.get("implementation")
        if status not in STATUS:
            found.append(f"{path.name}: status {status!r} is not one of {sorted(STATUS)}")
        if impl not in IMPLEMENTATION:
            found.append(f"{path.name}: implementation {impl!r} is not one of {sorted(IMPLEMENTATION)}")
        seen[path.name] = (status or "", impl or "")
    readme = rfcs / "README.md"
    for number, line in enumerate(readme.read_text(encoding="utf-8").splitlines(), 1):
        m = ROW.match(line)
        if not m or m.group(1) not in seen:
            continue
        want = seen[m.group(1)]
        if (m.group(2), m.group(3)) != want:
            found.append(
                f"README.md:{number}: {m.group(1)} reads {m.group(2)} | {m.group(3)}; "
                f"its frontmatter says {want[0]} | {want[1]}"
            )
    return found, len(files)


def self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        rfcs = Path(tmp) / "docs/rfcs"
        rfcs.mkdir(parents=True)
        (rfcs / "2026-01-01-a.md").write_text("---\nstatus: accepted\nimplementation: done\n---\n# A\n")
        (rfcs / "2026-01-02-b.md").write_text("---\nstatus: accepted\nimplementation: complete\n---\n# B\n")
        (rfcs / "2026-01-02-b-grooming.md").write_text("# Review of B\n")
        (rfcs / "README.md").write_text(
            "| [2026-01-02](2026-01-02-b.md) | B | accepted | partial | [#1](x) |\n"
        )
        found, _ = faults(Path(tmp))
        done = any("implementation 'done'" in f for f in found)
        row = any("README.md:1: 2026-01-02-b.md reads accepted | partial" in f for f in found)
        if not (done and row and len(found) == 2):
            print(f"RFC_FRONTMATTER self-test FAILED: {found}")
            return 1
    print("RFC_FRONTMATTER self-test ok")
    return 0


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    root = Path(__file__).resolve().parents[1]
    found, count = faults(root)
    for fault in found:
        print(f"RFC_FRONTMATTER: {fault}")
    if found:
        return 1
    print(f"RFC_FRONTMATTER ok: {count} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
