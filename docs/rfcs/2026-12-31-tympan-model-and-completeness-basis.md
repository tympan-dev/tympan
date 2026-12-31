---
rfc: "2026-12-31-tympan-model-and-completeness-basis"
title: "The Tympan world model (M_tympan), completeness basis (B_tympan), modular Host Offer boundary, and decommissioning map"
status: accepted
implementation: not-started
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/501
milestone: "0.13-M1: Unified Checked Scene & Kernel Closure"
supersedes:
  - "2026-12-31-forme-foundation"
  - "2026-12-31-reachability-gate"
  - "2026-12-31-one-engine"
superseded_by: []
blocked_on: []
---

# RFC: The Tympan world model ($\mathcal{M}_{\text{tympan}}$), completeness basis ($\mathcal{B}_{\text{tympan}}$), modular Host Offer boundary, and decommissioning map

## Summary and motivation

**Decision.** Establish **$\mathcal{M}_{\text{tympan}}$** as the formal mathematical model of
Tympan, **$\mathcal{B}_{\text{tympan}}$** as its non-circular executable completeness and
irredundancy basis, and a strict **modular boundary** between Tympan and Frisket:

1. **Two modular tools over one shared Ring-0/1 foundation.** Tympan owns **2D spatial relational
   figures**; Frisket owns **linear prose, documents, slides, and Google Docs/Slides sync**. They
   share one Ring-0/1 stack (`tympan-kernel`, `tympan-kit`, `tympan-text`, `tympan-export`) and
   communicate across the **Host Offer Re-Typesetting Protocol**
   `(W_max, s_body, polarity, ground) -> PlacedScene`. Fable's forced *Forme* merger (which pulled
   linear prose, Markdown syntax replacement, and Google Docs `live: bool` into Tympan's figure
   algebra) is retired; Fable's empirical reviews (`docs/foundation/review/REPORT.md` and
   `docs/foundation/look/REPORT.md`) are preserved as evidence.
2. **Five World Objects ($\mathcal{M}_{\text{tympan}}$):**
   - Multi-Sorted Ported Relational Instance $\mathcal{S} = (E, \text{Ports}, A, R, \text{loc})$
     with closed relational projection algebra
     $\mathcal{Q}(\mathcal{S}) ::= \text{filter} \mid \text{collapse} \mid \text{focus} \mid \text{delta}$.
   - Six Orthogonal Perceptual Encodings (`Track`, `Metric`, `Enclose`, `Connect`, `Retinal`,
     `Annotate`), explicit spatial pins $\Pi$, and the **Closed 4-Tuple View Interface**
     `(Measure, Tracks(t_X, t_Y), Ports, Floor)`.
   - Physical Medium $\mathcal{M} = (W, H, \Lambda, \Gamma, \Delta_{\text{px}}, s_{\text{body}}, s_{\min}, L^c_{\min})$
     (photometric polarity, CVD/monochrome gamut, pixel grid, host body scale — zero `live: bool`).
   - Unified Kernel Scene $\Sigma_{\text{ink}}$ checked at a single choke point in `tympan-kernel`.
   - AST-Blind Perceptual Ink Reader $\mathcal{P}_{\mathcal{M}} : \Sigma_{\text{ink}} \to \text{Percept}$.
3. **Seven Minimal Orthogonal Axioms (`A1`–`A7`),** each stress-tested against degenerate tools
   ($T_{\text{awful}}$) so no vacuous law survives.
4. **Six Orthogonal CLI Morphisms** (`check`, `render`, `query`, `fmt`, `fix`, `guide`/`schema`,
   plus `mcp` carrying `outputSchema` and `structuredContent`), gated by a **non-circular 36-task
   executable completeness & irredundancy suite** (`docs/basis/{tools,tasks}.toml` +
   `tests/basis.rs`).
5. **Zero-Leftover Decommissioning.** Every bypassed check, proved-but-dead kernel helper, draft
   format, and legacy dual-track audited in `crates/`, `proofs/`, and `docs/` is scheduled for
   deletion in the same PR that lands its replacement.

