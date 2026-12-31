---
rfc: "2026-12-23-architecture"
title: "Architecture: crates, tiers, the pipeline and what is trusted"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: https://github.com/tympan-dev/tympan/issues/1
milestone: "0.4.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Architecture: crates, tiers, the pipeline and what is trusted

## Summary and motivation

Tympan is a diagram typesetter. The author, usually an agent, states the arrangement: which
boxes exist, where each sits on a grid, which edges connect them. Tympan measures the text,
sizes the tracks, routes the edges, places the labels, checks the finished geometry and draws
it. It is **not** an automatic layout engine: it never chooses where a box goes.

The reason to build it is one gap in the existing tools. D2, Typst, Mermaid and hand-written SVG
all produce a figure without measuring the result, so an edge that collapses under its label or
a label that overruns its box is reported as success (`docs/prior/plate.md` has the evidence).
Tympan's report says `ok` only when the finished geometry passed a checker, and the checker is
small enough to prove.

This RFC fixes the crate layout, the direction of dependencies, the data that flows between the
stages, and the statement of what is proved, tested and trusted. The other RFCs fill in one
stage each: [kernel](2026-12-23-kernel-and-checker.md),
[source and kit](2026-12-23-source-and-kit.md),
[diagnostics and CLI](2026-12-23-diagnostics-and-cli.md),
[export and snapping](2026-12-23-export-and-snapping.md).

Out of scope: automatic layout, an interactive editor, a server, any network access, PDF.

## Observable behaviour

```console
$ tympan check figure.toml            # JSON report on stdout; exit 0 ok, 1 findings, 2 unusable input
$ tympan render figure.toml -o figure.svg
$ tympan render figure.toml -o figure.png --width 1660
```

A run is a pure function of the source file, the kit and the options. The same inputs give the
same bytes. A run that reports an error writes no artifact and leaves an existing one untouched.

## Proof obligations

The kernel's obligations are stated in the [kernel RFC](2026-12-23-kernel-and-checker.md). This
RFC owns the **trust statement**, which every later document must stay consistent with.

| Property | Standing | Where |
|---|---|---|
| A scene the checker passes has no undeclared overlap, nothing outside the canvas, every label inside its slot, every route connected and clear | **Proved** for boxes and labels (T1, T2) in Lean over the Charon/Aeneas translation of `tympan-kernel`; routes (T3) **to be proved** | kernel RFC, T1 to T3 |
| Kernel functions return for every admitted input (no overflow, no out-of-range index) | **Proved** for `admit`, `check` and the geometry; the rest **to be proved** | kernel RFC, T0 |
| Track sizing fits content and tiles; snapping is monotone, bounded and lands on pixels | **Proved** | kernel RFC, T4 and T5 |
| The measured rectangle of a text run contains its ink | **Tested** per kit: rasterise every glyph run in the fixtures and compare ink bounds | `tympan-text` |
| A symbol's declared bounds contain what it paints | **Tested** per kit by rasterise-and-measure | `tympan-kit` |
| The drawing shows the same rectangles the checker saw | Checked in every run for the rectangle round each entry's points, but the backdrops of zones (`#503`); **tested** by the pixel audit for the ink itself | `tympan-engine` (`covered`), `tests/audit` |
| The source parser, the router and the SVG writer do what they say | **Tested** (fixtures, property tests, byte-stable goldens). The router is not proved: its output is checked on every run, which is what the proof is for | core crates |
| HarfRust shapes correctly; zeno rasterises and png encodes correctly; a viewer displays the SVG as specified | **Trusted** third parties, covered only by golden images and pixel assertions on Linux x86_64 | |
| Charon, Aeneas, Lean and its three standard axioms | **Trusted** toolchain | `proofs/TRUST.md` once proofs exist |
| That a figure is clear or beautiful | **Not checkable.** The gallery review is a human judgement | |

`docs/spec/kernel.md` is the statement of record for what is proved today and changes only when
a claim is recorded by `cargo tauten proofs`.

The design principle behind the table is translation validation: positions may come from the
author, the grid, a heuristic router or, later, an auto-layout helper, and none of that needs to
be trusted, because the checker judges the result. A bug in layout can cost a false alarm or an
ugly figure. It cannot cost a wrong `ok`.

## Design and boundaries

### Pipeline

```text
figure.toml ──parse──▶ Figure ─┐
kit ─────────resolve─▶ Kit ────┼─layout─▶ Placed { Scene, Drawing } ──check──▶ findings
fonts ───────shape───▶ Runs ───┘                 │                                │
                                                 └──snap per size──export──▶ SVG / PNG
                                                                  report ◀────────┘
```

1. **Parse** (`tympan-source`): TOML bytes to a `Figure` with a source span on every value.
2. **Resolve** (`tympan-kit`): a kit and a theme to a `Kit`: fonts, colours in sRGB, styles,
   symbols.
3. **Shape** (`tympan-text`): each label to a `Run`: glyph ids and positions in font units, and
   an advance and ink rectangle in sub-units, **rounded outward**.
