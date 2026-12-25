---
rfc: "2026-12-25-accepted-warnings"
title: "Accepting a warning, and a report that says what was excused"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-25
updated: 2026-12-25
issue: https://github.com/tympan-dev/tympan/issues/319
milestone: "0.3.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Accepting a warning, and a report that says what was excused

## Summary and motivation

An `[[allow]]` may name a warning. A warning so named is **excused**: it no longer counts as a
warning, so `--deny-warnings` passes, and it is still in the report, in a new list, with the
reason the author gave. An excused geometry finding is listed there too, which it is not today.

The evidence is the first use of 0.2.0 on real figures. One of them has crossings that no
rearrangement removes, and that the author means. `[[allow]]` takes only G001 to G009 (S015
otherwise), so that figure can never pass `--deny-warnings`, and a gate built on it cannot be
used. The author's other way is to read the JSON and keep a list of expected warnings outside the
figure, where nothing keeps the list true.

The same look found a second thing. A figure with a used `[[allow]]` for G003 reports
`"ok": true, "diagnostics": []` and nothing else: the report alone does not say that a fault was
excused. Hard rule 1 asks that an exception be declared in the source with a reason. A reader of
the report should not have to open the source to learn that there is one.

Outside this decision: an exception in a kit (`tympan kit check` has no figure to hold one), in
a sequence (which takes no `[[allow]]`), a switch that turns a code off for a whole figure, and
any command-line way to accept a finding.

An issue alone is not enough because this changes the source format, the report and what
`--deny-warnings` means, and it touches decision D4 and hard rule 1.

## Observable behaviour

```toml
[figure]
alt = "Flour goes to the mixer and water to the oven; the two lines cross."
areas = """
flour  water
oven   mixer
"""

[box.flour]
label = "Flour"
[box.water]
label = "Water"
[box.oven]
label = "Steam oven"
[box.mixer]
label = "Mixer"

[[edge]]
from = "flour"
to = "mixer"
[[edge]]
from = "water"
to = "oven"

[[allow]]
code = "W001"
items = ["flour>mixer", "water>oven"]
reason = "Each ingredient goes to the far machine; the crossing says so."
```

```console
$ tympan check figure.toml --format text --deny-warnings
figure.toml: ok, 0 error(s), 0 warning(s), 1 excused, canvas 222 x 212

excused W001 edges-cross at figure.toml:17:1
  'flour>mixer' and 'water>oven' cross.
  reason: Each ingredient goes to the far machine; the crossing says so.
$ echo $?
0
```

(The ids are those of [an edge named by its ends](2026-12-25-edge-ids.md). Until that lands they
read `edge[0]` and `edge[1]`.)

In JSON the report gains two keys, both always present:

```json
{ "ok": true,
  "counts": { "error": 0, "warning": 0, "excused": 1 },
  "diagnostics": [],
  "excused": [
    { "code": "W001", "slug": "edges-cross", "severity": "warning",
      "message": "'flour>mixer' and 'water>oven' cross.",
      "subjects": [ { "id": "flour>mixer", "...": "as in a diagnostic" }, { "id": "water>oven" } ],
      "measurements": {},
      "allow": { "index": 0, "line": 24, "reason": "Each ingredient goes to the far machine; the crossing says so." } } ] }
```

`severity` is what the finding would have been. An entry has no `fixes`.

**The rules.**

1. **By name.** `code` is one code. `items` names all the subjects of the finding, in any order:
   the ids that the finding's `subjects` give, and a subject with no id by its `path`
   (`colors.sun`, `figure.target.width_px`). Its length therefore follows from the code: three for
   W003, one or two for the others. Another number is S015, and the message says how many the code
   takes and what they are. There is no wildcard and no way to name a code alone.
2. **With a reason.** `reason` is required and not empty (S015), as today.
3. **It stays true.** An `[[allow]]` that matches no finding is A001, an error, as today. So an
   excused crossing that a later edit removes fails the run until the allow is taken out, and an
   allow cannot be written ahead of time.
4. **It stays in sight.** What is excused is in `excused`, in `counts.excused` and in the text
   report's first line and body. Nothing is dropped.
5. **Every finding about its items.** An allow excuses each finding of its code about exactly
   its items: two edges that cross twice are excused by one allow, and `excused` holds what the
   report would have held for them.
6. **`ok` does not change its meaning.** A warning never made a report not `ok`, so excusing one
   cannot make a wrong `ok`. `--deny-warnings` fails the run when `counts.warning` is above
   zero; excused findings are not counted there.
7. **Never offered.** No fix writes an `[[allow]]` (the diagnostics RFC, "Never offered"). The
   catalogue text of a warning may say that it can be accepted. And a fix whose application would
   leave an allow unused (A001) is not a fix and is not offered, whether the allow is for a
   geometry code or a warning.
8. **Warnings are judged only where they are given**: for a figure with no error. In a run with
   errors an allow for a warning is neither used nor A001.

**Judged by the figure alone.** An allow for a warning is judged against what the figure says by
itself: without sizes from the command line, and over all themes of the kit. So the same source
never gets A001 in one run and not in another. A W005 is then in `excused` at any `--width`, and
the W014 of that width is given as always and counts for `--deny-warnings`. A warning that is
past the number a report shows is excused all the same, and an excused one takes no place among
those shown, so that it hides no other.

