#!/usr/bin/env python3
"""Read and verify Tympan's tauten 2.0 proof record (proofs/claims.json).

`--write` parses the stdout of `cargo-tauten proofs --script /workspace/proofs/gate.sh`
and writes `proofs/claims.json` bound to SHA-256 hashes of every kernel and proof input.
`--check` verifies offline (no Docker) that `proofs/claims.json` is fresh, proved, and
covers every current input file without drift.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
RECORD_PATH = ROOT / "proofs" / "claims.json"
FORMAT = "tauten-v2-proofs/1"

FIXED_INPUTS = [
    "rust-toolchain.toml",
    "crates/tympan-kernel/Cargo.toml",
    "proofs/Audit.lean",
    "proofs/Calibrate.lean",
    "proofs/Proofs.lean",
    "proofs/extract.sh",
    "proofs/gate.sh",
    "proofs/lakefile.toml",
    "proofs/lake-manifest.json",
    "proofs/lean-toolchain",
    "proofs/record.py",
]

GLOB_INPUTS = [
    ("crates/tympan-kernel/src", "*.rs"),
    ("proofs/Extracted", "*.lean"),
    ("proofs/Proofs", "*.lean"),
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def collect_inputs() -> dict[str, str]:
    paths: set[str] = set()
    for rel in FIXED_INPUTS:
        p = ROOT / rel
        if not p.is_file():
            sys.exit(f"proofs/record.py: missing required input {rel}")
        paths.add(rel)
    for base, pattern in GLOB_INPUTS:
        base_dir = ROOT / base
        if not base_dir.is_dir():
            sys.exit(f"proofs/record.py: missing required directory {base}")
        for p in sorted(base_dir.rglob(pattern)):
            if p.is_file():
                paths.add(p.relative_to(ROOT).as_posix())
    return {rel: sha256_file(ROOT / rel) for rel in sorted(paths)}


def write_record(log_path: Path, image: str, image_id: str, tauten_version: str) -> None:
    text = log_path.read_text(encoding="utf-8", errors="replace")

    summary_match = re.search(
        r"CALIBRATE_SUMMARY\s+claims=(\d+)\s+perturbations=(\d+)\s+failures=(\d+)",
        text,
    )
    if not summary_match:
        sys.exit("proofs/record.py: missing CALIBRATE_SUMMARY line in proof output")
    claims = int(summary_match.group(1))
    perturbations = int(summary_match.group(2))
    failures = int(summary_match.group(3))
    if failures != 0 or claims <= 0:
        sys.exit(
            f"proofs/record.py: refusing to record failed calibration "
            f"(claims={claims}, failures={failures})"
        )

    proved = re.findall(r"CALIBRATE_OK\s+([^\s:]+):", text)
    if len(proved) != claims:
        sys.exit(
            f"proofs/record.py: CALIBRATE_OK count ({len(proved)}) != summary claims ({claims})"
        )

    audit_match = re.search(r"AXIOM_AUDIT ok:\s+(\d+)\s+theorems", text)
    theorems_audited = int(audit_match.group(1)) if audit_match else None

    record = {
        "format": FORMAT,
        "tauten": tauten_version,
        "image": image,
        "image_id": image_id,
        "status": "proved",
        "claims": claims,
        "perturbations": perturbations,
        "failures": failures,
        "theorems_audited": theorems_audited,
        "axioms": ["Classical.choice", "Quot.sound", "propext"],
        "proved": proved,
        "inputs": collect_inputs(),
    }
    RECORD_PATH.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(
        f"recorded {RECORD_PATH.relative_to(ROOT)}: "
        f"{claims} claims proved ({perturbations} perturbations, 0 failures)"
    )


def check_record() -> None:
    if not RECORD_PATH.is_file():
        sys.exit("proof record missing: run scripts/proofs")
    try:
        record = json.loads(RECORD_PATH.read_text(encoding="utf-8"))
    except json.JSONDecodeError as err:
        sys.exit(f"proof record is not valid JSON: {err}")

    if record.get("format") != FORMAT:
        sys.exit(
            f"proof record format {record.get('format')!r} != {FORMAT!r}: run scripts/proofs"
        )
    if record.get("status") != "proved" or record.get("failures") != 0:
        sys.exit("proof record is not proved: run scripts/proofs")

    claims = record.get("claims")
    proved = record.get("proved")
    if not isinstance(claims, int) or claims <= 0 or not isinstance(proved, list) or len(proved) != claims:
        sys.exit("proof record has inconsistent claim count: run scripts/proofs")

    recorded_inputs = record.get("inputs")
    if not isinstance(recorded_inputs, dict) or not recorded_inputs:
        sys.exit("proof record has no input hashes: run scripts/proofs")

    current_inputs = collect_inputs()
    changed = [
        k for k in sorted(set(recorded_inputs) | set(current_inputs))
        if recorded_inputs.get(k) != current_inputs.get(k)
    ]
    if changed:
        preview = ", ".join(changed[:8])
        more = f" (+{len(changed) - 8} more)" if len(changed) > 8 else ""
        sys.exit(
            f"proof record is stale ({len(changed)} input(s) changed: {preview}{more}); "
            "run scripts/proofs"
        )

    print(
        f"proof record ok: {claims} claims proved "
        f"(tauten {record.get('tauten')}, {record.get('perturbations')} perturbations, 0 failures)"
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", type=Path, metavar="LOG")
    parser.add_argument("--image", default="")
    parser.add_argument("--image-id", default="")
    parser.add_argument("--tauten", default="2.10.0")
    args = parser.parse_args()

    if args.check:
        check_record()
    else:
        write_record(args.write, args.image, args.image_id, args.tauten)


if __name__ == "__main__":
    main()
