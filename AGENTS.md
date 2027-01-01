# AGENTS.md: working agreements for Tympan

Tympan is a diagram typesetter for AI agents. The author states the arrangement in a small TOML
file (boxes on a grid, edges between them); Tympan measures the text, sizes the tracks, routes
the edges, places the labels, **checks the finished geometry** and draws SVG and PNG. It reports
in JSON. It is not an automatic layout engine. The workspace rules in `~/workspace/AGENTS.md`
apply; this file adds to them.

Authority, in order: the owner's instructions; this file; `docs/spec/decisions.md` (D1 to D6 are
the owner's own decisions); the RFCs in `docs/rfcs/`; `docs/spec/`.

## State of the project

The pipeline works end to end: a figure with boxes, containers, edges, labels, lanes and symbols
is checked and drawn as SVG, snapped PNG and GIF in the light and dark themes, embedded in
Markdown with a staleness check, and a failing report offers fixes that were tried. The ten
gallery figures (`gallery/tympan/`) draw completely and the owner has said continue. Releases
are tagged and published by the owner: `CHANGELOG.md` says what each holds and what waits for the
next. README "Status" says what a user can do today, `docs/spec/kernel.md` what is proved and
`docs/spec/coverage.md` what is still missing beside D2 and Typst. The order of work is the
roadmap issue (#103); each milestone description gives its goal, where to start, what can run at
once and its exit. `Showcase` and `Upkeep` are milestones without a version that run beside the
releases.

## Build and test

```
scripts/gate              # dependency policy, fmt, clippy -D warnings, tests, tauten 2.0 check & audit, proof record, RFC front matter
scripts/proofs            # after any kernel or proofs/ change: refresh, run, commit proofs/claims.json
scripts/tauten-check check # must report 0 errors (enforces tauten.v2.toml effects, boundaries, persisted lock)
```

Needs Rust 1.98.0, tauten 2.10 (`v2.10.0`, via `scripts/tauten-check` / Docker), cargo-deny and Python 3.11+. The gate runs offline.

## Hard rules

1. **A report never says `ok` for a figure the checker did not pass.** Do not add a path that
   writes an artifact without running `check`, and do not downgrade a geometry error to make a
   figure pass. Exceptions are declared in the figure's source with a reason.
2. **Round outward.** Ink is rounded up, room is rounded down. A rounding choice that could turn
   a real overlap into `ok` is a bug, however small.
3. **Kernel code** (`tympan-kernel`): `no_std`, no dependencies, no floats, no `as` casts, no
   `unwrap`, no indexing, no closures or iterator chains; owned data; `while` over `get`. It must
   stay inside what Charon and Aeneas translate, without axioms: follow "Writing kernel code
   that translates" below. Never weaken a theorem, a mutant or a test to pass; say what is
   proved and what is only tested (`docs/spec/kernel.md` is the record).
4. **Stage crates do not depend on each other.** `source`, `kit`, `text`, `layout`, `chart` and `export`
   depend on `tympan-model` (and the kernel where the RFC says so). A type two stages share goes
   in the model. Only `tympan-engine` wires stages together; only `tympan` touches files.
5. **Deterministic output.** No clock, randomness, `HashMap` iteration, system fonts, environment
   or network anywhere in the output path. The same inputs give the same bytes.
6. **A rendering defect is closed only with a fixture** that reproduces it, and a PR that changes
   what is drawn shows before and after renders at 1x and 2x.
7. **Codes are forever.** A diagnostic code is never reused or re-meant. A new code comes with
   its catalogue entry and a fixture.
8. **Fixes are tried before they are offered.** Never emit a suggested edit that the engine has
   not applied and re-checked.
9. **Examples are invented.** Figures, fixtures and docs use neutral made-up subjects. Nothing
   from anyone's job, no real system names, no personal details, no local paths.
10. No `#[allow]`; an exception is `#[expect(lint, reason = "...")]`, never in the kernel. No
    `todo!()`, `unimplemented!()` or stubbed behaviour. Keep `scripts/tauten-check check` and
    `scripts/tauten-check audit` clean (0 errors, 0 unsafe items).
11. Fonts, symbols and any other third-party asset come with their licence file and a line in
    `NOTICE.md`, in the same change.
12. Docs, the diagnostics catalogue, the CHANGELOG and the RFC's `implementation` field are
    updated in the same change as the behaviour.

## Tauten: what to reach for

`scripts/tauten-check check` enforces these (tauten 2.10). When you write or change Rust here:

| When you are writing | Reach for | Enforced by |
|---|---|---|
| Files, clock, environment or subprocess | `tauten::cap::{ReadDir, WriteDir, ...}`, minted in `#[tauten::startup]` functions of `main.rs`; for a path that may lead anywhere, `files::Place` | `TAU-E001`, `TAU-S050`, `TAU-S051` |
| An output file | `files::write_atomic` or `files::write_together`, over `WriteDir::stage` | `TAU-S050` |
| A serialized report, wire format or parsed schema root | `#[tauten::persisted]` and a recorded lock | `TAU-P001`, `TAU-P002` |
| A bounded number or string at a boundary | `#[tauten::refined(expr, serde)]`, literals through `lit::<V>()` | the compiler |
| A crate from outside the workspace | Its name in `external_deps` of the component in `tauten.v2.toml`, with the reason in the change | `TAU-M004` |
| A guard or handle that must be closed | `#[tauten::must_finish]` | `TAU-R006` |
| Pure domain functions with conditions | `#[tauten::pure]`, `#[tauten::requires(...)]`, `#[tauten::ensures(...)]`; in the kernel crate none of these: it has no dependencies and is proved through Aeneas | `TAU-E001` |

Then:

- `scripts/tauten-check check` checks everything; `scripts/tauten-check advise --markdown` lists what
  could still improve and never fails.
- After a wanted change of a persisted type, run `scripts/tauten-check persisted --record` and commit
  the lock.
- There is no ratchet, and none is added: code that is over a budget is taken apart in the same
  change. `exempt_adts` in `tauten.v2.toml` is for closed lists only, each with its reason. Do not
  mark a function `#[tauten::startup]` only to silence `TAU-S050`.

## Writing kernel code that translates

`cargo clippy` and `cargo test` accept code that Charon and Aeneas cannot use. Each of these
has been seen to fail; run `scripts/proofs extract` to find out before the full gate does.

| Do not write | Because | Write instead |
|---|---|---|
| A parameter or local named like a kernel module: `check`, `geom`, `route`, `scene`, `tracks`, `snap`, `print`, `curve`, `curves`, `clash`, `ends`, `admits`, `shape`, `stroke`, `zone`, `fit` | It shadows the generated namespace and the Lean does not compile | `whole`, `rows`, or another word that is not a Lean keyword (`given` is one) |
| `==` or `!=` on an `Option`, also through a derived `PartialEq` of a type holding one | Aeneas has no model: an axiom, which the audit refuses | `match`, `matches!`, or a helper such as `scene::same_index` |
| `?` on an `Option` (on a `Result` it is fine) | An axiom | `match` or `if let` |
| `let x = a == b \|\| c == d;` (or with `&&`) of comparisons | Aeneas emits a `Prop` where a `bool` is needed | A small function that returns the expression |
| `(-LIMIT..=LIMIT).contains(&x)` | Charon refuses the negated constant in the range | Two comparisons |
| `Option::copied`-style library helpers, `i32::saturating_mul`, `i64::pow` and other methods Aeneas does not model | An axiom | The `match` or the literal |

A derived `Debug`, or `PartialEq` on a type holding an `Option`, is for tests and callers only:
list it in `exclude` under `[package.metadata.charon]` in the kernel's `Cargo.toml`. A new
`pub mod` needs nothing: the whole crate is translated.

## The project flow

Tympan follows the flow of the tauten repository, from "why build it" to proved code and back. The
method and its skills live there, under `skills/`: `project-flow`, `world-charter`,
`objective-check`, `rust-architecture` and `second-opinion` (on `main`; not in a release yet).
`skills/project-flow` says which step a piece of work is at: read it before new work.

| Document | Where | Status |
|---|---|---|
| Brief | None written. The nearest are D1 to D6 in `docs/spec/decisions.md` and the world model RFC (#501) | |
| Inventory | None kept. The charter cites the code at the commit it names | |
| Charter | `docs/foundation/world-charter.md` | Accepted by the owner on 2027-01-01 (P61). Older than the flow's template; re-cut to it at its first amendment, not before |

- An agent never records a proposal as the owner's answer.
- An agent never accepts an RFC. The owner's delegation in the next section says otherwise and stands
  as written until the owner chooses. Proposed: an RFC that adds, changes or removes a verb waits for
  the owner, and the rest stays delegated. Against it: it slows the work the delegation is meant to
  speed up.
- An agent never removes a feature on its own.

## Issues, milestones, RFCs

All work is a GitHub issue in a milestone; a commit names its issue (`Refs #N`, `Closes #N` on
the finishing one). Designs that are costly to reverse are RFCs in `docs/rfcs/` with proof
obligations first.

**Delegation.** The owner has delegated day-to-day authority for Tympan: an agent working on it
may accept an RFC it is satisfied with, merge to `main` once the gate passes, and create, label,
schedule and close issues and milestones. Record a delegated acceptance as "accepted under the
owner's delegation" with the date. The owner can overrule anything. Leave an RFC as a draft, with
the question stated, when a decision is both costly to reverse and uncertain. Do not publish to
crates.io or any registry, cut a release, push a tag, or register anything without the owner.

Close an issue only when the work is on `main` and gated. Process: `GOVERNANCE.md`,
`CONTRIBUTING.md`, labels in `.github/labels.yml`.

## CI

There are no GitHub Actions workflows. `scripts/gate` on the committed tree is the qualification
today. Registration with the local Buildbot is tracked in an issue; do not edit `ci-infra` from
here.

## Where things are

| Path | Holds |
|---|---|
| `crates/tympan-kernel` | Integer geometry, the checker, track sizing, snapping (tier `kernel`) |
| `crates/tympan-model` | Contracts between stages (core) |
| `crates/tympan-source`, `-kit`, `-text`, `-layout`, `-chart`, `-export` | The stages (core), independent of each other |
| `crates/tympan-engine` | The pipeline and the report (core) |
| `crates/tympan` | `main` (edge) |
| `docs/guide.md`, `docs/guide/` | How an agent writes and refines a figure, and its topics; `tympan guide [TOPIC]` prints them and `crates/tympan/tests/guide.rs` runs every example and limits each file, so a change of behaviour or output changes them too |
| `docs/rfcs/` | Accepted designs; `docs/spec/decisions.md` the decision log; `docs/spec/kernel.md` what is proved |
| `docs/prior/` | Notes and sources carried over from the Plate prototype |
| `gallery/` | Ten invented figures as Tympan sources, with D2 and Typst baselines to compare against |
| `proofs/` | The Lean theorems, their translation of the kernel, and the record the gate checks |
| `assets/` | The logo; `docs/studies/` a design study used in the README |
| `scripts/` | `gate`, `rfc_frontmatter.py`, `labels.sh` |
