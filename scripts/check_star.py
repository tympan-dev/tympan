#!/usr/bin/env python3
"""The stage crates depend on the model, never on each other (AGENTS.md rule 4).

tauten's layers are a linear order, which would let `tympan-layout` use `tympan-source`.
This check reads each stage crate's Cargo.toml and refuses a workspace dependency outside
the allowed set. The kernel must have no dependencies at all. Prints `STAR ok` or each fault.
"""
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ALLOWED = {
    "tympan-kernel": set(),
    "tympan-model": {"tympan-kernel"},
    "tympan-source": {"tympan-model"},
    "tympan-kit": {"tympan-model"},
    "tympan-text": {"tympan-model"},
    "tympan-layout": {"tympan-kernel", "tympan-model"},
    "tympan-arrange": {"tympan-model"},
    "tympan-export": {"tympan-kernel", "tympan-model"},
    "tympan-chart": {"tympan-kernel", "tympan-model"},
    "tympan-sequence": {"tympan-kernel", "tympan-model"},
}


def main() -> int:
    faults = []
    for crate, allowed in ALLOWED.items():
        manifest = tomllib.loads((ROOT / "crates" / crate / "Cargo.toml").read_text())
        deps = set(manifest.get("dependencies", {}))
        if crate == "tympan-kernel" and deps:
            faults.append(f"{crate}: the kernel has no dependencies, found {sorted(deps)}")
        for dep in sorted(d for d in deps if d.startswith("tympan-") and d not in allowed):
            faults.append(f"{crate}: may not depend on {dep} (allowed: {sorted(allowed) or 'nothing'})")
    for fault in faults:
        print(f"STAR: {fault}")
    if faults:
        return 1
    print(f"STAR ok: {len(ALLOWED)} crates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
