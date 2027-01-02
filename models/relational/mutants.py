#!/usr/bin/env python3
"""Generated faults of TympanPercept.als: each has to turn a check red, and each check has to be
turned red by one.

The faults are made by rule and not chosen. The statements and what they read with stay as they are.

  clause     each clause of a gate, and of a fact about the tool, is left out
  blind      each gate is always content
  refuses    each gate always refuses
  only-one   the report also refuses whatever has more than one of a kind, for each kind of the file.
             All gates are joined by `and`, so narrowing any one of them by this is the same fault.
  geometry   each function that the gates measure with gives nothing, everything, or its argument back

A fault is tried on the checks until one is red: first those that saw a fault of the same gate, then in the order of the file. `blind` is
tried on every check that the gate carries (its `Breach_*` run names it), and the first `refuses` on every
check of the accepting half, so that each check is seen to fail. A fault that no check sees is a survivor.

The result is mutants.json, which is committed: the digest of the model, the outcome, scope and time of
each command as it stands, and for each fault the check that saw it; where the time ran out before one did, that is said. `--check` compares it with the
files and runs nothing; `scripts/bounded check` does that too. So the record is of a run that did not
read `bounded.toml`.

  mutants.py [--only REGEX] [--keep] [--timeout SECONDS] [--jobs N]    run (ALLOY: the Alloy 6.2 command line)
  mutants.py --check                                       compare the record with the model
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODEL = HERE / "TympanPercept.als"
RECORD = HERE / "mutants.json"
SOLVER = "glucose"

COMMAND = re.compile(r"^(check|run) (\w+) for (.+) expect ([01])$", re.M)
# The facts that say what the tool and the host do. The other facts define what ink is.
TOOL = re.compile(r"^fact (Tool\w+|AngleTest|FloorAndHost) \{\n(.*?)^\}\n", re.M | re.S)
GATE = re.compile(r"^pred (Gate\w+) \{\n(.*?)^\}\n", re.M | re.S)
# Which gate each name in `refusing` stands for.
REFUSES = re.compile(r"\{ g: (\w+) \| not (Gate\w+) \}")
GEOMETRY = {
    "wide": ("none", "s"), "inner": ("none", "s"), "sides": ("none", "s"),
    "page_x": ("none", "Pos"), "page_y": ("none", "Pos"),
    "outline": ("none", "Spot"), "apart": ("none -> none", "Hue -> Hue"),
    "near2": ("none", "BoxItem + Piece"), "near4": ("none", "BoxItem + Piece"),
    "meet": ("some none", "no none"), "alongFlat": ("some none", "no none"), "onFlat": ("some none", "no none"),
}


def commands(text: str) -> dict[str, tuple[str, str, int]]:
    return {n: (k, s, int(e)) for k, n, s, e in COMMAND.findall(text)}


def clauses(body: str, indent: int = 2) -> list[str]:
    """The clauses of a body, each as its lines. The clauses of `X in Taken => {` are given one by one."""
    out: list[list[str]] = []
    for line in body.splitlines(keepends=True):
        bare = line.strip()
        if not bare or bare.startswith("//"):
            continue
        deep = len(line) - len(line.lstrip())
        if deep == indent and bare != "}":
            out.append([line])
        else:
            out[-1].append(line)
    flat: list[str] = []
    for lines in out:
        if indent == 2 and lines[0].rstrip().endswith("in Taken => {"):
            flat += clauses("".join(lines[1:-1]), 4)
        else:
            flat.append("".join(lines))
    return flat


def faults(text: str) -> list[tuple[str, str, list[str]]]:
    """(name, mutated model, checks to run to the end)"""
    checks = [n for n, c in commands(text).items() if c[0] == "check"]
    carried: dict[str, list[str]] = {}
    gate_of = dict(REFUSES.findall(text))
    for name, by in re.findall(r"^pred Breach_(\w+) \{.*?refusing = (\w+)", text, re.M):
        carried.setdefault(gate_of[by], []).append(name)
    accepting = [n for n in checks if n.endswith("AreAccepted")]
    made: list[tuple[str, str, list[str]]] = []

    def once(old: str, new: str) -> str:
        if text.count(old) != 1:
            raise SystemExit(f"mutants: not once in the model: {old!r}")
        return text.replace(old, new)

    for pattern in (GATE, TOOL):
        for found in pattern.finditer(text):
            for number, clause in enumerate(clauses(found[2]), 1):
                changed = found[0].replace(clause, re.match(r" *", clause)[0] + "no none\n", 1)
                made.append((f"clause {found[1]}.{number}", once(found[0], changed), []))
    for found in GATE.finditer(text):
        made.append((f"blind {found[1]}", once(found[0], f"pred {found[1]} {{ no none }}\n"), carried.get(found[1], [])))
        made.append((f"refuses {found[1]}", once(found[0], f"pred {found[1]} {{ some none }}\n"), accepting))
        accepting = []
    kinds = []
    for head in re.findall(r"^(?:abstract )?sig ([\w, ]+?)(?: extends \w+| in [\w +]+)? \{", text, re.M):
        kinds += [k.strip() for k in head.split(",")]
    for kind in kinds:
        if kind in ("Pos", "Raster", "Assumption", "Gate", "Vision", "Taken"):
            continue
        made.append((f"only-one {kind}", once("some Ok <=> no refusing", f"some Ok <=> (no refusing and lone {kind})"), []))
    for name, bodies in GEOMETRY.items():
        found = re.search(rf"^((?:fun|pred) {name}\b[^{{\n]*) \{{(?: [^\n]* \}}\n|\n.*?^\}}\n)", text, re.M | re.S)
        if not found:
            raise SystemExit(f"mutants: no function {name}")
        for label, body in zip(("nothing", "everything" if bodies[1] != "s" else "unchanged"), bodies):
            made.append((f"geometry {name} gives {label}", once(found[0], f"{found[1]} {{ {body} }}\n"), []))
    return made


def only(text: str, names: list[str]) -> str:
    """The model with the commands of `names` and no others."""
    return COMMAND.sub(lambda m: m[0] if m[2] in names else "", text)


def run(alloy: str, text: str, timeout: int) -> tuple[dict[str, str], float]:
    """Outcomes of all commands in `text`, and the seconds they took together."""
    with tempfile.TemporaryDirectory(prefix="tympan-mutants-") as folder:
        model, out = Path(folder) / "M.als", Path(folder) / "out"
        model.write_text(text, encoding="utf-8")
        start = time.monotonic()
        try:
            proc = subprocess.run([alloy, "exec", "-f", "-s", SOLVER, "-t", "none", "-o", str(out), "-c", "*", str(model)],
                                  capture_output=True, text=True, check=False, timeout=timeout)
        except subprocess.TimeoutExpired:
            return {}, time.monotonic() - start
        took = time.monotonic() - start
        receipt = out / "receipt.json"
        if not receipt.is_file():
            raise SystemExit(f"mutants: Alloy gave no receipt:\n{(proc.stdout + proc.stderr)[:1500]}")
        ran = json.loads(receipt.read_text(encoding="utf-8"))["commands"]
        return {n: "SAT" if c.get("solution") else "UNSAT" for n, c in ran.items()}, took


def problems(record: dict, text: str) -> list[str]:
    """What is wrong with the record, without running anything."""
    out = []
    if record.get("model_sha256") != hashlib.sha256(text.encode()).hexdigest():
        out.append("the model has changed since mutants.py ran on it")
    now = commands(text)
    if {n: c["scope"] for n, c in record.get("commands", {}).items()} != {n: c[1] for n, c in now.items()}:
        out.append("the commands or their scopes are not those that ran")
    for name, c in record.get("commands", {}).items():
        if name in now and c["outcome"] != ("SAT" if now[name][2] else "UNSAT"):
            out.append(f"{name} did not answer as the model expects")
    if [f[0] for f in faults(text)] != list(record.get("faults", {})):
        out.append("the faults are not those the model gives")
    seen = {c for red in record.get("faults", {}).values() for c in red}
    blind = [n for n, c in now.items() if c[0] == "check" and n not in seen]
    if blind:
        out.append(f"no fault turns these checks red: {', '.join(blind)}")
    survived = sorted(n for n, red in record.get("faults", {}).items() if not red)
    if survived != sorted(record.get("survivors", {})):
        out.append("the survivors are not those that are explained")
    if "not explained" in record.get("survivors", {}).values():
        out.append("a survivor has no explanation")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--only", default="", help="only faults whose name matches")
    parser.add_argument("--keep", action="store_true", help="keep the results the record has for the same mutated text")
    parser.add_argument("--timeout", type=int, default=1800)
    parser.add_argument("--jobs", type=int, default=1, help="faults tried at once")
    args = parser.parse_args()
    text = MODEL.read_text(encoding="utf-8")
    record = json.loads(RECORD.read_text(encoding="utf-8")) if RECORD.is_file() else {}
    if args.check:
        wrong = problems(record, text)
        for line in wrong:
            print(f"mutants: {line}", file=sys.stderr)
        if not wrong:
            print(f"mutants.json ok: {len(record['faults'])} faults, {len(record['survivors'])} explained survivors")
        return 1 if wrong else 0

    alloy = os.environ.get("ALLOY") or shutil.which("alloy")
    if not alloy:
        sys.exit("mutants: no Alloy: set ALLOY or put `alloy` on PATH")
    known = record.get("runs", {}) if args.keep else {}
    runs: dict[str, str] = {}

    def outcome(mutated: str, names: list[str]) -> dict[str, str]:
        """Outcome of some commands on a text. Comments do not count for what is known already."""
        bare = re.sub(r"^\s*//.*\n|\s+//.*$", "", mutated, flags=re.M)
        keys = {n: hashlib.sha256((only(bare, [n])).encode()).hexdigest()[:16] for n in names}
        missing = [n for n in names if keys[n] not in known]
        if missing:
            got, _ = run(alloy, only(mutated, missing), args.timeout)
            known.update({keys[n]: got.get(n, "no answer") for n in missing})
        runs.update({keys[n]: known[keys[n]] for n in names})
        return {n: known[keys[n]] for n in names}

    now = commands(text)
    checks = [n for n, c in now.items() if c[0] == "check"]
    last: dict[str, list[str]] = {}
    unanswered: dict[str, list[str]] = {}

    def attempt(fault: tuple[str, str, list[str]]) -> tuple[str, list[str]]:
        name, mutated, whole = fault
        found = outcome(mutated, whole) if whole else {}
        red = [n for n, o in found.items() if o == "SAT"]
        if not red:
            about = re.sub(r"\.\d+$", "", name.split()[1])
            first = list(last.get(about, []))
            for check in first + [n for n in checks if n not in first]:
                if check in whole:
                    continue
                found.update(outcome(mutated, [check]))
                if found[check] == "SAT":
                    red = [check]
                    if check not in last.setdefault(about, []):
                        last[about].insert(0, check)
                    break
        late = [n for n, o in found.items() if o == "no answer"]
        if late and not red:
            unanswered[name] = late
        print(f"  {name:44} {', '.join(red) or 'SURVIVES'}{' (no answer: ' + ', '.join(late) + ')' if late else ''}", flush=True)
        return name, red

    with ThreadPoolExecutor(args.jobs) as pool:
        table = dict(pool.map(attempt, [f for f in faults(text) if re.search(args.only, f[0])]))
    if args.only:
        return 0
    stands = {}
    for name, (kind, scope, _) in now.items():
        got, took = run(alloy, only(text, [name]), args.timeout)
        stands[name] = {"kind": kind, "scope": scope, "outcome": got.get(name, "no answer"), "seconds": round(took)}
    why = record.get("survivors", {})
    record = {"model_sha256": hashlib.sha256(text.encode()).hexdigest(), "solver": SOLVER, "commands": stands, "faults": table,
              "survivors": {n: why.get(n, "not explained") for n, red in table.items() if not red},
              "unanswered": unanswered, "runs": runs}
    RECORD.write_text(json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for line in problems(record, text):
        print(f"mutants: {line}", file=sys.stderr)
    return 1 if problems(record, text) else 0


if __name__ == "__main__":
    raise SystemExit(main())
