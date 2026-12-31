---
rfc: "2026-12-29-shape-libraries-and-hermetic-imports"
title: "Hermetic imports, presets/components and declarative parametric shape libraries"
status: accepted
implementation: partial
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/427
milestone: "0.8.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Hermetic imports, presets/components and declarative parametric shape libraries

## Summary and motivation

**Not built (`#463`, 2026-12-31).** `[component.*]` was parsed and never expanded, so it is now
refused. A shape's `ports` are audited against its outline and the router does not attach by them,
and `aspect` of a proportional shape did nothing and is refused.

**Decision.** Reopen and solve cross-figure reuse (`#90`) and extensible shapes (`#233`) with
three strictly hermetic, loop-free mechanisms that preserve offline determinism (Hard Rule 5),
exact `tympan fix` spans (Hard Rule 8), and Lean-proved geometric soundness (Hard Rule 1):

1. **Local & imported `[preset.<name>]` + `use` (`#427`):** Reusable attribute bundles for boxes,
   zones, and edges. Shallow merge where local keys always override imported preset keys, so
   `tympan fix` always patches the local figure span without mutating shared library files.
2. **Loop-free static `[component.<name>]` subgraphs (`#427`):** Parameterized container fragments
   (`params`, own `areas`, child boxes, internal edges—no loops, conditionals, or expressions)
   instantiated via `[box.<id>] component = "<name>"`, deterministically expanding children as
   `<id>__<child>`.
3. **Hermetic relative `imports = ["../packs/editorial.toml"]` (`#427`):** Strictly local relative
   paths read through `tauten::cap::ReadDir`, DAG-checked (no cycles, depth $\le 4$, total imported
   bytes $\le 1\text{ MiB}$, zero URLs, zero env vars, zero globs). Optional `sha256` pin (offered
   as a tried fix, matching `[font.*]`), and the transitive SHA-256 digest of all imported packs is
   folded into SVG/PNG metadata so `tympan md check` flags stale renders whenever a pack changes.
4. **Declarative parametric `[shape.<name>]` templates (`#427`, `#233`):** Define arbitrary shapes
   (`parallelogram`, `folded-note`, `cloud-backdrop`, `curly-bracket`, `chevron`, `browser-frame`,
   or user-defined team shapes) in kits or imported packs using affine 9-slice, proportional
   cubic-contour, or extruded templates—lowered directly to `tympan-kernel::ShapeEnvelope` and
   audited at load time (`K011` containment, `K012` port contact).

**Problem.** Today, adding a single shape like `parallelogram` (`#233`) or a soft `cloud-backdrop`
container requires hundreds of lines of bespoke Rust geometry across four crates, and teams cannot
share a library of domain shapes, presets, or repeated subsystem fragments across figures without
copy-pasting TOML.

**Outside.** Arbitrary scripting, Turing-complete macros, remote URLs, or registry packages.

## Proof obligations

- **Kernel soundness:** Every `[shape.<name>]` instance is lowered into `tympan-kernel::ShapeEnvelope`
  (`ConvexPart` half-planes + `boundary: CurvePiece` + `PortSpan`), so the Lean-proved theorems
  `check_sound_shape_slot`, `check_sound_shape_ports`, and `check_sound_shape_clearance` (from RFC
  `2026-12-29-kernel-v2-curves-shapes-and-bounded-specs`) prove every rendered diagram using an
  imported custom shape has zero corner intrusion, valid port contact, and sound clearance!
- **Load-time pack verification (`tympan-kit`):** Across a deterministic matrix of `(W, H)` test
  sizes, `tympan-kit` verifies in exact integer arithmetic that:
  - all control points of `path`/`contour_1000` stay inside `[0, W] x [0, H]`,
  - the declared content `slot` lies strictly inside the shape's `ConvexPart`s and disjoint from
    `boundary` (`K011`),
  - every declared `port` lies on a boundary segment or split Bézier endpoint (`K012`).
- **Hermetic determinism (`tests/audit`):** Same inputs and imported pack bytes always yield
  byte-identical SVG/PNG; path traversal outside the allowed workspace root is refused (`S032`);
  cyclic imports or depth `> 4` are refused (`S033`).

## Observable behaviour

