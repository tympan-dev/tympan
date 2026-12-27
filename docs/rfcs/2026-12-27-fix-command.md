---
rfc: "2026-12-27-fix-command"
title: "A command that applies the fixes"
status: accepted
implementation: not-started
authors:
  - fable
  - gemini-carbon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/385
milestone: "0.5.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: A command that applies the fixes

## Summary and motivation

**Decision.** `tympan fix FIGURE` applies the fixes of a report to the file: one after another, a
full check after each, keeping a fix only when it leaves the figure no worse. It prints what
changed in the form of `check --before`. It never writes an `[[allow]]`.

**Problem.** A report offers fixes that were tried (hard rule 8), each as edits with `path`, `op`,
`line`, `span` and `text`. No command applies them; the guide says so ("no command applies them",
`docs/guide.md`, **read**). An agent must turn each edit into a change of the file by hand.

**Evidence.**

- **Ran.** A figure of 17 boxes in five containers, 15 edges and `target = { width_px = 830 }`
  gave `ok, 0 error(s), 8 warning(s)`. Its W014 fix reads: "Set box.ops.label to ... and
  box.web.label to ... and box.vans.label to ..." and four more, seven edits in seven places. Its
  W006 fix is one more. Applied by hand, both together, the figure has 4 warnings.
- **Ran.** The guide's `broken.toml` (a label wider than a box 180 wide) has two G004 fixes, both
  "tried, ok", and a G002 that follows from the G004. Two edits of the file are needed to know
  which fix reads better.
- **Read.** The applier exists: `fixes::apply(source, edits) -> Option<String>` in
  `crates/tympan-engine/src/fixes.rs` is what the engine uses to try a fix. Only the command and
  the order of application are missing.

**Outside.** No new fix is invented here. No `[[allow]]` is written. Kits are not fixed
(`tympan kit check` reports only). An MCP tool for the same is the MCP server's issue.

An issue alone is not enough: this adds a command, its options, its exit statuses and its output.

## Observable behaviour

```toml broken.toml
[figure]
areas = "desk loan"
[box.desk]
label = "Front desk of the library"
width = 180
[box.loan]
label = "Loan"
[[edge]]
from = "desk"
to = "loan"
```

Today (**ran**; the messages are left out here):

```console
$ tympan check broken.toml --format text
broken.toml: failed, 2 error(s), 0 warning(s), canvas 366 x 128
error G004 label-overflow at broken.toml:5:9
  fix: Set box.desk.width from 180 to 238 (line 5): tried, ok
  fix: Set box.desk.label to "Front desk\nof the library" (line 4): tried, ok
```

With this RFC:

```console
$ tympan fix broken.toml --format text
broken.toml: ok, 0 error(s), 0 warning(s), canvas 424 x 106
applied 1 fix:
  G004 Set box.desk.width from 180 to 238 (line 5)
changes against the file as it was:
  source: box.desk.width 180 -> 238
  canvas: 366 x 128 -> 424 x 106
  ...
```

- **Which fixes.** The diagnostics in the report's order; of each, its first fix; a diagnostic
  with a `cause` is skipped, since its cause is fixed instead. `--code G004` (repeatable) limits
  the run to those codes. `--fix 2` with exactly one `--code` and one such diagnostic takes its
  second fix.
