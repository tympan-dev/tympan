# What the proofs trust

One page. A claim recorded as `proved` in `proofs/claims.json` means: Lean
theorems, checked by Lean's kernel with only Lean's standard axioms, about
the Charon/Aeneas translation of the claimed Rust function, calibrated inside
Lean's kernel (`TautenMachine.Calibrate`) so every theorem is non-vacuous and
breaks under well-typed semantic perturbation. Everything below is trusted,
not proved.

## Toolchain (pinned; `ghcr.io/tauten-dev/tauten-lean:v2.10.0`)

| Component | Pin | Trusted for |
|---|---|---|
| rustc / Charon | Charon `8cae8fd` on `nightly-2026-09-17` | Rust → LLBC: that the MIR it reads is what your compiler builds from the same source, and that LLBC keeps its meaning |
| Aeneas and its Lean library | `nightly-2026.11.07-c5eb4a2` | LLBC → Lean: that the translation (`fail` for panics and overflow, `div` for divergence) models the Rust behaviour; that its models of `core`/`alloc` are right |
| Lean 4 kernel | v4.35.0 | checking the proofs and replaying perturbations in `TautenMachine.Calibrate` |
| `TautenMachine` | Prebuilt offline at `/opt/tauten-machine` (`v2.10.0`) | `Tauten.Total` total-theorem checks and `Tauten.Calibrate` in-Lean perturbation calibration |
| mathlib | `lake-manifest.json` | lemmas used by the proofs |
| Axioms | `propext`, `Classical.choice`, `Quot.sound` | nothing else; `Audit.lean` reads every theorem's transitive axiom closure |

## Shell steps (scripts, not proved)

- `proofs/extract.sh`: copies `crates/tympan-kernel` into a shadow workspace
  and runs Charon and Aeneas with `-abort-on-error`.
- The drift check in `proofs/gate.sh`: the theorems are about the current
  source only because the committed `proofs/Extracted/` equals a fresh
  translation.
- `proofs/Audit.lean`: verifies every theorem declared in `Proofs` uses only
  `[propext, Classical.choice, Quot.sound]`.
- `proofs/Calibrate.lean`: runs `Tauten.Calibrate.runCalibration` over all 29
  claimed functions in one Lean session, checking non-vacuity, anchoring to
  `Extracted`, and replaying well-typed `Expr` perturbations through Lean's
  kernel (`Environment.addDeclCore`).
- `cargo-tauten proofs --script /workspace/proofs/gate.sh`: runs `gate.sh`
  and verifies `CALIBRATE_SUMMARY ... failures=0` and exit status 0.
- `proofs/record.py` (called by `scripts/proofs` and `scripts/gate`): hashes
  every input file under `crates/tympan-kernel/`, `proofs/`, and
  `rust-toolchain.toml` into `proofs/claims.json` (change detection, not
  tamper protection) and refuses any stale or unproved record offline.

## Specific to Tympan

- `[package.metadata.charon]` in `crates/tympan-kernel/Cargo.toml` leaves
  derived `Debug` impls, and `PartialEq`/`Eq` of types holding an `Option`,
  out of the translation. The theorems say nothing about them; no translated
  function calls them, or the translation would fail.
- The specifications in `Proofs/` (`Geom.lean`, `Admit.lean`, `Check.lean`,
  `Route.lean`, `Stroke.lean`, `Snap.lean`, `SnapMerged.lean`, `Fit.lean`,
  `Tracks.lean`, `Print.lean`, `Exact*.lean`, `Sound.lean`) are human-read
  specifications over integer sub-unit coordinates and are not themselves
  proved right.

## Not covered at all

Anything of the crate outside the claimed functions, and anything the
theorems do not state: a total theorem shows that the function never panics,
overflows or indexes out of bounds, not that its result is right unless its
postcondition says so. A proof of code against its own specification does not
show the specification is the right one. See `docs/spec/kernel.md` for the
full statement of record.