**Why Fable's *Forme* draft was superseded.** Five concrete structural defects were identified:
- **Degenerate-tool loophole (`read_B`):** treating position/hue/weight as "quiet channels"
  allowed an `ok` figure to exhibit strong false Gestalt alignment, clustering, or hue collisions.
- **Broken 3-tuple view interface:** `(size, anchors, assumptions)` could not express shared grid
  tracks across sibling views (`Track`) or export ordered boundary ports $\partial e$ through
  nested enclosures (`Enclose`), making tables, swimlanes, sequences, and timelines impossible to
  compose cleanly.
- **Axiom contradiction (L8 vs written-order seeding):** `2026-12-31-derived-layout.md` seeded the
  solver from TOML declaration order, directly breaking Law L8 (commuting patches / order
  invariance).
- **Unchecked kernel bypasses & proved dead code:** curved routes/arrowheads bypass `Scene` via
  `draw_free` (`crates/tympan-layout/src/route/paint/line.rs:97`), `[zone.*]` bypasses `Scene` in
  `zones.rs`, `raster.rs` never snaps/re-checks curves, and `proofs/Calibrate.lean` calibrates
  functions with zero live production callers (`soft_backdrop_member_contained`,
  `adaptive_scallop_hull_ok`, `port_departure_ok`).
- **Forced Tympan+Frisket merger:** merging linear prose, Markdown authoring, and Google Docs
  `live: bool` sync corrupted the 2D relational figure substrate without solving Frisket's own
  reflow semantics.

## The Five World Objects ($\mathcal{M}_{\text{tympan}}$)

### 1. Multi-Sorted Ported Relational Instance $\mathcal{S}$ and Projection Algebra $\mathcal{Q}(\mathcal{S})$

$$\mathcal{S} = (E, \text{Ports}, A, R, \text{loc})$$

- $E$: finite set of typed entities with stable canonical identifiers.
- $\text{Ports}$: ordered boundary ports $\partial e$ attached to any entity $e \in E$ (box sides,
  table/slot rows, zone perimeters, edge midpoints, chart marks).
- $A$: partial attributes typed over explicit measurement scales:
  `Nom | Ord | Quant_ratio | Quant_interval | Span | Text` (distinguishing ratio quantities that
  require a zero baseline on length marks from interval quantities that do not).
- $R$: **identified relation tuples** (supporting multi-edges, ordered sequence message steps,
  hyper-membership in overlapping Euler zones, and acyclic hierarchies) with explicit laws
  (`order | tree | set | graph`).
- $\text{loc}$: bijective source provenance mapping every entity, port, attribute, relation tuple,
  and spatial pin to its exact `(file, byte_span, line, col)` in source.

**Closed Relational Projection Algebra:**

$$\mathcal{Q}(\mathcal{S}) ::= \text{filter}(p) \mid \text{collapse}(g) \mid \text{focus}(e, k) \mid \text{delta}(\mathcal{S}_0, \mathcal{S}_1)$$

Every projection maps a valid instance $\mathcal{S}$ to a valid instance $\mathcal{S}'$ preserving
all `loc` pointers and lifting incident cross-boundary edges onto the collapsed entity's ports
$\partial g$.

### 2. Six Orthogonal Perceptual Encodings, Pins $\Pi$, and Closed 4-Tuple View Interface

| Encoding | Perceptual Channel | Primary Relational Role |
|---|---|---|
| `Track` | Ordered 1D/2D shared tracks (rows, columns, lanes) | `order`, aligned matrices, swimlanes, tables |
| `Metric` | Quantitative / temporal coordinate axes | `Quant_ratio`, `Quant_interval`, `Span`, charts, timelines, sequences |
| `Enclose` | Nested containers & overlapping Euler contours | `tree`, `set` (including non-adjacent / shared members) |
| `Connect` | Orthogonal, direct, or certified Bézier connectors with heads | `graph`, `order`, multi-edges, row-to-row links |
| `Retinal` | Hue, lightness, stroke weight, dash, shape, marker | `Nom`, `Ord` (legend synthesized automatically, never hand-drifted) |
| `Annotate` | Anchored captions, callouts, badges, bands, reference levels | Remarks bound strictly to a target via Voronoi margin |

