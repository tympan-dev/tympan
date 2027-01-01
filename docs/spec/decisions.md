# Decision log

Decisions that shape Tympan, with who made them. A design lives in its RFC; this file is the
short list to check before proposing something that contradicts one.

## Accepted by the owner, 2026-12-23

| # | Decision | Recorded in |
|---|---|---|
| D1 | Kernel geometry is integers, unit 1/1024 of a scene unit, with a canvas cap that rules out overflow. Text widths round up before checking, so rounding can cause a false alarm but never a false `ok`. Glyph outlines, curves, gradients and antialiasing stay in floating point outside the kernel; curves are checked by a conservative outline. | [kernel](../rfcs/2026-12-23-kernel-and-checker.md) |
| D2 | The source is TOML with CSS-like grid areas. Nested boxes stay flat: each box is its own table with its own areas. Edges are an ordered array of tables. | [source and kit](../rfcs/2026-12-23-source-and-kit.md) |
| D3 | Tracks fit their content by default and are fixed on request. | [source and kit](../rfcs/2026-12-23-source-and-kit.md) |
| D4 | Geometry problems are errors, taste issues are warnings, and exceptions are declared in the source with a reason. | [kernel](../rfcs/2026-12-23-kernel-and-checker.md), [diagnostics](../rfcs/2026-12-23-diagnostics-and-cli.md) |
| D5 | SVG text is outlined by default; selectable text is an option. | [export](../rfcs/2026-12-23-export-and-snapping.md) |
| D6 | Architecture figures, pipelines and feedback loops first; sequence diagrams second. | [architecture](../rfcs/2026-12-23-architecture.md) |

Also settled with the owner in the same discussion:

- **Scope.** The author states the arrangement; Tympan measures, sizes, routes, places labels,
  checks and draws. It is not an automatic layout engine. Auto-layout may come later as a helper
  that proposes a grid.
- **Outputs.** SVG and PNG first; Markdown embedding through committed images plus a staleness
  check; GIF next.
- **Wanted.** Overrides for gaps, sizes, ports, waypoints and exact offsets, all still checked;
  diagnostics with stable codes, exact measurements, source locations and fixes tried before
  being offered; one polished kit in light and dark with plain boxes as well as symbols; pixel
  snapping per export size; prove the checker first.
- **Verification.** Formally verified as far as is feasible, on the shipped Rust through Charon
  and Aeneas, scheduled so proofs do not delay the first real renders. TLA+ does not apply to a
  batch compiler.
