---
rfc: "2026-12-27-the-figure-in-words"
title: "The figure in words, in every report"
status: accepted
implementation: not-started
authors:
  - fable
  - gemini-carbon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/386
milestone: "0.5.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: The figure in words, in every report

## Summary and motivation

**Decision.** Every `check` report carries a `reading`: the figure as it was placed, put in
words. It is made from the placed scene, not from the source. It is in the JSON and in the text
report always, not on request; its text form is short. It describes and never judges.

**Problem.** No rule can know what the author meant. An edge with `from` and `to` the wrong
way round, a box outside the container meant to hold it, a way back that runs above where
below was meant: each is sound and clean. An agent that sees no picture has only numbers to
hold against its intent, and the `alt`, which the author wrote and nothing derives.

**Evidence.**

- **Ran.** Four boxes whose flow I wrote from right to left, with one headless line, passed
  with one W001. Nothing in the report says which way the figure reads.
- **Ran.** `check --geometry` for the figure below gives `{'id': 'proof>intake', 'points':
  [[235, 78], [235, 119], [78, 119], [78, 78]]}`. That the line leaves "Proof" at the bottom
  and returns under the row must be worked out from four points and two rectangles.
- **Read.** The report's keys are `schema`, `tympan`, `ok`, `figure`, `kit`, `canvas`,
  `counts`, `diagnostics`, `excused`, `artifacts`, `contrast`, and by option `geometry`,
  `plan`, `changes`, `frames`. None says in words what stands where.
- **In the review** both critics signed it as always on, not on request.

**Outside.** Findings: a fault of reading belongs to a reading rule. The MCP server, which
only passes this on. Generated prose: the reading is assembled from fixed phrases.

## Observable behaviour

```toml print.toml
[figure]
areas = """
intake  proof  press
.       .      paper
"""
[box]
intake = { label = "Orders" }
proof = { label = "Proof" }
press = { label = "Press" }
paper = { label = "Paper", symbol = "store" }
[[edge]]
from = "intake"
to = "proof"
label = "files"
[[edge]]
from = "proof"
to = "press"
[[edge]]
from = "paper"
to = "press"
[[edge]]
from = "proof"
to = "intake"
label = "needs changes"
lane = "below"
```

Today (**ran**): `print.toml: ok, 0 error(s), 0 warning(s), canvas 476 x 212`, then the
contrast line. Proposed, after it:

```console
reading:
  row 1, left to right: Orders, Proof, Press
  row 2: Paper, under Press
  Orders -> Proof "files", straight
  Proof -> Press, straight
  Paper -> Press, straight up
  Proof -> Orders "needs changes", round below the row
  2 of 4 lines run right or down; 0 cross
```

```json
{ "reading": {
    "rows": [["intake", "proof", "press"], ["paper"]], "groups": [],
    "lines": [ { "id": "proof>intake", "from": "proof", "to": "intake", "leaves": "s",
        "enters": "s", "legs": 3, "way": "below", "heads": ["none", "triangle"] } ],
    "flow": { "most": "right", "with": 2, "against": 2 }, "crossings": 0, "alone": [] } }
```

- **Boxes** are named by label, without its marks (`` ` ``, `**`, `*`), with the id where two labels
  are equal. They are read in rows
  as placed, by the middles of their rectangles, left to right. A spanning box is named in its
  first row with "spans 2 rows".
- **Groups.** "Bee yard holds: Hives, Full frames", from the scene's parents: a box that is
  not inside is not listed inside.
- **Lines.** From, to, label, and the way: `straight`, `one bend`, `round above`, `round
  below`, `round left`, `round right`, `loop`, or the count of legs. Heads are said when not
  the default ("no heads", "heads at both ends"). A shared stem is one sentence: "Seed library
  -> Vegetables, Herbs, Flowers, one stem". Then the totals, as in the last line above.
- **Short.** At most 12 lines after `reading:`. Past that, rows and groups are kept and lines
  are counted ("23 lines; 2 round below, 1 loop; --format json lists them"); a line that is not
  straight or runs against the flow is still named, to the limit.
- **Sequences**: "5 lifelines, left to right: ...; 9 messages; frames: opt, alt". **Charts,
  timelines and keys**: kind (heat maps included, `#331`), series or lanes, and the range of each
  axis; a chart inside a diagram (`#232`) appears in its row with that short summary, and `[[key]]`
  swatches (`#332`) are excluded from `rows`, `groups` and `alone`.
- A failed figure with a scene has a reading; without a scene it is `null`. `render` prints
  the same report and so the same reading.

## Proof obligations

None. No kernel function changes, and no verdict depends on the reading. Tested instead, in
`tests/audit`, over the gallery and fixtures, by a second routine written apart: the side a
line is said to leave is the side its first segment touches; the order of a row is the order
of the rectangles' middles; a group lists exactly the scene's children.

## Design and boundaries

- **`tympan-engine`**: a module `words.rs` (the name `reading` is left to the reading rules)
  with `fn words(figure: &Figure, placed: &Placed) -> Reading`: pure, in integers,
  deterministic. It reads `pipeline::routes(placed)`, the scene's items and parents,
  `placed.drawing().ops` (`OpKind::Head` and `OpKind::Polygon`) for the heads drawn on each edge,
  and `figure` for labels and ids. The facts it needs of a route (side, legs, way, direction) live
  in one small module that the reading rules use too, so that a rule and the reading cannot
  say different things of one line.
- **`tympan-model`**: `Reading` beside `Report` in `diag.rs`; `Report` gains `reading`;
  `schema/report-v1.json` gains the key. The schema only gains keys (P18).
- **`tympan`**: `human.rs` prints the text form after the contrast line, before diagnostics.
- No stage crate changes. The cost is one pass over the routes; nothing is laid out again.

## Compatibility and reversibility

JSON consumers see one more key. Readers of the text report see up to 13 more lines; a script
that takes the first line is unaffected. The guide's `console` transcripts update with it, raising
`PARTS[0]`'s 270-line cap in `crates/tympan/tests/guide.rs` if this lands before
`2026-12-27-words-wrap.md` removes the gap-pinning recipe, and `tauten-persisted.lock` records the
`diag.rs` addition. No
drawn byte changes. The phrases may be refined before 1.0; the JSON keys may only be added to.
Removing the key would break consumers, which is why this is an RFC and not an issue.

## Alternatives

- **On request (`--reading`).** Less output. It lost: the agent that most needs it is the one
  that does not know to ask, and the cost is a dozen lines.
- **Check the `alt` against the figure.** It would catch a stale `alt`, but nothing
  deterministic compares two pieces of prose. The reading beside the `alt` lets the agent.

## Evidence and rollout

1. **The shared facts** of a route, from `Placed`: one file with tests. The reading rules RFC
   uses the same file; whichever lands first creates it.
2. **`words.rs`, the model types, the JSON key**, with the audit routine.
3. **The text form**, its limit, the guide and its test; then the short forms of other kinds.

Fixtures: the figure above with the exact text; the same with `from` and `to` of the last
edge exchanged, whose reading differs in that one line; one with a container; one of 30 lines.

**Order.** It waits for nothing, and lands before the MCP server.

**Finish line**: the reading is in every `check` report, JSON
and text; it lands before the MCP server; an agent with tools alone does the benchmark with
the same numbers as one that sees the pictures.

## Unresolved questions

None. Twelve lines and labels, until the benchmark shows that agents need more.

## Decision log

- 2026-12-27: drafted from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
