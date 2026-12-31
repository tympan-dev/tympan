---
rfc: "2026-12-31-reachability-gate"
title: "The gate: workplace tasks, their questions, and the experiments"
status: superseded
implementation: n/a
authors:
  - fable
  - opus
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/457
milestone: null
supersedes: []
superseded_by:
  - "2026-12-31-tympan-model-and-completeness-basis"
blocked_on: []
---

# RFC: The gate: workplace tasks, their questions, and the experiments

## Summary and motivation

**Decision.** Completeness is measured by a gate: a finite list of workplace tasks, run by a
script. A task passes when its source is `ok` within its budget and `read` gives the right answer
to each of its questions. The number that pass is recorded and may not fall.

Decisions that are costly to reverse wait for the experiments below, and each has a result that
defeats it.

## Observable behaviour

`scripts/gate` prints a line such as `REACH 12/37`, and fails when a task that passed does not.

## Proof obligations

None. It is a test.

## Design and boundaries

A task is a folder: `content.json` (entities, attributes, relations), `medium`, `questions.json`
with answers, the source, and a budget (tokens of guide read, tokens written, rounds). The first
list is [gate.tsv](../foundation/review/evidence/gate.tsv).

| Result on 2026-12-31 | Count | Tasks |
|---|---|---|
| Pass | 12 | G01, G06 to G09, G11 to G13, G19, G30, G32, G35 |
| Partial | 3 | G10, G14, G37 |
| `ok`, and it misleads or cannot be read | 13 | G02 to G05, G20, G21, G23 to G26, G28, G29, G31 |
| Refused with an error | 7 | G15 to G18, G22, G33, G34 |
| Refused by design | 1 | G27 |
| Not run | 1 | G36 |

These are one reviewer's judgements by eye. The list was written by the same reviewer, with edge
cases on purpose; it is not a sample of real work, and 12 of 37 is not a grade.

**Experiments.**

| # | Question | Defeated when | Issue |
|---|---|---|---|
| E1 | Can fidelity be checked without false alarms? | more than 5 % of findings are false | #461, #465 |
| E2 | Does the notation save an agent work? | under 30 % fewer tokens and rounds, or more defects | #470 |
| E3 | Does a derived layout keep still? | it reorders more than the stored grid | #471 |
| E4 | Are sequences, timelines and charts terms of the algebra? | a drawn feature has no term | #472 |
| E5 | Does the kernel take a page? | the kernel has to change | #480 |
| E6 | Are the loudest rules better as a cost? | clean figures stay at 27 of 56 | #473 |
| E7 | Is the gate fair? | a second author's list gives a very different share | #469 |

## Compatibility and reversibility

Nothing an author sees changes. Tasks may be added at any time; one is removed only with a reason
in the decision log.

## Alternatives

The benchmark of briefs (`benchmark/`) stays: it asks whether figures are *good*, by a blind
reader. The gate asks whether they are *possible and true*, by a script.

## Evidence and rollout

#468 first, then #469. E2, E3, E4 and E6 can run at once.

## Unresolved questions

Who writes the second list. Real tasks from the owner's work would be the best source, in invented
subjects.

## Decision log

- 2026-12-31: Proposed from the [review](../foundation/review/REPORT.md) of Tympan 0.12.1 and Frisket 1.2.1. **Accepted by the owner**
  the same day, who asked for the model in the [wiki](https://github.com/tympan-dev/tympan/wiki) to read and criticise it.
- 2026-12-31 (superseded): Superseded by [The Tympan world model and completeness basis](2026-12-31-tympan-model-and-completeness-basis.md) (`#501`), replacing the mixed Tympan+Frisket 37-task Forme list with the non-circular 36-task 2D spatial + operational completeness and irredundancy basis (`docs/basis/{tools,tasks}.toml` + `tests/basis.rs`).