Explicit spatial **pins** $\Pi$ (`areas`, `before`, `above`, `align_with`, explicit ports) record
what the author *requires* of placement; everything unpinned is derived canonically.

**Closed 4-Tuple View Interface** (repairing Fable's broken 3-tuple):

$$\text{ViewInterface}(V) = \bigl(\text{Measure}(W_{\text{offer}}),\; \text{Tracks}(t_X, t_Y),\; \text{Ports}(\partial V),\; \text{Floor}(s_{\min}, \Lambda, \Gamma)\bigr)$$

A parent view interacts with any child view exclusively through these four projections:
1. `Measure`: deterministic size `(w, h)` for offered width $W_{\text{offer}}$.
2. `Tracks(t_X, t_Y)`: shared X/Y track unification constraints so sibling views align grids,
   tables, swimlanes, sequence lifelines, and timeline lanes.
3. `Ports`: exported ordered boundary ports $\partial V$ through which outer `Connect` and
   `Annotate` primitives attach without breaking encapsulation.
4. `Floor`: minimum legible type scale $s_{\min}$ and photometric ground/polarity contract.

### 3. Physical Medium $\mathcal{M}$

$$\mathcal{M} = (W, H, \Lambda, \Gamma, \Delta_{\text{px}}, s_{\text{body}}, s_{\min}, L^c_{\min})$$

Width and height offer $(W, H)$, photometric polarity & ground $\Lambda$, color-vision gamut
$\Gamma$ (sRGB + deuteranopia / protanopia / tritanopia / monochrome discriminability
$\delta_{\text{CVD}}$), pixel grid $\Delta_{\text{px}}$ (`1x`, `1.5x`, `2x`, `3x`), host body type
size $s_{\text{body}}$, minimum legible type floor $s_{\min}$, and APCA contrast floor
$L^c_{\min}$. Reflowing collaborative editors (`live: bool`) are explicitly outside $\mathcal{M}$.

### 4. Unified Kernel Scene $\Sigma_{\text{ink}}$

A single integer-geometry `CheckedScene` in `tympan-kernel` holding every painted primitive:
boxes (`Solid | BorderlessGroup | SoftBackdrop`), labels with anchors, orthogonal route segments
and marks, certified `CurvePiece` segments and curved arrowheads, `ShapeEnvelope` slots and port
departures, strokes, and Euler zone contours. No renderer may paint an `Op` that did not pass
`tympan_kernel::check` on both the continuous sub-unit grid and the snapped device-pixel grid.

### 5. AST-Blind Perceptual Ink Reader $\mathcal{P}_{\mathcal{M}}$

$$\mathcal{P}_{\mathcal{M}} : (\Sigma_{\text{ink}}, \mathcal{M}) \to \text{Percept}$$

Structurally isolated by `tauten.v2.toml` so it **cannot import `Figure` or `tympan-source`**. It
recovers entities, connectivity, Euler containment, scale values, Voronoi label bindings, and
salient unbound Gestalt cues strictly from finished ink geometry and photometric attributes.

## Seven Minimal Orthogonal Axioms (`A1`–`A7`) & Degenerate-Tool Stress Test

Every axiom is paired with a concrete degenerate tool $T_{\text{awful}}$ it must defeat:

| Axiom | Formal Statement | Degenerate Tool $T_{\text{awful}}$ Defeated |
|---|---|---|
| **A1 · Zero Unchecked Ink** | Every rendered `Op` (curves, arrowheads, Euler zones, shape boundaries) is projected into $\Sigma_{\text{ink}}$ and certified by `tympan_kernel::check` before and after pixel snapping; every public calibrated function in `Calibrate.lean` has live production callers. | `draw_free` curve/arrowhead bypass (`paint/line.rs:97`), post-layout `zones.rs`, unsnapped curve collisions in `raster.rs`, dead calibrated proofs (`soft_backdrop_member_contained`). |
| **A2 · Bidirectional Perceptual Faithfulness** | $\text{ok}(s, \mathcal{M}) \implies \mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}}) = \mathcal{S}$ above JND **and** zero salient false Gestalt cues on unbound channels (spurious alignment, proximity clustering, occluded Euler contours, truncated ratio-scale bars). | Fable's `read_B` quiet-channel loophole (drawing misleading accidental grouping or hiding zone #1 behind zone #2 while reporting `ok`). |
| **A3 · Perceptual Legibility & Voronoi Attribution** | $k \cdot s_x \ge s_{\min}$, $|L^c| \ge L^c_{\min}$, $\Delta E_{\Gamma}(c_i, c_j) \ge \delta_{\text{CVD}}$, transverse crossings ($\ge 30^\circ$), and Voronoi attribution $d(L, \text{target}) + \delta_{\text{attr}} \le \min_{x \neq \text{target}} d(L, x)$. | Equidistant ambiguous edge labels, faint dark-theme borders, cyan/slate CVD collisions, 3.2 pt labels, acute grazing curves. |
| **A4 · Compositional Closure & Host Re-Typesetting** | Any view over the 6 encodings embeds in any cell/container via the 4-tuple interface without mode exclusions; any Host Offer `(W_max, s_body, polarity, ground)` re-typesets and re-checks natively. | Post-raster photograph shrinking to 3.2 pt in Frisket pages/slides; `S003`/`S012` 4-mode exclusion in `judged.rs:79-105`. |
| **A5 · Declaration-Order Invariance** | Permuting unordered declarations in $\mathcal{S}$ leaves derived layout and output bytes invariant via canonical topological + lexical-ID tie-breaking; `tympan fmt` is idempotent and meaning-preserving. | Declaration-order seeding in `tympan-arrange` contradicting commuting patches (L8). |
| **A6 · Bounded Mental-Map Stability** | Relative to `--before s0` or pins $\Pi$, layout minimizes orthogonal rank inversions and route homotopy flips on surviving entities/edges, explicitly reporting every forced flip with `Loc`. | Inserting one step in a workflow reshuffling untouched nodes or silently flipping feedback edges. |
| **A7 · Bijective `Loc` Provenance & Collet $\mathcal{B}_2$ Closure** | 100% non-null `Loc` on every diagnostic and tight constraint; `-` stdin/stdout streaming; `--locs` (`collet.loc.v1` JSONL); `--debug-svg` watermarked collision draft on `!ok`; `query --read \| --why \| --at`; `--kit-default`; MCP `outputSchema` + `structuredContent`. | 18 `location: None` diagnostics, prose-scraping CLI output, 2,221-LOC unused `tympan.plan/v1-draft`, unschematized MCP text blobs. |