- **D-stop.** If about ten gallery figures are not clearly better than D2 0.12 with the same kit
  at the end of the first milestone, stop the renderer and keep only the kit and the checker.
  **Answered 2026-12-23: continue** (#30). Tympan stays a full tool, to be maintained for the long
  run. Priority from here: refining a figure in small steps, with each change checked and nothing
  else moving.
- **Ground to cover** (owner, 2026-12-23): what D2 and Typst are used for in diagrams, while
  leading on correctness, vibrant and beautiful output, and work with agents. Tracked in
  [coverage](coverage.md).
- **Charts** (owner, 2026-12-23): charts from data, line charts first, are part of Tympan. Series
  are named at their line ends, with horizontal gridlines only and no frame.
- **Math** (owner, 2026-12-23): math in labels is wanted, as a nice-to-have, after emphasis and
  code (#95).
- **Iris and blue** (owner, 2026-12-23): iris is darker and more violet and blue lighter, so that
  the two are told apart, also by colour-blind readers. Figures in those hues change shade and
  nothing else (#108, [vocabulary](../rfcs/2026-12-23-vocabulary.md)).
- **Delegation.** Agents working on Tympan may accept RFCs, merge, and manage issues and
  milestones. The owner can overrule.

## Accepted under the owner's delegation, 2026-12-23

Proposals by the founding agent. Each is open to the owner's revision.

| # | Decision | Recorded in |
|---|---|---|
| P1 | Nine crates in a star around `tympan-model`: stage crates depend on the model and never on each other; only the engine knows them all. | architecture |
| P2 | Linux x86_64 only. SVG bytes are expected stable everywhere; PNG bytes are promised only there. | architecture |
| P3 | The kernel sees only axis-aligned rectangles with roles (box, label, segment, mark). Coordinates are `i32` sub-units with magnitude at most 2^27; a scene has at most 4,096 items. | kernel |
| P4 | Rules G001 to G009 and their meanings; perpendicular crossings are a warning, running along another edge is an error. | kernel |
| P5 | An `[[allow]]` that matches nothing is an error (A001). | kernel, source |
| P6 | Theorem list T0 to T7 and its schedule: soundness for boxes and labels in 0.1.0 off the render path; routes, exactness, tracks, snapping and print size in 0.2.0. | kernel |
| P7 | Figures name kit roles only; raw fonts and colours live in kits. Sizes in the source have at most three decimal places. | source and kit |
| P8 | Key names and the override table (`columns`, `gap`, `align`, `offset`, `from_port`, `lane`, `via`, `label_offset`, `[figure.target]`). The syntax freezes at 1.0; until then P18 holds (amended 2026-12-24). | source and kit |
| P9 | Report `tympan.report/v1`; codes of one letter and three digits in classes S, K, T, G, A, W, X, I; exit statuses 0, 1, 2; a failed run writes nothing. | diagnostics |
| P10 | Snapping rounds to the nearest device pixel with ties upward, snaps text as a block, and the snapped scene is checked again. PNG limits: 16,384 pixels a side, 64 million in all. | export |
| P11 | Third parties: `toml` 1.x, `harfrust` and `skrifa` for text, `zeno`, `png` and `gif` for rasters (export RFC), `serde` and `serde_json`. None in the kernel. | architecture |
| P12 | The built-in kit starts from DM Sans and Space Grotesk (SIL Open Font License) and the prototype's four-hue palette (eight hues since P17). | source and kit |
| P13 | A declared type-size target that is not met is an error (G011), since the author stated the requirement. | diagnostics |
| P14 | Edges may share a line by naming a `trunk`; lanes can name an inner gap (`row:2`, `column:3`); a self-loop is an edge from a box to itself; containers choose where their `heading` sits. Added after the gallery baselines (#15). | kernel, source and kit |
| P15 | Charts: a label touching any line or point and bars not starting at zero are errors; labels are placed automatically; `[[allow]]` with a reason excuses one. | charts |
| P16 | Charts are drawn with exact integer positions and nothing paints over data; slanted lines are checked by an exact stroke rule, tested outside the kernel until it is proved there. | charts |
| P17 | Hues red, green, pink and cyan; line styles dashed, dotted and thick; `from_head` and `to_head`, every head in one box per style; ten box shapes, and words without a box, judged by their bounding rectangle, with lines attaching only where the outline meets it, so the kernel does not change. | [vocabulary](../rfcs/2026-12-23-vocabulary.md) |

## Accepted under the owner's delegation, 2026-12-24

| # | Decision | Recorded in |
|---|---|---|
| P18 | Amends P8 and the report's freeze. Until 1.0 the format is not frozen, but it does not break in silence: a figure or kit that is `ok` in one release is read in the next with the same meaning, or gets a named diagnostic that gives the rewrite as a tried fix, and the release notes list it. Drawings may improve between releases. The schema `tympan.report/v1` only gains keys. Formats marked draft (the drawing plan) are outside this. At 1.0 the syntax freezes. | [source and kit](../rfcs/2026-12-23-source-and-kit.md), [diagnostics](../rfcs/2026-12-23-diagnostics-and-cli.md), #100 |

## Accepted under the owner's delegation, 2026-12-25

From the first report of real use of 0.2.0. Each is open to the owner's revision.

| # | Decision | Recorded in |
|---|---|---|
| P19 | An `[[allow]]` may name a warning, by its code and items, with a reason; unused, it is A001 like any other. The report lists what was excused, geometry findings included, and `--deny-warnings` counts only warnings that are not. No flag and no switch for a whole code. The kernel does not change. | [accepted warnings](../rfcs/2026-12-25-accepted-warnings.md) |
| P20 | An edge that states no `id` is named by its ends, `desk>shelf`, with `~2` for a second edge with the same ends. `edge[n]` in an `[[allow]]` is refused with the rewrite as a tried fix. A subject's `path` keeps the place in the file. | [edge ids](../rfcs/2026-12-25-edge-ids.md) |
| P21 | A box takes `border = "dashed"`, `"dotted"` or `"thick"`, on any shape; `thick` is the emphasis. `shape = "text"` is a box of words alone, placed in `areas` like any box. A glow is declined: a blur has no edge to check. | [borders and words](../rfcs/2026-12-25-borders-and-words.md) |
| P22 | `render --transparent` leaves the paper out of an SVG or a PNG and is refused for a GIF. The figure is drawn and measured for its theme, and the report says that the paper was left out. | [export](../rfcs/2026-12-23-export-and-snapping.md) |
| P23 | A timeline is a kind of chart: lanes, spans, points and `after`. `to` is the end of the stretch it names. An item earlier than what it comes after is an error. Bars, words and arrows reach the kernel as boxes, labels and edges. | [timelines](../rfcs/2026-12-25-timelines.md) |
| P24 | `reveal = N` on a box or an edge says in which frame it first appears; `render --frames` writes a picture a frame and a GIF fades between them. One layout serves all frames and the kernel checks each. | [frames](../rfcs/2026-12-25-frames.md) |

Declined the same day, each with what would reopen it in the issue named:

| Asked for | Why not | Recorded in |
|---|---|---|
| A font in a kit without its SHA-256 | The digest is what ties a figure's bytes to its font. A missing digest is offered as a tried fix instead | #324 |
| A style key on a chart's reference line | Reference lines are dashed already, and colour and name tell two apart | #323 |
| A drawing plan for a chart alone | Another app shows a chart as a picture; `check` alone validates it | #327 |
| Ridgeline plots | `panels = true` sets series one above another on shared scales, and nothing is hidden | #331 |

## Accepted after the critique of 0.4.0, 2026-12-27

The owner asked for [a critique](../studies/critique-0.4.0.md) with nothing held back, heard its direction and
approved the set; the RFCs were accepted under the owner's delegation. Two of them amend the owner's own
rulings: P25 the scope sentence, and P26 D4. The owner overruled one point: what users of the tool asked
for is not frozen, so a chart inside a diagram (#232), heat maps (#331) and a key (#332) stay active beside
the core work.

| # | Decision | Recorded in |
|---|---|---|
| P25 | The author may state meaning and leave the grid to `tympan arrange`, which searches, checks and writes `areas` back. The stored figure is always a stated grid; there is no `auto`. Replaces the scope sentence "not an automatic layout engine". | [arrange](../rfcs/2026-12-27-arrange.md) |
| P26 | Reading rules measure what a careful reader would call wrong. Each lands as a warning, cure or no cure, and blocks only once the engine cures 90 % of its findings and under 5 % are false on the benchmark. Crossings, hues and flow never block. `ok` stays the verdict, with `sound` and `clean` beside it. Amends D4 and P9. | [reading rules](../rfcs/2026-12-27-reading-rules.md) |
| P27 | `check` judges the figure at the width it is shown at, 830 where none is stated, and in every theme. Nothing is enlarged unless asked. W005 is retired for W014. | [check at the shown size](../rfcs/2026-12-27-check-at-the-shown-size.md) |
| P28 | `tympan fix` applies tried fixes one after another and keeps those that leave the figure no worse. It never adds an `[[allow]]`. | [fix command](../rfcs/2026-12-27-fix-command.md) |
| P29 | Every report says the placed figure in words. | [the figure in words](../rfcs/2026-12-27-the-figure-in-words.md) |
| P30 | Lines are neutral unless a colour is stated; forks no longer depend on colour or shape; `[[key]]` says what colours and styles mean, and an entry that names nothing drawn is an error. | [neutral lines and a key](../rfcs/2026-12-27-neutral-lines-and-a-key.md) |
| P31 | Words wrap by default at a measure the kit states; `\n` and `wrap = false` override. | [words wrap](../rfcs/2026-12-27-words-wrap.md) |
| P32 | A box takes its own width on a short scale and no longer fills its column; containers in a row share top and height; round and slanted shapes do not stretch. D3 stands: tracks still fit their content. | [sizes and shapes](../rfcs/2026-12-27-sizes-and-shapes.md) |
| P33 | `` `code` ``, `**bold**` and `*italic*` in every label, with DM Sans's own italic and a face for code in the built-in kit. A stated exception to P18: a label that holds paired marks is read anew. | [code and bold](../rfcs/2026-12-27-code-and-bold.md) |
| P34 | Ports are assigned for a whole side: even, ins and outs apart, a to-and-fro pair side by side, clear of headings. | [ports per side](../rfcs/2026-12-27-ports-per-side.md) |
| P35 | Global deterministic 1D separation-constraint solver for X and Y placement across containers, with automatic soft alignment for cross-container edges and symmetric tree centering, plus symmetric explicit `align_with`; fixes write relations, not offsets. | [alignment by relation](../rfcs/2026-12-27-alignment-by-relation.md) |
| P36 | Editorial look pass moved to `0.6.0`: 830px-native type scale (`20/14/12/11`), unified typeface family (Inter / IBM Plex evaluated on specimen), deterministic APCA (`L^c`) contrast calculus + deep Variant B dark solids, paper-relative OKLab tints + dark warm hue-shift + calm borders & near-neutral box ink, `role = "primary" | "quiet"`, depth-stepped containers, crossing & container-border halos, linear-light vector compositing in `png.rs`, raster-only `fit.rs` (unfitted optical SVGs), and neutral sequence lifelines. | [the look](../rfcs/2026-12-27-the-look.md) |
| P37 | Settled collision rules move into the kernel with proofs (#394, scheduled after `0.6.0` visual/layout settle); reading rules stay out of it, and the kernel stays small and focused on geometry soundness. T7 is struck and replaced by an exhaustive test. | [settled rules in the kernel](../rfcs/2026-12-27-settled-rules-in-the-kernel.md) |
| P38 | The core diagrams come first until the benchmark of briefs meets its targets. Apart from #232, #331 and #332 in `0.5.0`, charts, timelines, math, frames, GIF and the drawing plan take defects, not new features. The plan stays a draft (#312). | #395, #396 |

## Accepted with owner approval (layout, typography & colour calculus revision), 2026-12-27

| # | Decision | Recorded in |
|---|---|---|
| P39 | `tympan arrange` (#42) uses Network-Simplex layering + Barycenter crossing minimization + deterministic exact SAT/branch-and-bound discrete grid placement for compact grids (`<= 25` boxes) before Stage 2 full checks. | [arrange](../rfcs/2026-12-27-arrange.md) |
| P40 | Selectable SVG text (`#36`, optional `--selectable-text` with subsetted WOFF2 data-URI embedding) moves from `Later` into `0.7.0`, keeping outlined SVG as the default (`D5`). | #36, [export](../rfcs/2026-12-23-export-and-snapping.md) |
| P41 | `0.5.0` remains unchanged to unblock charts (`#232`, `#331`) and core fixes; `0.6.0` leads with the full visual/typography/APCA colour/global constraint-alignment pass (`#393`, `#388`, `#389`, `#87`, `#409`, `#391`, `#390`, `#369`, `#411`, `#374`); `0.7.0` delivers full reading rules (`#392`), selectable SVG text (`#36`) and settled kernel proofs (`#394`); `0.8.0` delivers exact SAT-backed `tympan arrange` (`#42`), rule promotion (`#412`) and MCP (`#410`). | #103 |

## Accepted with owner approval (visual authority, composable primitives, shape libraries & formal stack), 2026-12-29

Following side-by-side comparisons against publication-grade architectural diagrams, the owner
reaffirmed the north star (**best diagramming tool for agents — beautiful diagrams all the way**),
lifted pre-1.0 backward-compatibility constraints (zero external users), and prioritized Lean 4,
Alloy 6 and TLA+ formal design before execution.

| # | Decision | Recorded in |
|---|---|---|
| P42 | Three-layer formal verification stack: **Lean 4** (`tympan-kernel` v2 via Charon/Aeneas + in-Lean calibration, zero axioms) for unbounded computational geometry; **Alloy 6** (`spec/*.als`) for cross-stage relational & DSL algebra; **TLA+ / TLC** (`spec/*.tla`) for stateful iterative/concurrency protocols (`tympan fix`, `tympan arrange`, `tympan mcp`), calibrated via `bounded.toml`/`bounded.json` and checked offline in `scripts/gate`. Revises the 2026-12-23 note that TLA+ does not apply. | [kernel v2 & bounded specs](../rfcs/2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md), #422, #423 |
| P43 | `tympan-kernel` v2 adds `CurvePiece` (`Line \| Quad \| Cubic`) checked by exact integer Wang-Trisection $L_\infty$ flatness intersected with Bernstein Control Hull and 4-axis Minkowski/Helly SAT ($\ge 30^\circ$ crossing cone), generic `ShapeEnvelope` (`ConvexPart` + `HalfPlane` + `boundary` + `PortSpan`, retiring unproved engine `K009`/`G017` checks and absorbing `#233`), `BoxKind` (`Solid \| BorderlessGroup \| SoftBackdrop`), and `Label.anchor` (`G019 caption-detached`). Reopens curved & slanted lines with proved soundness. | [kernel v2 & bounded specs](../rfcs/2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md), #423, #428 |
| P44 | Clean breaking cut to **Tympan Source v2** on standard TOML 1.1 + flat IDs + `inside.rs` span-tracked micro-grammars (`edges = '''...'''`, `slots = '''...'''`): orthogonal `surface`/`border`/`shape`/`accent`, `[figure].subtitle`, semantic `target = "column" \| "wide" \| "slide"`, container `heading` modes & `footer`, borderless `surface = "none"` subgrids, Bluefish-style `[zone.*] over = [...]` backdrops, `[callout.*]` anchored captions, placeable `[key]` cards in `areas`, `copies`/`ellipsis`, and unified `slots` cards (absorbing `#88`). Amends P18 pre-1.0 compatibility for this redesign. | [surface v2 & primitives](../rfcs/2026-12-29-surface-v2-and-composable-primitives.md), #425, #426, #88 |
| P45 | Hermetic cross-figure reuse & extensible shapes: local/imported `[preset.*]` (`use`), loop-free `[component.*]`, relative local `imports` (`ReadDir` capability, DAG depth `<= 4`, transitive SHA-256 in `md check`), and declarative parametric `[shape.<name>]` templates lowered to `ShapeEnvelope` with load-time containment & port checks (`K011`–`K012`). Supersedes the 2026-12-27 decline of `#90` and delivers `#233` declaratively via `packs/editorial.toml`. | [shape libraries & imports](../rfcs/2026-12-29-shape-libraries-and-hermetic-imports.md), #427, #233 |
| P46 | Editorial Kit v2.1 calibration & reading-rule fixes: flip figure-ground stroke weights (`card 1.5`, `default edge 1.5`, `primary/thick 2.5` composable with dashes, `container/quiet edge 1.0`), raise wrap measures (`box 136`, `note 136/220`, `edge 108`) and modular `widths`, define 4-tier OKLab surfaces (`wash`/`card`/`tint`/`solid`), add `label`/`note` parting & `[text.group]` italic/banner mode, fix `W038`/`W040`/`W024` false positives, and ship opt-in `route = "curve"`, `route = "direct"`, `--` quiet ties, and `join = "whisker"`. | [editorial kit v2.1](../rfcs/2026-12-29-editorial-kit-v21-and-reading-calibration.md), #424, #428 |
| P47 | Milestone sequencing (amending P41): `0.8.0` delivers the formal verification stack, Kernel v2, Kit v2.1, Surface v2, composable building blocks, hermetic shape packs and certified curves (`#422`–`#428`, `#88`, `#233`); `0.9.0` delivers `tympan arrange` (`#42`), benchmark (`#395`), rule promotion (`#412`) and `tympan mcp` (`#410`) against the settled v2 grammar. | #103 |

## Accepted by the owner (the foundation — Forme draft, superseded later same day), 2026-12-31

After a review of both tools from first principles ([report](../foundation/review/REPORT.md)).
Decisions `P48`–`P53` were **superseded on 2026-12-31** by `P55`–`P60` below (retiring the forced
*Forme* merger while preserving the empirical reports and `P54` Register).

| # | Decision | Recorded in |
|---|---|---|
| P48 | *(Superseded by P55)* One written model of content, medium and reading; admission rule. | [foundation](../rfcs/2026-12-31-forme-foundation.md) |
| P49 | *(Superseded by P56, P57)* `ok` means bound channels read as source states. | [fidelity](../rfcs/2026-12-31-fidelity.md) |
| P50 | *(Superseded by P55)* 37-task mixed Tympan/Frisket gate and experiments. | [gate](../rfcs/2026-12-31-reachability-gate.md) |
| P51 | *(Superseded by P59)* 3-tuple view algebra and optional Forme notation. | [algebra](../rfcs/2026-12-31-view-algebra.md) |
| P52 | *(Superseded by P59)* Derived layout seeded from written order; taste as cost. | [derived layout](../rfcs/2026-12-31-derived-layout.md) |
| P53 | *(Superseded by P55, P57)* Merged one engine for figures, pages and slides. | [one engine](../rfcs/2026-12-31-one-engine.md) |
| P54 | **Active.** The look stays and is refined ("Register"): a figure is set again for the room it gets, and one renderer and kit serve figures, pages and slides. Strokes of whole units and a true grey, which change part of P46, are a trial that the owner decides by eye (#486). Scheduled in `0.13-M2`. | [register](../rfcs/2026-12-31-register.md) |

## Accepted by the owner ($\mathcal{M}_{\text{tympan}}$ & $\mathcal{B}_{\text{tympan}}$ formalization), 2026-12-31

Supersedes `P48`–`P53` (preserving `P54` Register and the empirical audit reports in
`docs/foundation/{review,look}/REPORT.md`). Explained in the [wiki](https://github.com/tympan-dev/tympan/wiki)
and tracked in Master Epic `#501`.

| # | Decision | Recorded in |
|---|---|---|
| P55 | **Modular Tympan / Frisket boundary & $\mathcal{M}_{\text{tympan}}$ / $\mathcal{B}_{\text{tympan}}$.** Keep Tympan (2D spatial relational figures) and Frisket (linear prose, slides, Docs sync) as two modular tools sharing one Ring-0/1 stack (`tympan-kernel`, `tympan-kit`, `tympan-text`, `tympan-export`) connected by the Host Offer Re-Typesetting Protocol. Retire Forme's forced prose/Docs `live: bool` merger. Gate completeness with a non-circular 36-task spatial + operational basis (`docs/basis/{tools,tasks}.toml` + `tests/basis.rs`, $k \le 3$, irredundancy & negative-control calibration). | [world model & basis](../rfcs/2026-12-31-tympan-model-and-completeness-basis.md) |
| P56 | **Axiom A1 (Zero Unchecked Ink) & kernel A3.** Promote curves, curved arrowheads, `SoftBackdrop` Euler zones (with foreign separation & $\ge 30^\circ$ contour transversality), `ShapeEnvelope` departures, and Voronoi label attribution into `tympan_kernel::Scene` both before and after pixel snapping; enforce a `Calibrate.lean` live-caller gate (zero proved dead code); delete `draw_free`, `curve_check.rs`, and post-layout `zones.rs`. | [unified checked scene](../rfcs/2026-12-31-unified-checked-scene-and-kernel-closure.md) |
| P57 | **Axiom A2 (AST-Blind Perceptual Ink Reader) & Host Offer (`A4`).** Build `tauten.v2.toml`-isolated $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$ closing the `read_B` quiet-channel loophole via salient unbound Gestalt cue rejection and ratio-zero enforcement. Ship the Host Offer Re-Typesetting Protocol `(W_max, s_body, polarity, ground) -> PlacedScene` killing 3.2 pt post-raster shrinking. | [AST-blind reader & Host Offer](../rfcs/2026-12-31-ast-blind-reader-and-host-offer.md) |
| P58 | **Axiom A7 (Bijective `Loc` Provenance & Collet $\mathcal{B}_2$ Closure).** Eliminate all `location: None` diagnostics; ship `-` stdin/stdout streaming, `--locs` (`collet.loc.v1` JSONL), `--debug-svg` watermarked collision overlays on `!ok`, `tympan query --read \| --why \| --at`, `--kit-default`, and MCP `outputSchema` + `structuredContent`. Decommission the unused 2,221-LOC draft `tympan.plan/v1` (`#312`, keeping `X004` reserved). | [Collet B2 & provenance](../rfcs/2026-12-31-collet-b2-pipe-plane-and-provenance.md) |
| P59 | **Axioms A5/A6 (Order-Invariant Layout & Mental-Map Stability) & Unified Taste Cost.** Resolve L8 vs written-order seeding via canonical topological+ID layout and idempotent `tympan fmt`; minimize orthogonal inversions & route homotopy flips relative to `--before s0` or pins $\Pi$; replace unpromoted `W022`–`W041` reading warnings with one calibrated scalar Taste Cost (keeping codes reserved). | [order-invariant layout & ported view IR](../rfcs/2026-12-31-order-invariant-layout-and-ported-view-ir.md) |
| P60 | **Intra-Figure Compositional Closure (`A4`) & Relational Projections $\mathcal{Q}(\mathcal{S})$.** Ship the closed 4-tuple Ported View IR `(Measure, Tracks(t_X, t_Y), Ports, Floor)` with Rust-extracted Lean proofs (retiring `docs/foundation/Forme.lean`), unify all figure kinds & boundary ports $\partial e$ (killing `S003`/`S012` 4-mode dispatch in `judged.rs`), and add `filter \| collapse \| focus \| delta`. | [order-invariant layout & ported view IR](../rfcs/2026-12-31-order-invariant-layout-and-ported-view-ir.md) |

## Accepted by the owner (world charter), 2027-01-01

| # | Decision | Recorded in |
|---|---|---|
| P61 | The world charter is accepted as proposed: the choices it marks "proposed" are in force. Questions it leaves open stay open. Where it records evidence against a choice, a revision is expected when the first checks are run, and is proposed to the owner, never made by an agent (`#501`). | [world charter](../foundation/world-charter.md) |

Not pursued, each with what would reopen it in the issue named: the way back from another app (#296), Display P3 (#46). Later, without a release: PDF (#46), Arabic, Hebrew and CJK (#45), importing Mermaid, stand-alone foreign SVG validator (#43).
