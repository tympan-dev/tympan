#!/usr/bin/env python3
"""Run TympanPercept.als and measure whether its asserts test anything.

1. Every command of the model against its `expect`: the asserts hold, and each accepted figure and
   each misleading one is found.
2. tauten's alloy-referee, which makes its own mutants: a clause that no assert needs, and an
   assert that only says a gate again, are findings. `referee-allow.json` lists the clauses that
   are known to be dead, each with the reason.

The referee takes hours for the whole model; `--base` does the first step alone, and what follows
`--` goes to the referee (`-- --only-assert A3_Groups`).

  ALLOY          the Alloy 6.2 command line (default: `alloy` on PATH)
  ALLOY_REFEREE  referee.py (default: the tauten checkout beside this repository)
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODEL = HERE / "TympanPercept.als"
ALLOW = HERE / "referee-allow.json"


def alloy_path() -> str:
    found = os.environ.get("ALLOY") or shutil.which("alloy")
    if not found:
        sys.exit("calibrate: no Alloy: set ALLOY or put `alloy` on PATH")
    return found


def referee_path() -> Path:
    named = os.environ.get("ALLOY_REFEREE")
    if named:
        return Path(named)
    # A linked worktree is beside the main checkout, so this is right for both.
    return ROOT.parent / "tauten" / "tools" / "alloy-referee" / "referee.py"


def run_base(alloy: str, solver: str, out: Path) -> bool:
    """Run every command and compare it with its `expect`."""
    receipt = out / "receipt.json"
    receipt.unlink(missing_ok=True)
    cmd = [alloy, "exec", "-f", "-s", solver, "-t", "none", "-o", str(out), "-c", "*", str(MODEL)]
    # Alloy itself exits with an error when a command is not as expected.
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if not receipt.is_file():
        print(proc.stdout + proc.stderr, file=sys.stderr)
        return False
    good = True
    for name, command in json.loads(receipt.read_text(encoding="utf-8"))["commands"].items():
        # The receipt leaves `expects` out when it is 0.
        sat, expects = bool(command.get("solution")), command.get("expects", 0)
        ok = expects in (0, 1) and sat == bool(expects)
        good = good and ok
        print(f"  {command.get('type', ''):5} {name:32} {'SAT' if sat else 'UNSAT':5} {'ok' if ok else 'NOT AS EXPECTED'}")
    return good and proc.returncode == 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "alloy", help="where output goes (default: target/alloy)")
    parser.add_argument("--jobs", type=int, default=1, help="Alloy processes the referee may run at once")
    parser.add_argument("--timeout", type=int, default=900, help="seconds the referee gives a command")
    parser.add_argument("--base", action="store_true", help="only the commands of the model, not the referee")
    parser.add_argument("referee_args", nargs="*", help="further arguments for the referee, after `--`")
    args = parser.parse_args()

    alloy = alloy_path()
    solver = tomllib.loads((ROOT / "bounded.toml").read_text(encoding="utf-8"))["tools"]["alloy"]["solver"]
    base = args.out / "base"
    base.mkdir(parents=True, exist_ok=True)
    print(f"{MODEL.name}, {solver}:", flush=True)
    if not run_base(alloy, solver, base):
        print("calibrate: the model is not as expected", file=sys.stderr)
        return 1
    if args.base:
        return 0

    referee = referee_path()
    if not referee.is_file():
        print(f"calibrate: no referee at {referee}: set ALLOY_REFEREE", file=sys.stderr)
        return 2
    return subprocess.run(
        [sys.executable, str(referee), str(MODEL), "--out", str(args.out / "referee"), "--alloy", alloy,
         "--solver", solver, "--jobs", str(args.jobs), "--timeout", str(args.timeout), "--allow", str(ALLOW), *args.referee_args],
        check=False,
    ).returncode


if __name__ == "__main__":
    raise SystemExit(main())