## Six Orthogonal CLI Morphisms

| Morphism | Role | Pipe / Machine Plane |
|---|---|---|
| `tympan check` | Verify source + medium + Host Offer -> `tympan.report/v1` | `-` stdin, `--locs` (`collet.loc.v1`), `--debug-svg` on `!ok` |
| `tympan render` | Emit verified SVG / PNG / GIF (refuses bytes on `!ok`) | `-` stdin/stdout (`--format svg\|png`), Host Offer flags, `1.5x` |
| `tympan query` | Inspect ink & constraints (`--read`, `--why ID`, `--at X,Y`, `--delta`) | `-` stdin, JSON/JSONL, zero prose scraping |
| `tympan fmt` | Canonical idempotent TOML formatter (`A5`) | `-` stdin/stdout or in-place |
| `tympan fix` | Apply kernel-tried fixes only (never inserts `[[allow]]`) | `-` stdin/stdout or in-place |
| `tympan guide` / `schema` / `kit` | Self-describing docs, JSON Schemas, `--kit-default`, `kit check` | Deterministic stdout, zero temp files |
| `tympan mcp` | Structured MCP transport over the 6 morphisms | Strict `outputSchema` + `structuredContent` on every tool |

## Non-Circular Executable Completeness & Irredundancy Basis ($\mathcal{B}_{\text{tympan}}$)

