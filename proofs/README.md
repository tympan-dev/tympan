# Proofs for `tympan-kernel`

Lean 4 theorems about the Charon/Aeneas translation of `crates/tympan-kernel`,
verified by Tauten 2.10 (`v2.10.0`, `ghcr.io/tauten-dev/tauten-lean:v2.10.0`).
`TRUST.md` lists what is trusted rather than proved; `docs/spec/kernel.md` is
the statement of record for what is proved vs. tested.

## Running it here

    scripts/proofs            # full gate + decimal roundtrip + record proofs/claims.json
    scripts/proofs refresh    # regenerate proofs/Extracted/ after a kernel change
    scripts/proofs extract    # translation only: does the kernel translate without axioms?
    scripts/proofs check      # offline check run by scripts/gate (reads proofs/claims.json, no Docker)

`scripts/proofs` caps the container at 4 CPUs and 8 GB at low priority and
uses the prebuilt offline `/opt/tauten-machine` and `/work/proofs/.lake/packages`
inside `ghcr.io/tauten-dev/tauten-lean:v2.10.0` (zero network fetches for Lake).
Any change to `crates/tympan-kernel/`, `proofs/`, or `rust-toolchain.toml`
makes `proofs/claims.json` stale, and `scripts/gate` fails until `scripts/proofs`
has run and recorded again. The rules for kernel code that translates are in
`AGENTS.md`.

The theorems are in `Proofs/`: `Geom.lean` for `geom`; `Admit.lean` for `admit`;
`Check.lean` for the box and label rules; `Route.lean` for the route rules (what
each forbids, then each pass of the kernel); `Stroke.lean` and `StrokeGeom.lean`
for the stroke rules; `Curve.lean`, `CurveHull.lean` and `Crossing.lean` for one and two pieces of a
curve, `Curves.lean`, `CurvesOwn.lean`, `CurvesEnds.lean`, `CurvesLines.lean` and `CurvesPass.lean` for
the rules about curves and outlines, `CurvesSound.lean` and `CurvesOwnSound.lean` (over `OneSide.lean`,
where the pieces are curves in the real plane) for what they mean for the picture and `ExactCurve.lean` for
their findings; `Snap.lean` and `SnapMerged.lean` for pixel snapping and
merged-pair detection; `Fit.lean` for fitted heights; `Tracks.lean` for track
sizing; `Print.lean` for print legibility; `Exact.lean` for what a finding claims
and `ExactBox.lean`, `ExactRoute.lean`, and `ExactStroke.lean` that those about
boxes, labels, routes, and strokes do; `ExactOnce.lean` that no subject is found
twice and `ExactCheck.lean` for exceptions and the whole report; `Arith.lean`
for shared wide arithmetic; `Total.lean` and `Sound.lean` for top-level `check`
theorems; `Std.lean` and `Scan.lean` for shared lemmas.

## When a rule changes

A change to a route or stroke rule usually breaks one predicate theorem in
`Route.lean` or `Stroke.lean` and nothing above it. Work from the bottom:

1. `cargo fmt`, then `scripts/proofs refresh`, then build and read the first
   error only; later ones often follow from it.
2. If the meaning changed, update the `def` at the top of the corresponding
   proof module first (and the spec and RFC with it). The passes and
   `Sound.lean` use the definition by name and seldom move.
3. A predicate theorem (`*_spec` of a `bool` function) is proved by taking the
   value of each call with `returns`, then `cases` on the booleans. `decide_spec`,
   `and_spec`, and `or_spec` cover what `&&` and `||` translate into.
4. A pass is `scan_spec` (or `scan_carry_spec`) plus one turn.
5. Add or update the claim entry in `proofs/Calibrate.lean`, run
   `scripts/proofs`, and commit `proofs/claims.json`.

Names that are keywords in Lean (`to`, `only`) need another spelling in proofs;
the kernel's own fields arrive quoted (`«from»`).

## Files

| File | Role |
|---|---|
| `Extracted/` | Committed Charon/Aeneas translation (`scripts/proofs refresh`); `gate.sh` refuses drift |
| `Proofs.lean`, `Proofs/` | Lean 4 theorems over `Extracted` |
| `Audit.lean` | Axiom audit (only `propext`, `Classical.choice`, `Quot.sound`) and total-theorem checks |
| `Calibrate.lean` | Single-session in-Lean kernel calibration (`TautenMachine.Calibrate`) across all 29 claims |
| `gate.sh` | Container gate run by `cargo-tauten proofs`: extract, drift check, `lake build`, `Calibrate.lean` |
| `extract.sh`, `refresh.sh` | Translate `crates/tympan-kernel`; regenerate host-owned `proofs/Extracted/` |
| `record.py` | Writes and offline-checks `proofs/claims.json` against SHA-256 input hashes |
| `claims.json` | Committed proof record checked offline by `scripts/gate` |
| `lakefile.toml`, `lake-manifest.json`, `lean-toolchain` | Pinned Lean 4.35 / Aeneas / `/opt/tauten-machine` / mathlib manifest |

## Workflow

1. Pull the image:
   `docker pull ghcr.io/tauten-dev/tauten-lean:v2.10.0`.
2. `cargo fmt`, then `scripts/proofs refresh` and commit `proofs/Extracted/`.
3. Write theorems in `Proofs/`, stated over `tympan_kernel.<function>`, and
   import each module from `Proofs.lean`.
4. Add or update the claim in `proofs/Calibrate.lean`.
5. Run `scripts/proofs` to verify extraction, zero drift, full build, axiom
   audit, and in-Lean calibration (`failures=0`), and write `proofs/claims.json`.
6. Run `scripts/gate` (which runs `scripts/proofs check` offline) and commit.