```toml packs/editorial.toml
pack = 1

[shape.parallelogram]
sizing = { kind = "nine_slice", insets = [10, 22, 10, 22], slant = 16 }
path = "M 16 0 L {W} 0 L {W - 16} {H} L 0 {H} Z"
ports = { n = [16, "{W}"], s = [0, "{W - 16}"], e = "slant_e", w = "slant_w" }

[shape.folded-note]
sizing = { kind = "nine_slice", insets = [12, 16, 12, 14] }
path = "M 0 0 L {W - 14} 0 L {W} 14 L {W} {H} L 0 {H} Z"
detail = "M {W - 14} 0 L {W - 14} 14 L {W} 14"
ports = { n = [0, "{W - 14}"], e = [14, "{H}"], s = "all", w = "all" }

[shape.cloud-backdrop]
sizing = { kind = "proportional", slot = [0.14, 0.20, 0.86, 0.82], aspect = [1.3, 3.2] }
contour_1000 = "M 180 880 C 60 880 20 740 75 620 C 15 470 95 290 245 275 C 310 110 530 80 650 205 C 790 140 945 250 925 415 C 995 535 955 745 820 820 C 740 910 560 905 470 875 C 375 915 255 905 180 880 Z"
ports = { n = "mid", e = "mid", s = "mid", w = "mid" }

[preset.service_card]
surface = "card"
accent = "w"
```

```toml figure.toml
[figure]
title = "Batch intake"
imports = ["../packs/editorial.toml"]
areas = "input process note"

[box.input]
label = "Manifest CSV"
shape = "parallelogram"

[box.process]
use = "service_card"
label = "Validator"
color = "blue"

[box.note]
label = "Retains 30 days"
shape = "folded-note"
color = "orange"
```

- `tympan check figure.toml` resolves `../packs/editorial.toml`, validates its shapes once, lowers
  `parallelogram` and `folded-note` into `ShapeEnvelope`s, and checks every port and slot through
  the proved kernel.
- Editing `packs/editorial.toml` causes `tympan md check page.md` to report every dependent figure
  as stale.
- Built-in pack `packs/editorial.toml` ships in the repository (and embedded in the default kit
  namespace) providing `parallelogram` (`#233`), `folded-note`, `cloud-backdrop`, `curly-bracket`,
  `chevron`, and `browser-frame`.

## Design and boundaries

- **`tympan-model`:** `Pack` (`presets`, `components`, `shapes`), `ShapeTemplate` (`NineSlice |
  Proportional | Extruded`), `ImportSpec` (`path`, optional `sha256`), and `PackDigest`.
- **`tympan-source`:** Pure parser for pack files (`parse_pack`) and `imports`/`preset`/`component`
  resolution over an in-memory map of pre-loaded files (preserving zero filesystem I/O inside stage
  crates per `tauten.v2.toml`!). Only `tympan` CLI touches `ReadDir` to read relative pack files.
- **`tympan-kit`:** Compiles validated `ShapeTemplate`s into parametric evaluators that emit exact
  `i32` sub-unit `ShapeEnvelope` + SVG/PNG draw ops for any requested `(W, H)`.
- **New diagnostic codes:** `K011` (`shape-slot-outside`), `K012` (`shape-port-off-boundary`),
  `S032` (`import-outside-root`), `S033` (`import-cycle-or-depth`), `S034` (`import-digest-mismatch`,
  with tried fix offering the current SHA-256).

## Compatibility and reversibility

Purely additive to figures that do not use `imports`, `[preset]`, `[component]`, or custom
`[shape.*]`. Supersedes the earlier decline of `#90` (`decisions.md`) with a strictly hermetic,
static, content-addressed design.

## Alternatives

- **Keep hardcoding every requested shape in Rust.** Rejected: unsustainable for best-in-class
  diagramming; agents and teams need domain-specific shapes without recompiling Tympan.
- **Allow arbitrary raw SVG files as box shapes without port/slot contracts.** Rejected: violates
  Hard Rule 1 because the kernel could not prove text containment or port attachment.

## Evidence and rollout

1. **Packet 4a (`#427`):** `imports` resolution (CLI `ReadDir` → pure `tympan-source` DAG loader +
   `md check` transitive digest), `[preset.*]` + `use`, static `[component.*]`, and parametric
   `[shape.<name>]` compiler + load-time `K011`/`K012` auditor.
2. **Packet 4b (`#233`):** Deliver `packs/editorial.toml` (`parallelogram`, `folded-note`,
   `cloud-backdrop`, `curly-bracket`, `chevron`, `browser-frame`) with passing & refused fixtures,
   4x pixel audits, and updated `docs/spec/coverage.md`.

**Finish line:** `#427` and `#233` closed with passing `scripts/gate`, `md check` staleness tests,
and custom shapes verified end-to-end by `tympan-kernel::ShapeEnvelope`.

## Unresolved questions

None.

## Decision log

- 2026-12-29: Drafted from composable diagramming literature (Penrose Style/Domain packs, D2
  classes/imports, Excalidraw libraries) constrained to Tympan's hermetic & Lean-proved invariants.
- 2026-12-29: Accepted under the owner's delegation; reopens/supersedes `#90` decline and absorbs
  `#233`.