Completeness is grounded in `docs/basis/tools.toml`, `docs/basis/tasks.toml`, and pure
`tests/basis.rs` (`include_str!`, `effects = []` in `tauten.v2.toml`). Every task must compose in
**$k \le 3$ stages** under zero-scraping and zero-unchecked-ink closure filters, verified
**AST-blind** against $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$:

- **Group I — Graph, Hierarchy & Flow (`T01`–`T06`):** `T01` branching process + curved feedback;
  `T02` 3-level org/DAG strict hierarchy; `T03` mid-flow insertion under `--before` stability;
  `T04` declaration-order permutation invariance + `fmt`; `T05` swimlanes; `T06` state machine
  with self-loop, reciprocal pairs, and multi-edges.
- **Group II — Overlapping Sets & Euler Enclosures (`T07`–`T10`):** `T07` non-adjacent zone
  excluding stranger (`G05`); `T08` two overlapping zones sharing a member with transverse
  contours (`G04`); `T09` 3-level nested containers with cross-boundary ports $\partial e$;
  `T10` zone with header/footer title bands beside framed `[key]`.
- **Group III — Quantitative Scales, Charts, Sequences & Timelines (`T11`–`T16`):** `T11` ratio
  bar chart (`G015` + whole ticks); `T12` multi-series line/area chart with band accent & direct
  series labels; `T13` scatter/quadrant with Voronoi-attributed callouts; `T14` sequence diagram;
  `T15` project timeline with dependencies; `T16` ER/UML `slots` cards with row-to-row port links.
- **Group IV — Compositional Closure & Host Offer (`T17`–`T22`):** `T17` chart inside diagram
  node; `T18` sequence beside architecture boxes with cross-links (`G15`); `T19` timeline inside
  diagram (`G16`); `T20` 3×3 table + bulleted list inside box (`G14`/`G18`); `T21` edges targeting
  zone/edge midpoint/callout/chart mark (`G17`); `T22` Host Offer re-typesetting across narrow
  document column (`280u`/`10.5pt`), dark slide (`480u`/`18pt`), and standalone `830px` card.
- **Group V — Perceptual Faithfulness, Photometric & Projections (`T23`–`T28`):** `T23` CVD/mono
  palette & true-grey slate; `T24` salient unbound Gestalt negative control; `T25` Voronoi label
  attribution in dense graph; `T26` crisp 1x/1.5x/2x/3x SVG & snapped PNG with curved edges;
  `T27` relational `filter` & `focus` projection; `T28` relational `collapse` & `delta` projection.
- **Group VI — Operational Agent & Collet $\mathcal{B}_2$ Closure (`T29`–`T36`):** `T29` stdin/stdout
  `-` pipeline; `T30` `--locs` (`collet.loc.v1` JSONL, 0 null `Loc`); `T31` `--debug-svg`
  watermarked overlay on `!ok`; `T32` `query --why ID` & `--at X,Y`; `T33` `query --read`;
  `T34` `fix` pipe loop; `T35` `--kit-default` + `kit check`; `T36` MCP `outputSchema` validation.

**Irredundancy & Negative-Control Calibration (`tests/basis.rs`):**
1. Removing any owned Tympan CLI morphism (`check`, `render`, `query`, `fmt`, `fix`, `guide`/`kit`,
   `mcp`) MUST cause at least one task in `T01`–`T36` to fail reachability.
2. Injecting any planted degenerate tool ($T_{\text{awful}}$ violating `A1`–`A7`) MUST fail the
   basis gate.

## Decommissioning & Coherence Map (Audited Read-Only 2026-12-31)

Every legacy bypass, dead proof, draft format, and dual-track audited in `crates/`, `proofs/`, and
`docs/` MUST be deleted in the **same PR** that lands its replacement:

