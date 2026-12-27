---
rfc: "2026-12-27-reading-rules"
title: "Reading rules: measured first, blocking by promotion"
status: accepted
implementation: not-started
authors:
  - fable
  - gemini-carbon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/392
milestone: "0.7.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Reading rules: measured first, blocking by promotion

## Summary and motivation

**Decision.**

1. A *reading rule* measures something a careful reader would call wrong and no collision rule
   sees. It reports whenever its measure is over its limit, whether or not the engine knows a
   cure. Each has a new W code and lands as a warning.
2. A rule is **promoted** to blocking, one at a time, when on the benchmark of briefs
   (a) defaults, `tympan fix` or `tympan arrange` remove at least 90 % of its findings with no
   hand edit, and (b) the blind reader calls under 5 % of them false. Both are taken on the
   held-out third, by a reader whose agreement with the owner's marks is recorded.
3. Crossings, the number of hues and the direction of flow never block.
4. The report says `sound` (no geometry error: today's `ok`) and `clean` (sound, and no
   finding of a reading rule, excused or not). `ok` is: sound, with no unexcused finding of a
   promoted rule.
5. An `[[allow]]` of a reading rule states the measure it accepts; the first line says how
   many were excused; an excused figure is not `clean`.

This is how the critique's rule of order is kept: nothing new blocks until the engine cures
it without the agent thinking.

**Problem.** `ok` certifies that nothing collides. The guide says "`ok` is not the same as
good: look" and "Do open the PNG". Most of what is left to the eye can be measured.

**Evidence.**

- **Ran.** A `document` box "Proofs" above a plain box "Press hall" in one column, one edge
  between them (`proofs.toml`; the full source is in the issue on that shape): `ok, 0 error(s),
  0 warning(s)`. The line leaves the right side of "Proofs", goes round and enters "Press hall"
  from the right (`[148,53] [170,53] [170,145] [148,145]`), though the box stands below.
- **Read.** Why it is silent: W004 is for an edge that goes a long way round "although a tried
  change of its hints draws it far shorter" (`crates/tympan-engine/src/detour.rs`), and W006
  offers "only a move that was tried" (`needless_bends`, `crates/tympan-engine/src/taste.rs`).
  A fault with no known cure has no warning.
- **Ran.** Nine figures written from the guide alone, from a pipeline to 18 nested boxes. Eight
  passed the first `check`; a careful look found a fault in every one. Two had no warning at
  all: a tree with diamonds 370 by 175 and children off their parent's middle, and a box that
  says "OK" drawn 455 wide beside a long neighbour.

**Outside.** Collision rules and the kernel. The cures (`tympan fix`, sizes and shapes, ports,
alignment, `tympan arrange`). The benchmark itself. Tones and weights (the look RFC).

## Observable behaviour

For the figure above, once the first rules land (proposed output):

```console
$ tympan check proofs.toml --format text
proofs.toml: ok, sound, not clean, 0 error(s), 1 warning(s), canvas 198 x 198
warning (a new W code) turns-away at proofs.toml:9:1
  'proofs>press' leaves 'proofs' on the right, away from 'press', which stands below it:
  3 legs where 1 would do, 136 units for 36. No cure was found.
```

**The first rules.** One issue each. The limits are first values, tuned on the two thirds of
the benchmark that are not held out; each change is recorded.

| Rule | Measure and first limit | Promotion |
|---|---|---|
| More bends than needed | bends beyond the least for the two sides joined; over 0 | may |
| A long way round | length over 1.5 times the distance between its ports, and 100 units more | may |
| Turns away | leaves a side that faces away from its target, or enters one | may |
| Through a stranger | a line inside a container that holds neither of its ends | may |
| Crowded side | two ends on one side under 12 units apart; an in beside an out that are not the two ends of a pair `a>b`, `b>a`; over 3 heads | may |
| Parted pair | `a>b` and `b>a` on different sides of their boxes | may |
| Ragged siblings | tops or lefts of siblings that differ by under a track and are not equal | may |

| Hollow box | words (caption plus symbol) fill under a fifth of a leaf non-`table`, non-`person` box wider than the kit's first quantized width (`96` units); or a diamond wider than 2.2 to 1 | may |
| Fork off its middle | a parent not over the middle of its children; arms over 2 to 1 | may |
| Label sides | labels of level lines in one row on different sides of their lines | may |
| Same edge twice | two edges with the same ends, heads and label | blocks at once |
| Full gap; same words twice; a box alone; an empty quarter; siblings in one track with widths over 2 to 1 | counts | measured only |
| Crossings; hues over 4, or a hue that no `[[key]]` explains; edges against the flow | counts | never |

- **The message** gives the number, the limit and the tried fix, or "No cure was found".
- **JSON.** A diagnostic gains `"blocks"`. The report gains `"sound"` and `"clean"`; `ok`
  keeps its key with the meaning above. `measurements` names the measure and the limit.
