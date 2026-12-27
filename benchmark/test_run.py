"""Offline tests. Set TYMPAN to exercise the complete protocol with local test doubles."""

import json
import os
import re
import runpy
import shutil
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent
RUN = runpy.run_path(str(ROOT / "run"))
ZERO = {name: 0 for name, _, _ in RUN["ITEMS"]}
TYMPAN = os.environ.get("TYMPAN")


class Benchmark(unittest.TestCase):
    def test_briefs(self):
        cases = RUN["briefs"](False)
        self.assertEqual(len(cases), 40)
        self.assertEqual(len({p.read_text().splitlines()[0] for p, _ in cases}), 40)
        for size, total, held in [
            ("small", 13, 4),
            ("medium", 14, 5),
            ("large", 13, 4),
        ]:
            split = [flag for p, flag in cases if p.name.startswith(size)]
            self.assertEqual((len(split), sum(split)), (total, held))
        for path, _ in cases:
            text = path.read_text()
            for heading in [
                "**Shape:**",
                "**Alt text:**",
                "## Reading order",
                "## A good rendering",
            ]:
                self.assertIn(heading, text, path.name)
            self.assertNotRegex(text, r"`|\b(?:id|grid|hue|color|colour)\b")
        self.assertEqual(
            RUN["briefs"](True), [(p, False) for p, held in cases if not held]
        )

    def test_counts(self):
        self.assertEqual(len(ZERO), 21)
        for bad in [
            {},
            ZERO | {"bends": True},
            ZERO | {"bends": -1},
            ZERO | {"x": 0},
            ZERO | {"fork": 1.0},
        ]:
            with self.assertRaises(ValueError):
                RUN["validate_counts"](bad)

    def test_agreement_matches_counts_within_each_figure(self):
        owner = {"a": ZERO | {"fork": 3}, "b": ZERO}
        reader = {"a": ZERO | {"fork": 1}, "b": ZERO | {"fork": 2}}
        agreement = RUN["agreement"](owner, reader)
        self.assertEqual(
            agreement["fork"],
            {"agreed": 1, "missed": 2, "false": 2, "exact_figures": 0},
        )
        self.assertEqual(agreement["bends"]["exact_figures"], 2)

    def test_summary_denominators(self):
        failed = {"checks": 10, "ok": False}
        counts = RUN["summary"](
            [
                failed,
                {"checks": 1, "ok": True, "defects": 2},
                {"checks": 4, "ok": True, "defects": 0},
            ]
        )
        self.assertEqual(counts["first_pass_share"], 1 / 3)
        self.assertEqual(counts["median_rounds_to_ok"], 2.5)
        self.assertEqual(counts["defect_free_share"], 0.5)
        empty = RUN["summary"]([failed])
        self.assertIsNone(empty["median_rounds_to_ok"])
        self.assertIsNone(empty["defect_free_share"])


# These programs exercise the command boundary, not the quality of the drawings.
AUTHOR = """
import json, subprocess, sys
from pathlib import Path
prompt = sys.stdin.read()
assert 'Tympan' in prompt and prompt.count('## A good rendering') == 1
assert not Path('figure.toml').exists()
source = Path('figure.toml')
def check():
    return subprocess.run(['tympan', 'check', 'figure.toml'], capture_output=True)
source.write_text('broken')
if 'Choosing a festival hat' in prompt:
    for i in range(10):
        assert not json.loads(check().stdout)['ok']
else:
    if 'From slate to sign' in prompt:
        assert not json.loads(check().stdout)['ok']
    source.write_text('[figure]\\nareas = "one"\\n[box.one]\\nlabel = "Draft"')
    assert json.loads(check().stdout)['ok']
    source.write_text('not the passed version')
assert not check().stdout
"""

READER = """
import json, re, sys
from pathlib import Path
assert list(Path.cwd().iterdir()) == [Path.cwd() / 'figure.png']
assert Path('figure.png').read_bytes().startswith(b'\\x89PNG')
rubric = sys.stdin.read()
assert rubric == Path(sys.argv[1]).read_text()
counts = dict.fromkeys(re.findall(r'^- \\*\\*(\\w+)\\*\\*:', rubric, re.MULTILINE), 0)
counts['crossings'] = 3
counts['bends'] = 1
print(json.dumps(counts))
"""


@unittest.skipUnless(TYMPAN, "set TYMPAN to a release binary for end-to-end tests")
class CommandProtocol(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.bench = self.root / "benchmark"
        self.work = self.root / "target/benchmark"
        shutil.copytree(ROOT, self.bench, ignore=shutil.ignore_patterns("results"))
        (self.root / "gallery").symlink_to(ROOT.parent / "gallery")
        (self.root / "author.py").write_text(AUTHOR)
        (self.root / "reader.py").write_text(READER)
        self.author = f"{sys.executable} {self.root}/author.py"
        self.reader = f"{sys.executable} {self.root}/reader.py {self.bench}/rubric.md"

    def command(self, *args, success=True):
        result = subprocess.run(
            [self.bench / "run", "--tympan", TYMPAN, *args],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode == 0, success, result.stderr)
        return result

    def test_tuning_never_opens_held_out_content(self):
        for name in (self.bench / "held-out.txt").read_text().splitlines():
            brief = self.bench / "briefs" / name
            brief.unlink()
            brief.symlink_to(self.root / "does-not-exist")
        self.command("--tuning", "--agent", self.author)
        rows = RUN["load"](self.work / "tuning/attempts.json")["figures"]
        self.assertEqual(len(rows), 27)
        self.assertFalse(any(row["held_out"] for row in rows))
        self.assertFalse((self.bench / "results").exists())

    def test_prepare_author_calibrate_and_read(self):
        self.command("--prepare")
        owner = self.work / "owner"
        page = (owner / "index.html").read_text()
        packet = json.loads(re.search(r'= (\{"packet": .*\});', page)[1])
        self.assertEqual(packet["packet"], RUN["packet_id"](owner))
        self.assertEqual(packet["rubric"], RUN["RUBRIC"])
        self.assertEqual(len({p.read_bytes() for p in owner.glob("*.png")}), 30)
        for image in packet["images"]:
            png = (owner / image).read_bytes()
            self.assertEqual(int.from_bytes(png[16:20]), 830)
            self.assertNotIn(b"eXIf", png)
        self.command("--agent", self.author)
        folder = self.work / "full"
        self.assertEqual(len(list(folder.glob("*/round-*/report.json"))), 50)
        draft = folder / "small-01-slate/round-02/figure.toml"
        self.assertIn("Draft", draft.read_text())
        self.assertFalse((self.bench / "results").exists())
        marks = self.root / "marks.json"
        args = ["--reader", self.reader, "--marks", marks]
        complete = {image: ZERO for image in packet["images"]}
        for key, values in [(packet["packet"], {}), ("wrong packet", complete)]:
            RUN["save"](marks, {"packet": key, "marks": values})
            self.command(*args, success=False)
            self.assertFalse((self.bench / "results").exists())
        RUN["save"](marks, {"packet": packet["packet"], "marks": complete})
        self.command(*args)
        (output,) = (self.bench / "results").glob("*.json")
        result = RUN["load"](output)
        self.assertEqual(result["metrics"]["held_out"]["ok"], 12)
        self.assertEqual(result["metrics"]["all"]["first_passes"], 38)
        self.assertEqual(result["metrics"]["all"]["defects"], 39)
        self.assertEqual(result["calibration"]["agreement"]["bends"]["false"], 30)
        self.command(*args, success=False)


if __name__ == "__main__":
    unittest.main()