| Legacy Path / Artifact | Audit Finding (2026-12-31) | Replaced By | Deleted In |
|---|---|---|---|
| `crates/tympan-layout/src/route/paint/line.rs:97` (`draw_free`), `paint.rs:73` | Emits `OpKind::Curve` & arrowheads outside `Scene` | Unified `CheckedScene` (`A1`) | `#502` (M1) |
| `crates/tympan-engine/src/curve_check.rs` (309 LOC) | Unproved out-of-kernel curve patch (`ENDPOINT_TOL`, `location: None`) | Kernel curve checks in `tympan_kernel::check` | `#502` (M1) |
| `crates/tympan-engine/src/raster.rs:274` unsnapped curve gap | `attempt()` never snaps/checks `OpKind::Curve` or curved arrowheads | Snapped curve + head checking in `CheckedScene` | `#502` (M1) |
| `crates/tympan-layout/src/scene/zones.rs` post-layout backdrops & `scallop.rs:156` `debug_assert!` | `[zone.*]` never enters `Scene`; `BoxKind::SoftBackdrop` has 0 emitters; `soft_backdrop_member_contained` has 0 prod callers; `adaptive_scallop_hull_ok` is `debug_assert!`-only | First-class kernel-checked `SoftBackdrop` Euler zones + live-caller gate | `#503`, `#505` (M1) |
| 17 calibrated functions in `proofs/Calibrate.lean` without direct external prod callers (`port_departure_ok`, `soft_backdrop_member_contained`, internal helpers) | No mechanical check prevents proved dead code | `Calibrate.lean` live-caller gate (direct or transitive from live public kernel entrypoint) | `#505` (M1) |
| AST-backed `reading` summary (`crates/tympan-engine/src/reading` summary) | Reads `Figure` AST; omits zones, slots, callouts (`#466`) | AST-blind $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$ (`tauten.v2.toml`-isolated) | `#506` (M2) |
| 18 `location: None` emitters across 14 files (`sink.rs`, `layout/lib.rs`, `sequence/{lib,paint}.rs`, `shape_pack/audit.rs`, `kitcheck.rs`, `raster.rs`, `findings.rs`, `curve_check.rs`, `colors.rs`, `entry.rs`, `apply.rs`, `chart_embed.rs`) | Violates A7 bijective provenance | Required non-null `Location` / `LocKind` | `#508` (M3) |
| `crates/tympan-model/src/plan.rs` (547 LOC), `crates/tympan-engine/src/plan.rs` + `plan/` (1,674 LOC), `tests/plan.rs`, `plan_golden/`, `--plan`, `docs/guide/plan.md`, `X004` | 2,221 LOC of `tympan.plan/v1-draft` with 0 real consumers (`#312`) | `CheckedScene`, Host Offer (`#507`), `tympan query` (`#510`); keep `X004` reserved | `#510` (M3) |
| Declaration-order seeding in `crates/tympan-arrange/src/search/seeds.rs` & standalone `tympan arrange` write-back | Contradicts A5 / L8 commuting patches | Canonical topological+ID derived layout + `tympan fmt` (`A5`) + `--before` (`A6`) | `#512` (M4) |
| 18 unpromoted warning modules in `crates/tympan-engine/src/reading/*.rs` & `detour.rs` (`W022`–`W041`) | 166/173 uncured warnings on 56 committed figures | Single calibrated scalar Taste Cost + top-3 breakdown (codes `W022`–`W041` reserved) | `#514` (M4) |
| `docs/foundation/Forme.lean` (13.5 KB) | Unlinked Lean sketch over toy model, not shipped Rust | Rust-extracted Lean proofs for 4-tuple Ported View IR | `#515` (M5) |
| 4-way mode exclusion in `crates/tympan-engine/src/pipeline/judged.rs:79-105`, `S003`/`S012` cross-mode refusals, `chart_embed.rs` hack | Prevents composing sequences, timelines, charts, tables, and boxes | Closed 4-tuple Ported View IR + unified `CheckedScene` | `#516` (M5) |
| Ad-hoc D2/Typst table as completeness definition in `docs/spec/coverage.md` | Feature-chasing instead of formal completeness | `docs/basis/{tools,tasks}.toml` + `tests/basis.rs` (D2/Typst demoted to appendix) | `#518` (M5) |
| Any remaining orphaned docs, fixtures, or wiki drift | Narrative drift | Closing Coherence, Dead-Code & Narrative Audit | `#519` (M5) |