- **No worse.** After a fix the figure is checked again. The fix is kept when the target
  diagnostic's `(code, subjects)` is gone and `(errors, unexcused_blocking_warnings,
  unexcused_warnings)` is strictly lower than before (or, when fixing a parse/layout-stopping `S` or
  `G` error that hid later warnings, `errors` alone is strictly lower and `ok` never changes from
  `true` to `false`). Otherwise
  the file is as it was before that fix, the fix is listed as "not kept" with the two counts, and
  the run goes on with the next diagnostic.
- **The loop.** After a kept fix the report is new, so the run starts again at its first
  diagnostic. It ends when no diagnostic has a fix that is kept, after at most `16` kept fixes (a
  constant cap that needs no `&Figure` on `S`-class parse errors), or once cumulative routing work
  across outer checks reaches `4 * tympan_layout::ROUTING_LIMIT`.
- **The file.** Written once, at the end, and only if something was kept: to a temporary file in
  the same directory, then renamed. `--dry-run` writes nothing and prints the same report with the
  new file text under `fixed_source` in JSON (`null` when unchanged) or as a unified diff in text;
  `Report` in `diag.rs`, `schema/report-v1.json` and `tauten-persisted.lock` gain optional
  `applied`, `not_kept` and `fixed_source` (omitted outside `fix` runs). `-o OUT.toml`
  writes there and leaves the figure alone.
- **The report.** The `tympan.report/v1` of the final figure, with two more keys: `applied`
  (a list of `{code, title, edits}`), `not_kept` (the same, with `errors` and `warnings` after),
  and `changes` against the file as it was, as `check --before` gives it.
- **Exit status.** That of `check` on the final figure: 0, 1 or 2. A file that is not TOML is 2
  and nothing is written. An S-class error that offers a fix (a renamed key, a colour value at
  `color`) is applied like any other, since its edits need no scene.
- **Never an allow.** A fix that adds a new `[[allow]]` table is never applied (and none is
  offered); a fix that removes an unused `[[allow]]` (A001) or migrates keys inside an existing
  `[[allow]]` (S029, retired codes under P18, or adding `max` on a reading allow) is applied.

## Proof obligations

None. No kernel function changes. Every figure this command writes is checked by the same
`check` as any other, so hard rule 1 holds without a new theorem. What is tested, not proved:
that the final figure never has more errors, nor at equal errors more unexcused warnings, than
the first. That is a property test over the gallery and the fixtures with every `--code` subset.

## Design and boundaries

- `tympan-engine` gains `pub fn fix(source, options) -> Fixed` beside `run_against_with` in
  `pipeline.rs`: it owns the loop, calls `run_with` for each check and `fixes::apply` for each
  fix, and builds `changes` with the code that serves `--before`. No stage crate changes; none
  learns of another (hard rule 4).
- `tympan-model`: `Report` gains the optional `applied` and `not_kept`. The schema only gains
  keys (P18). `tympan schema` prints them.
- `tympan` (edge): `fix` in `args.rs` and `command.rs`; it alone reads and writes the file.

## Compatibility and reversibility

Nothing existing changes: no figure, kit, report key or exit status of another command. Output
bytes of `check` and `render` do not change. Undoing the decision is removing one command; files
it wrote are ordinary figures.

## Alternatives

- **Leave it to the agent.** It works today and costs a hand edit per `edits` entry. It lost
  because the cure for small type alone was seven edits, and every blocking rule added by the
  reading rules RFC would multiply that.
- **`check --apply`.** One command fewer. It lost because `check` must never write a file: an
  agent that runs `check` to look must not find its source changed.
- **Apply all fixes at once, then check.** One check instead of one per fix. It lost because a
  bad interaction could not be traced to a fix, and "no worse" could only be kept by undoing all.

Evidence that would change the choice: a figure where the greedy order ends with more findings
than another order by a wide margin. Then the loop would try orders within the budget.

## Evidence and rollout

1. **Engine: the loop.** `fix` in `tympan-engine`, with the property test and three fixtures
   (`broken.toml`; two fixes on one line; a first fix not kept and a second kept).
   Owns `pipeline.rs` (one function) and a new `crates/tympan-engine/src/apply.rs`.
2. **CLI.** `tympan fix`, `--code`, `--fix`, `--dry-run`, `-o`, `--format`; `--help` with an
   example; the report keys in `schema/`. Owns `crates/tympan/src/args.rs`, `command.rs`,
   `human.rs`.
3. **Guide.** "Reading a failing report" says `tympan fix` in place of "no command applies them";
   `crates/tympan/tests/guide.rs` runs the example. CHANGELOG.

**Order.** It waits for nothing.

**Finish line**: the property test passes, never more findings than
before; the 17-box figure above goes from 8 warnings to 4 in one command.

## Unresolved questions

None. The bare command applies fixes, since each was tried, and takes the first fix of a diagnostic;
`--dry-run` shows and `--fix` chooses.

## Decision log

- 2026-12-27: drafted from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
