#!/usr/bin/env python3
"""Controls of TympanPercept.als: each puts one repaired defect back, and a check has to see it.

Every control is a change of the model's text and the check that has to find a counterexample then, at
the scope the check has in the model. That the same check finds none without the change is in
`bounded.json`. The list is chosen by hand, one or more for each repaired finding of #549. It is not a
sweep: what no control here touches is not shown to matter.

  controls.py           run them (ALLOY: the Alloy 6.2 command line) and write controls.json
  controls.py --check   compare controls.json with the model and run nothing
"""
from __future__ import annotations

import argparse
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
MODEL = HERE / "TympanPercept.als"
RECORD = HERE / "controls.json"
SOLVER = "glucose"
COMMAND = re.compile(r"^(check|run) (\w+) for (.+) expect ([01])$", re.M)

OK = "some Ok <=> no refusing"
# name: (text of the model, what stands there instead, check)
CONTROLS = {
    "no gate keeps lines off the words of a box": (
        "  all i: BoxItem, k: Curve.(pieces + head), r: Raster | not meet[i.tx[r], i.ty[r], k.x[r], k.y[r]]\n",
        "", "A1_NothingOverlaid"),
    "a zone may be painted after the boxes": (
        "  all n: ZoneItem, k: Ink - ZoneInk | n.ink.z in k.z.^(pos/prev)\n", "", "A1_NothingBuried"),
    "lines may be painted under boxes": (
        "  LinesOverBoxes in Taken => all b: BoxInk, k: Piece + HeadInk | k.z in b.z.^(pos/next)\n",
        "", "A2_OneHeadToALine"),
    "the report listens to one gate only": (OK, "some Ok <=> Covered not in refusing", "A2_Boxes"),
    "every figure with a zone is refused": (OK, "some Ok <=> (no refusing and no Zone)", "A0_RoomyZonesAreAccepted"),
    "every figure with two boxes is refused": (OK, "some Ok <=> (no refusing and lone Entity)", "A0_RoomyBoxesAreAccepted"),
    "every figure with a line is refused": (OK, "some Ok <=> (no refusing and no Connector)", "A0_RoomyLinesAreAccepted"),
    "every figure with a label is refused": (OK, "some Ok <=> (no refusing and no Note)", "A0_RoomyLabelsAreAccepted"),
    "an offer below the floor is taken": ("  Kit.floor in Offer.least.*(pos/prev)\n", "", "A4_ShownIsLegible"),
    "flat lines may lie on each other": (
        "  all disj c, d: Curve, p: c.pieces, q: d.pieces, r: Raster | not alongFlat[p, q, r]\n", "", "A1_LinesPart"),
    "a line may run back along itself or end on itself": (
        "  all c: Curve, disj p, q: c.pieces, r: Raster | not alongFlat[p, q, r]\n"
        "  all c: Curve, disj p, q: c.pieces, r: Raster | no s: p.(start + end)[r] | onFlat[s, q, r]\n", "", "A2_ThreeEdges"),
}


def scopes(text: str) -> dict[str, str]:
    return {n: s for _, n, s, _ in COMMAND.findall(text)}


def changed(text: str, name: str) -> str:
    """The model with one control in it and no command but the check it is for."""
    old, new, check = CONTROLS[name]
    if text.count(old) != 1:
        raise SystemExit(f"controls: not once in the model: {old!r}")
    return COMMAND.sub(lambda m: m[0] if m[2] == check else "", text.replace(old, new))


def problems(record: dict, text: str) -> list[str]:
    """What is wrong with the record, without running anything."""
    out = []
    if record.get("model_sha256") != hashlib.sha256(text.encode()).hexdigest():
        out.append("the model has changed since controls.py ran on it")
    ran = record.get("controls", {})
    if list(ran) != list(CONTROLS):
        out.append("the controls are not those of controls.py")
        return out
    now = scopes(text)
    for name, c in ran.items():
        if c["check"] != CONTROLS[name][2] or c["scope"] != now.get(c["check"]):
            out.append(f"'{name}' ran on another check or in another scope")
        if c["outcome"] != "SAT":
            out.append(f"'{name}' was not seen by {c['check']}")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--timeout", type=int, default=900, help="seconds for each")
    args = parser.parse_args()
    text = MODEL.read_text(encoding="utf-8")
    if not args.check:
        alloy = os.environ.get("ALLOY") or shutil.which("alloy")
        if not alloy:
            sys.exit("controls: no Alloy: set ALLOY or put `alloy` on PATH")
        ran = {}
        for name, (_, _, check) in CONTROLS.items():
            with tempfile.TemporaryDirectory(prefix="tympan-controls-") as folder:
                model, out = Path(folder) / "M.als", Path(folder) / "out"
                model.write_text(changed(text, name), encoding="utf-8")
                start = time.monotonic()
                outcome = "no answer"
                try:
                    subprocess.run([alloy, "exec", "-f", "-s", SOLVER, "-t", "none", "-o", str(out), "-c", check, str(model)],
                                   capture_output=True, check=False, timeout=args.timeout)
                    receipt = json.loads((out / "receipt.json").read_text(encoding="utf-8"))
                    outcome = "SAT" if receipt["commands"][check].get("solution") else "UNSAT"
                except (subprocess.TimeoutExpired, FileNotFoundError):
                    pass
                took = round(time.monotonic() - start, 1)
            ran[name] = {"check": check, "scope": scopes(text)[check], "outcome": outcome, "seconds": took}
            print(f"  {check:28} {outcome:6} {took:6}s  {name}", flush=True)
        record = {"model_sha256": hashlib.sha256(text.encode()).hexdigest(), "solver": SOLVER, "controls": ran}
        RECORD.write_text(json.dumps(record, indent=1) + "\n", encoding="utf-8")
    wrong = problems(json.loads(RECORD.read_text(encoding="utf-8")), text)
    for line in wrong:
        print(f"controls: {line}", file=sys.stderr)
    if not wrong:
        print(f"controls.json ok: {len(CONTROLS)} controls seen")
    return 1 if wrong else 0


if __name__ == "__main__":
    raise SystemExit(main())