- **Exit status.** 0 when `ok`; 1 for an error or an unexcused finding of a promoted rule. In
  `crates/tympan/src/command.rs` (`status`) and `crates/tympan/src/markdown.rs`, when `!report.ok()`
  the status check includes diagnostics with `d.blocks`, mapping blocking `Class::Taste` findings to
  exit status `1` instead of falling through `unwrap_or(2)`.
  `--deny-warnings` keeps its meaning: every unexcused warning fails.
- **Excusing.** An `[[allow]]` of a reading rule has `code`, `items`, `reason` and `max`, in
  the rule's own unit (`max = 3` legs). Without `max` it is refused, with the measured value as
  a tried fix. Above `max` the finding comes back. When the finding is gone the allow is A001,
  as now. `tympan fix` never writes one.
- **First line and persisted lock.** `crates/tympan/src/human.rs` prints `, not clean` after the
  verdict only when `sound && !clean` (leaving clean `ok` lines unchanged so
  `2026-12-27-the-figure-in-words.md` and `docs/guide*.md` transcripts agree); `diag.rs` additions
  (`blocks`, `sound`, `clean`) are recorded in `tauten-persisted.lock`.
- **W004 and W006** mean "a cure was found", and a code is never re-meant (hard rule 7). They
  are retired: not emitted once "A long way round" and "More bends than needed" land, kept in
  the catalogue, and an `[[allow]]` that names one gets the rewrite as a tried fix (P18).

## Proof obligations

None in Lean, on purpose: a limit that moves with the benchmark is not worth a theorem, and
the kernel RFC of the list takes only settled collision rules. A rule owes instead: it is a
pure function of `Figure` and `Placed`, in integers, without float or clock; a second,
independently written oracle agrees with it on generated scenes on a small grid, as for the
kernel's rules; and a fixture pair, one found and one near miss. No rule here can turn a
geometry error into `ok` (hard rule 1). A measure rounds against the figure (hard rule 2).

## Design and boundaries

- **`tympan-engine`**: a module `reading`, one file to a rule, called from `taste::warnings`.
  The cures stay where they are (`taste.rs`, `detour.rs`, `crossing.rs`) and attach their
  tried fixes to the rule's diagnostic.
- **`tympan-model`**: `Diagnostic` gains `blocks`; `Report` gains `sound` and `clean`; an
  allow gains `max`; `Code` gains the codes. **`tympan-source`** reads `max`.
- **`diagnostics.toml` and `catalogue.rs`**: a promoted `W` entry has an optional fourth line
  `promoted = "x.y.z"`, read by `catalogue::promoted(code)`, and
  `crates/tympan-engine/tests/report_catalogue.rs` is updated to permit trailing `"promoted"` on `W`
  tables.
- **The record**: `docs/spec/reading.md`, a table of rule, limit, cure rate, false rate,
  reader agreement and the release of promotion. The gate checks that every `promoted` line
  has its row. The kernel is not touched; allows of reading rules resolve in the engine (P19).

## Compatibility and reversibility

- A rule that lands as a warning changes no `ok` and no exit status; reports gain warnings,
  which `--deny-warnings` users see. `clean` is new.
- A promoted rule makes a figure with that finding stop being `ok`. P18 applies: the release
  notes name the rule, and the finding carries its tried fix where there is one.
- D4 ("taste issues are warnings") is amended: a reading rule is a warning until promoted on
  evidence. P9's exit statuses keep their numbers. Removing a rule retires its code.

## Alternatives

- **`--deny-warnings` as the default now.** One switch. It lost: seven of the nine figures had
  warnings at the first check, most of them crossings, and six edges between two columns of
  three cannot be drawn upright without one. Agents would learn to write `[[allow]]`.
- **A score from 0 to 100.** It hides which fault and cannot be excused with a reason.
- **A vision model as judge in `check`.** Not deterministic, not offline (hard rule 5).

## Evidence and rollout

1. **The frame**: `blocks`, `sound`, `clean`, `max`, the first line, the record and the
   gate's check. No rule yet. Needs nothing else of the list.
2. **Source rules**: same edge twice (blocking), same words twice, a box alone.
3. **Route rules**, a pull request each, each owning its file in `reading/`.
4. **Box and label rules**, likewise. 5. **Figure counts**: crossings, hues, flow, quarters.
6. **Retire W004 and W006.**
7. **Promotions**: each one catalogue line and one row of the record, after the benchmark has
   the two numbers.

**Order.** The frame and the first measures land early, since "Ports per side" reads one of them.
Promotions wait for the benchmark and its measured reader.

**Finish line**: each defect in the two critics' evidence gets its finding; at
the end at most 1 in 10 `ok` figures of the benchmark has a rubric defect.

## Unresolved questions

None. 90 % cured and 5 % false are the thresholds until the benchmark gives a reason to move them.
`ok` stays the name of the blocking verdict, with `clean` beside it, so that scripts keep working.

## Decision log

- 2026-12-27: drafted from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: D4 ("taste issues are warnings") is amended by this RFC with the owner's approval.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