4. **Layout** (`tympan-layout`): the `Figure`, `Kit` and runs to a `Placed`: the kernel `Scene`
   (rectangles with roles) and the `Drawing` (a display list), both built from the same placed
   items. Track sizing calls the kernel.
5. **Check** (`tympan-kernel`): the `Scene` to a list of findings. Empty means `ok`.
6. **Export** (`tympan-export`): the `Drawing` to SVG, or after per-size snapping (kernel) and
   a re-check, to PNG.
7. **Report** (`tympan-engine`): findings to diagnostics with codes, measurements, source
   locations and fixes that were tried.

### Crates

| Crate | Tier | Layer | Holds | May use (workspace) | Third parties |
|---|---|---|---|---|---|
| `tympan-kernel` | kernel | kernel | Integer geometry, scene admission, `check`, track sizing, snapping, print-size test | nothing | none, ever |
| `tympan-model` | core | model | The contracts between stages: ids, spans, `Figure`, `Kit`, `Run`, `Measure`, `Drawing`, `Placed`, `Diagnostic`, `Report` | kernel | `serde` |
| `tympan-source` | core | source | TOML to `Figure`, grid areas, source diagnostics | model | `toml` 1.x |
| `tympan-kit` | core | kit | Kit files to `Kit`; the built-in kit; colour conversion | model | `toml` |
| `tympan-text` | core | text | Shaping, measurement, outlines | model | `harfrust`, `skrifa` |
| `tympan-layout` | core | layout | Placement, ports, routing, label slots, overrides | kernel, model | none |
| `tympan-chart` | core | chart | Charts: scales, ticks, exact positions, label placement, their drawing (charts RFC, #91) | kernel, model | none |
| `tympan-export` | core | export | SVG writer; snapped drawing; PNG (and later GIF) encoding | kernel, model | `zeno`, `png`, `gif` |
| `tympan-engine` | core | engine | The pipeline, the report, trying fixes, Markdown staleness | all of the above | `serde_json` |
| `tympan` | edge | main | `main`: arguments, files, exit status | engine | none |

Dependencies point inward only: edge to core to kernel. `cargo tauten check` enforces the tiers
and the layer order (TAU-T rules). The stage crates (`source`, `kit`, `text`, `layout`,
`chart`, `export`) depend on `model` and never on each other; only `engine` knows them all. That star is
deliberate: once `model` is settled, the five stages can be built at the same time by different
people with disjoint files, each tested against the contract with hand-built values.

Core crates take the world as parameters (bytes in, bytes out, a writer). Only `tympan` reads
files, the environment or the clock. There is no clock, randomness or `HashMap` iteration
anywhere in the output path, so output is deterministic by construction.

### Platform

Linux x86_64 only, like the sibling projects. Byte-identical SVG is expected everywhere the
code builds, because the SVG path is integer. PNG bytes are promised only on Linux x86_64:
the rasteriser works in floating point.

## Compatibility and reversibility

Nothing is released, so nothing breaks. The crate split is cheap to change before 0.1.0 and
expensive after other crates depend on `model`'s types; `model` is therefore the first thing
built and reviewed. The JSON report and the source format are versioned contracts with their own
RFCs.

## Alternatives

- **A validator over D2 or hand SVG, and no new language.** This is the fallback, not the plan:
  if the 0.1.0 gallery does not clearly beat D2 0.12 with the same kit, the renderer stops and
  the kit and checker are kept (decision D-stop). The checker is built to stand alone for that
  reason.
- **One crate.** Simpler today, but it gives no enforced boundary around the proved code and no
  disjoint ownership for parallel work.
- **An automatic layout engine first.** Rejected by the owner's scope decision: it is the part
  competitors already do well and the part that proves nothing.
- **f64 geometry.** Rejected for the kernel (decision D1); see the kernel RFC.

## Evidence and rollout

The 0.1.0 milestone builds a thin slice first (boxes on a grid, SVG out, report out), then
edges, labels, PNG and the gallery. Issues: see the
[0.1.0 milestone](https://github.com/tympan-dev/tympan/milestone/1).

## Unresolved questions

None blocking. Whether the checker should also be offered as a stand-alone validator for
foreign SVG is decided after the gallery.

## Decision log

- 2026-12-23: Scope (typesetter, not a layout engine), integer kernel, TOML with grid areas,
  fit-content tracks, error and warning split, outlined SVG text, and architecture figures
  before sequence diagrams were accepted by the owner (D1 to D6 in
  [decisions](../spec/decisions.md)).
- 2026-12-23: The crate map, the star around `tympan-model`, the trust statement, the Linux
  x86_64 platform policy and the dependency choices in this RFC were accepted under the owner's
  delegation, 2026-12-23. They are open to the owner's revision.
- 2026-12-23: a stage crate `tympan-chart`, between `layout` and `export`, with the charts RFC
  (#91). Accepted under the owner's delegation.
