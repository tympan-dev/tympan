# Bounded Formal Models (`spec/`)

This directory holds Tympan's bounded formal specifications—**Alloy 6** relational models
(`*.als`) and **TLA+ / TLC** temporal protocol models (`*.tla`, `*.cfg`)—kept outside `proofs/`
so editing bounded models never invalidates Lean's `proofs/claims.json`.

See [RFC 2026-12-29-kernel-v2-curves-shapes-and-bounded-specs](../docs/rfcs/2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md)
for the three-layer verification architecture (Lean 4 over `tympan-kernel`, Alloy 6 relational
algebra, and TLA+ / TLC protocols).

## Models

### Alloy 6 (`*.als`, solved with `sat4j`)

| Model | Scope | Positive check (`UNSAT`) | Non-vacuity probe (`SAT`) | Negative controls (`SAT`) |
|---|---|---|---|---|
| `SceneAlgebra.als` | Orthogonal `Chrome`, `parent`, `Zone.over`, `Caption.anchor`, `Edge`/`Trunk`, `reveal` frames, `AllowDecl`, `KeyDecl` | `EveryProjectedFrameAdmissible` | `NonVacuousMultiFrame` | `MutantAnchorForgetsReveal`, `MutantKeyShownAtFrameOne` |
| `AlignmentAlgebra.als` | Nested container `strictLeft` partial orders + symmetric `align_with` equivalence classes | `QuotientAcyclicIffFeasible` | `NonVacuousNestedAlign` | `MutantSameRowOnlyCheck`, `MutantDirectedAlignOnly` |
| `ArrangeGrid.als` | `tympan arrange` discrete CSS-grid spans + `--keep` relative order preservation | `ArrangeGridSound` | `NonVacuousKeepGrid` | `MutantLShapedSpan`, `MutantKeepDropsOrder` |

`models/relational/TympanPercept.als` is registered in `bounded.toml` too and is run by
`scripts/bounded`. It is a model of the checker as designed and not evidence about the code: which parts
of the laws `A0`–`A4` it checks, at what size, and what it takes for granted is in the
[world model RFC](../docs/rfcs/2026-12-31-tympan-model-and-completeness-basis.md#what-the-relational-model-checks).
Its figures are `probes` and `witnesses` in `bounded.toml`: none of them is a mutant. `scripts/bounded check`
compares each command with the scope and the outcome that the model file states, and the record of
`models/relational/controls.py`, which puts repaired defects back. `models/relational/calibrate.py` also runs tauten's `alloy-referee`.

### TLA+ / TLC (`*.tla` + `*.cfg`)

| Model | Scope | Passing `.cfg` | Reachability probe | Negative controls (violated invariant) |
|---|---|---|---|---|
| `FixLoop.tla` | `tympan fix` greedy loop (`apply.rs`) | `FixLoop.cfg` (`NeverAddsAllow`, `NeverDegradesOk`, `StrictLexDescent`, `NoStrandedA001`, `IndexShiftProgress`, `AtomicPublish`, `Terminates`) | `FixLoop.probe-MultiCascade.cfg` | `AllowCreep`, `StrandA001`, `KeyShiftReject`, `InPlaceWrite`, `EqualScoreKept` |
| `ArrangeSearch.tla` | `tympan arrange` 2-stage search | `ArrangeSearch.cfg` (`BudgetBounded`, `NeverWritesUnsound`, `KeptBoxesPinned`, `DeterministicWinner`, `BoundedTermination`) | `ArrangeSearch.probe-SoundWrite.cfg` | `WriteUnsound`, `MoveKept` |
| `McpServer.tla` | `tympan mcp` concurrent requests, cancellation, external edits, atomic frames, shutdown | `McpServer.cfg` (`CancelledWritesNothing`, `SpliceOnSeen`, `AllOrNoFrames`, `StoppedIsQuiescent`, `CleanDrain`) | `McpServer.probe-ConcurrentDrain.cfg` | `CancelWrites`, `StaleOverwrite`, `PartialFrames` |

## Running and verifying

```sh
scripts/bounded build               # build pinned tympan-bounded:v1 image from spec/Dockerfile.bounded
scripts/bounded run                 # run all Alloy 6 & TLC checks + probes + mutants; write bounded.json
scripts/bounded check               # offline SHA-256 & completeness gate (< 50 ms, zero Docker/JVM)
scripts/bounded check --self-test   # verify tampered specs and orphan files are rejected
```

Every `.als`, `.tla`, and `.cfg` file under `spec/` and `models/relational/` must be registered in `bounded.toml`.
`scripts/bounded check` runs offline with zero Docker or JVM dependencies.