## Proof obligations

Each companion RFC owns the concrete Rust functions, Lean theorems, and mutants for its milestone:
- M1 (`2026-12-31-unified-checked-scene-and-kernel-closure.md`): curve/head/shape/Euler/Voronoi
  proofs + `Calibrate.lean` live-caller gate (`#502`–`#505`).
- M2 (`2026-12-31-ast-blind-reader-and-host-offer.md`): `tauten.v2.toml` AST-blindness boundary +
  `print_size_exact` Host Offer wiring (`#506`–`#507`).
- M3 (`2026-12-31-collet-b2-pipe-plane-and-provenance.md`): `#[tauten::persisted]` locks for
  non-null `Loc`, `collet.loc.v1`, `query`, and MCP `outputSchema` (`#508`–`#511`).
- M4/M5 (`2026-12-31-order-invariant-layout-and-ported-view-ir.md`): 4-tuple Ported View IR Lean
  proofs over shipped Rust (`#512`–`#517`) + executable `tests/basis.rs` (`#518`).

## Design and boundaries

Crate ring hierarchy stays strictly inward (`tympan-kernel` -> `tympan-model` -> independent stage
crates -> `tympan-engine` -> `tympan` edge binary), enforced by `tauten.v2.toml` with zero
ratchets. Frisket depends on Ring-0/1 crates and calls Tympan through the Host Offer protocol;
Tympan never depends on Frisket, Google Docs, or prose pagination.

## Compatibility and reversibility

Pre-1.0, zero external users. Diagnostic codes remain permanently reserved per Hard Rule 7 (retired
`X004`, `W018`, `W022`–`W041` are never reused). Existing valid TOML figures remain valid or receive
a tried fix.

## Alternatives

- **Merge Tympan and Frisket into *Forme* (retired 2026-12-31):** rejected because linear reflowing
  prose, Markdown authoring, and Google Docs `live: bool` sync fight Tympan's 2D finite checked
  scene substrate.
- **Keep feature-parity chasing against D2/Typst:** rejected because it produced unchecked bypasses
  (`draw_free`, `zones.rs`) and 2,221 LOC of unused draft plans without closing fidelity.

## Evidence and rollout

Five sequential milestones tracked in Master Epic `#501`:
1. `0.13-M1: Unified Checked Scene & Kernel Closure` (`#502`–`#505`, `#463`)
2. `0.13-M2: AST-Blind Ink Reader, Host Offer & Register Crispness` (`#506`–`#507`, Register `#484`, `#486`–`#494`)
3. `0.13-M3: Collet B2 Pipe Plane, Loc Provenance & Debug Tooling` (`#508`–`#511`)
4. `0.14-M4: Order-Invariant Layout, Mental-Map & Unified Taste Cost` (`#512`–`#514`)
5. `0.14-M5: Closed Ported View IR, Relational Projections & Non-Circular Basis Gate` (`#515`–`#520`, closing with Coherence Audit `#519` and `tympan.dev` update `#520`)

## Unresolved questions

Genuine open questions are tracked on the wiki's
[Open Questions](https://github.com/tympan-dev/tympan/wiki/Open-Questions) page (calibrated
thresholds for salient unbound Gestalt rejection $\theta_{\text{Gestalt}}$, optimal Voronoi
margin $\delta_{\text{attr}}$, and owner visual sign-off on Register's 1u/2u stroke trial `#486`).

## Decision log

- **2026-12-31:** Accepted by the owner (superseding `2026-12-31-forme-foundation`,
  `2026-12-31-reachability-gate`, and `2026-12-31-one-engine`). Establishes $\mathcal{M}_{\text{tympan}}$,
  $\mathcal{B}_{\text{tympan}}$, the modular Tympan/Frisket Host Offer boundary, and the complete
  Decommissioning & Coherence Map (`#501`).
