---
rfc: "2026-12-31-forme-foundation"
title: "The foundation: content, medium, reading, and what complete means"
status: superseded
implementation: n/a
authors:
  - fable
  - opus
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/455
milestone: null
supersedes: []
superseded_by:
  - "2026-12-31-tympan-model-and-completeness-basis"
blocked_on: []
---

# RFC: The foundation: content, medium, reading, and what complete means

## Summary and motivation

**Decision.** Tympan and Frisket rest on one written model, and "complete" is a property of that
model which a test can refute:

1. **Content** is a finite set of things, their attributes and their relations.
2. A **medium** is a size, a cut into pages or not, a least type size, and whether others edit it.
3. **Reading** is asking eight kinds of question.
4. The tools are complete when all content in scope can be said (*relational completeness*), shown
   (*depiction*), and shown anywhere (*closure*); when what is shown is what is said (*fidelity*);
   and when an agent can do it within a budget (*adequacy*).
5. A new key, form, command or code is **admitted** only with the gate task it moves from failing
   to passing, and with the reason why it cannot be written with what exists.

**Problem.** Completeness was a table of what D2 and Typst can do
([coverage](../spec/coverage.md)), so the surface grew by request: 128 key names in 249 places, of
which 55 state content; six ways to write an edge ([review](../foundation/review/REPORT.md), section 4).

**Outside.** Video, speech, anything the reader operates, pictures whose geometry does not come
from a finite structure (photographs, maps, plans to scale), and computing the numbers.

## Observable behaviour

None by itself. The other five RFCs of this date change behaviour.

## The model

The text of record is this section. The [wiki](https://github.com/tympan-dev/tympan/wiki) explains it.

**Content** `C = (E, A, R)`. `E` is a finite set of entities; a statement in prose is one. An
attribute in `A` is a partial function from `E` to one type: `N` a class, `O` a rank, `Q` a number
with a unit, `T` a date or interval, or words. A relation in `R` is a finite set of pairs with a
stated **law**: `order` (a strict partial order), `tree` (at most one parent, no cycle), `set`
(membership, may overlap) or `graph` (any pairs). A relation of more than two places is an entity
with one relation for each place.

**Medium** `m = (W, H, paged, s_min, live)`.

**Questions.** `lookup`, `compare`, `extreme`, `next`, `reach`, `member`, `where`, `first`.

**Properties.** `[[s]]` is the content source `s` states, `draw(s)` its scene, `read` the
function of [the fidelity RFC](2026-12-31-fidelity.md).

| # | Property | Refuted by |
|---|---|---|
| P1 | Relational completeness: for every `C` within the limits some `s` has `[[s]] = C` | a content no source states |
| P2 | Depiction: every law and type has a view that shows it faithfully | a law with none |
| P3 | Closure: a view may stand wherever a leaf may | a pair that is refused |
| P4 | Fidelity: `ok(s)` implies that `read(draw(s))` equals `[[s]]` on every bound channel | an `ok` that reads otherwise |
| P5 | `check` is total and polynomial, and depends on source, kit and medium only | an input without a verdict |
| P6 | Canonical form: `fmt` is idempotent and keeps the meaning; two sources with the same content, views and pins have the same form | two forms of one meaning |
| P7 | Locality: one fact changes a bounded number of lines; items outside an edit keep their order and nesting | an edit that reorders strangers |
| P8 | Edits to different names commute | two whose order matters |
| P9 | Verdicts compose: a part is `ok` under stated assumptions, and a whole that breaks them is not | a whole that is `ok` and breaks one |
| P10 | Every generator has a gate task that needs it; every other form has a rewrite | one with neither |
| P11 | Adequacy: the share of the gate that passes within its budget | a number |

Turing completeness is not wanted: a language that can compute anything cannot be checked before
it runs, nor a change to it reviewed by reading it.

**Changes against the review**, made on accepting it:

- P4 speaks of *bound channels*. As the review states it, two unordered boxes side by side already
  state an order that the source does not, and every figure fails.
- P6 compares content, views and pins. Content alone does not determine the source.
- P5 needs a rule for nested alternatives, given in [the algebra](2026-12-31-view-algebra.md).

## Proof obligations

None of its own. P4, P7 and P9 become theorems in the RFCs that implement them. P1 to P3, P10 and
P11 are tests over finite lists.

## Design and boundaries

This file, the wiki, and [the gate](2026-12-31-reachability-gate.md). `docs/spec/coverage.md` is
rewritten as the table of which visual relation is faithful for which law, with the comparison to
D2 and Typst kept as an appendix.

## Compatibility and reversibility

A document can be changed at will. The admission rule changes what is accepted from now on.

## Alternatives

**Go on by request.** It gave good drawings quickly and no way to say when it is enough.
**Turing-complete source**, as Typst: more reach, and no `ok` before running.

## Evidence and rollout

The 37 tasks of the gate. The admission rule goes into `CONTRIBUTING.md` and the issue template
with the first PR of 0.14.0; the surface is cut by it in #479.

## Unresolved questions

The open points of the model are on the wiki page [Open questions](https://github.com/tympan-dev/tympan/wiki/Open-Questions). None
blocks 0.13.0.

## Decision log

- 2026-12-31: Proposed from the [review](../foundation/review/REPORT.md) of Tympan 0.12.1 and Frisket 1.2.1. **Accepted by the owner**
  the same day, who asked for the model in the [wiki](https://github.com/tympan-dev/tympan/wiki) to read and criticise it. The three changes above were made by the agent that prepared the RFCs.
- 2026-12-31 (superseded): Superseded by [The Tympan world model and completeness basis](2026-12-31-tympan-model-and-completeness-basis.md) (`#501`). Preserves Fable's empirical review (`docs/foundation/review/REPORT.md`) while retiring the forced Tympan+Frisket *Forme* prose/Docs merger and closing the `read_B` quiet-channel loophole.