**Which warnings.** A warning can be accepted when it depends only on the source, the kit and
the theme. One that depends on a size given on the command line cannot: the remedy is the
export, and an allow would be unused at another size. So W014 can be accepted where it comes from
the figure's own `target.width_px` and not where it comes from `--width`, and W009 for the
hidden points of a scatter chart and not for points that share a column of pixels at the width
drawn. An allow for one of those is S015, and the message says why. The pull request adds a
table to `docs/spec/figure.md` with every W code, whether it can be accepted and what its items
are, and a fixture for each that can.

**Themes.** Some warnings are about colour and differ by theme (W002, W008, W011). An allow for
one is used when the warning arises in **any** theme of the kit, so that a figure drawn with
`--themes light,dark` is not `ok` in one and A001 in the other. The entry in `excused` appears
in the report of each theme where the warning arises.

**Excused geometry findings.** A used allow for a G code is listed in `excused` with the
finding's message, subjects and measurements, as if it had been reported. Nothing else about G
allows changes.

## Proof obligations

**No kernel change and no new theorem.** `Allow`, `check` and `crossings` are as they are; the
kernel RFC's "`Allow` does not apply" to crossings still holds inside the kernel.

- Warnings are computed outside the kernel today, or by `crossings`, which is tested only
  (#33 proves its totality). The engine matches an allow for a W code against the warnings it has
  computed, after they are computed. That matching, the A001 it raises for an unused W allow and
  the rule for themes are **tested, not proved**.
- The engine hands the kernel only the allows for G codes, as today.
- The excused G findings are found by running the proved `check` a second time on the same
  admitted scene with no allows, and taking the findings that the first run did not give. By
  `check_complete` and `check_exact` those are exactly the violations that an allow excuses, with
  the amounts the checker computed. The list is the checker's own output; that the engine takes
  the difference rightly is tested. The second run is made only for a figure that has an allow for
  a G code.

The catalogue entry of A001 says that the kernel is proved to miss no unused allow. That is true
of allows for G codes; the entry is widened to say so, with its meaning unchanged (hard rule 7).

Mutants of the engine, each to be killed by a test: an allow matched on the code alone; matched
on some of the items; an unused allow for a W code not reported; an excused warning left out of
`excused`; `--deny-warnings` counting excused warnings; a colour warning excused in one theme
and A001 in the other.

## Design and boundaries

- `tympan-source`: `code` takes W codes; S015's message. `schema/figure-v1.json` and
  `docs/spec/figure.md` follow.
- `tympan-model`: an allow carries its code as written; the report types gain `excused` and
  `counts.excused`.
- `tympan-engine`: the matching, the second `check`, A001 for W allows, both report formats.
- `tympan-kernel`, `tympan-layout`, `tympan-chart`, `tympan-export`: unchanged.

`tympan.report/v1` gains two keys and loses none (P18). A chart's `[[allow]]` takes its W codes
by the same rules, with the item names the charts RFC gives.

## Compatibility and reversibility

A figure that is `ok` today is `ok` with the same drawing; no output byte changes. A figure with
a G allow now also lists it under `excused`. A consumer that reads `diagnostics` sees what it saw.
A scripted `--deny-warnings` run changes only for figures that add an allow for a warning.

Before figures use it, undoing this is a revert. After, taking W codes out of `[[allow]]` would
need a named diagnostic whose fix removes the table (P18), and gates would lose the use above.
The `excused` list can stay either way.

## Alternatives

- **Leave it.** The gate cannot use `--deny-warnings` on a figure whose warning is meant, and
  the list of expected warnings lives outside the figure with no A001 to keep it true.
- **A flag, `--allow W001`, or a table that turns a code off.** It excuses findings nobody
  looked at, including the next crossing an edit makes. Declined.
- **A second table, `[[accept]]`.** Two tables for one idea: a finding that is meant, named, with
  a reason, and refused when stale.
- **Demote instead of excuse** (a third severity, `note`). The count a gate reads would still be
  split in two, and the reason would have nowhere to go.

What would change the choice: a warning that authors excuse by habit rather than by looking. The
`excused` list makes that visible; the answer would be to mend the warning, not to remove this.

## Evidence and rollout

Two pull requests, each gated on its own:

1. `excused` and `counts.excused` in both report formats, filled for allows of G codes by the
   second `check`. Fixture: the committed `examples/overrides/allow.toml` reports its G003 under
   `excused` with the distance it has today without the allow.
2. W codes in `[[allow]]`: matching, A001, the theme rule, the codes that cannot be accepted, the
   table in `docs/spec/figure.md`, `tympan explain` for S015 and A001, the guide's line on
   `[[allow]]`, the CHANGELOG. Fixtures that pass and that are refused for each code that can be
   accepted, and one for each mutant above.

The finish line: a figure with a meant crossing passes `--deny-warnings`, says so in its report,
and fails again when the crossing goes away.

## Unresolved questions

None.

## Decision log

- 2026-12-25: Accepted under the owner's delegation, from questions of the implementation:
  `items` names all subjects of the finding, so W003 takes three; a fix that leaves an allow
  unused is not offered, for geometry codes too; an allow for a warning is judged without sizes
  from the command line and over all themes.
- 2026-12-25: Drafted from the first report of real use of 0.2.0, and accepted under the owner's
  delegation the same day. Decided at acceptance: the same table and not a second one; items are
  the finding's own subjects; an unused allow for a warning is an error like any other; a colour
  warning is judged over all themes; warnings that come from a command-line size cannot be
  accepted; excused geometry findings are listed too, by a second run of the proved checker
  rather than by a change to it.
