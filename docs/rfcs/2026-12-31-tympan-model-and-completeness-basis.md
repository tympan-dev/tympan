---
rfc: "2026-12-31-tympan-model-and-completeness-basis"
title: "The Tympan world model (M_tympan), completeness basis (B_tympan), modular Host Offer boundary, and decommissioning map"
status: accepted
implementation: not-started
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2027-01-01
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

1. **Two modular tools with an explicit bilateral Host Offer contract (honest today-vs-target boundary).**
   Tympan owns **2D spatial relational figures** (still SVG/PNG and `reveal` multi-frame/GIF, plus
   `tympan md` Markdown embedding); Frisket owns **linear prose, documents, slides, and Google
   Docs/Slides sync**.
   - **Reality on `main` today (`v0.12.2` / Frisket `1.2.x`):** Frisket calls `tympan-engine` as a
     library (`tympan_bridge.rs`), maintains its own `frisket-kernel` (`1/38,100` unit vs Tympan's
     `1/1024`), invokes only `tympan_kernel::print::print_size_holds`, and maintains a separate
     WCAG-checked palette in `frisket-kit`.
   - **Target modular foundation (`0.13-M2` `#507` + Frisket `#52`/`#56`/`#67`):** unify the shared
     kit/APCA contract in `tympan-kit`, align sub-units before Frisket `#56` so no second lossy
     rounding occurs, and connect the two tools through the **Bilateral Host Offer Re-Typesetting
     Protocol**:
     $$\text{HostOffer}(W_{\max}, H_{\max}, s_{\text{body}}, s_{\min}, \text{polarity}, \text{ground}, \Delta_{\text{px}}, \text{kit\_digest}) \to \text{Result}\langle\text{Placed}, \text{Report}\rangle$$
     specifying **both Tympan's duties** (re-typeset within $(W_{\max}, H_{\max})$ at $\ge s_{\min}$
     on $\Delta_{\text{px}}$ with `kit_digest`, or refuse cleanly with `G011` when explicit pins
     cannot fit) **and the Host's duties** (place at 1:1 `figure_parity_ok` scale without
     post-raster shrinking, on the exact offered `ground`/`polarity` and `kit_digest`; note that
     reflowing HTML/DOCX/Google viewers scale post-export and cannot inherit fixed-width guarantees).
   Fable's forced *Forme* merger (which pulled linear prose, Markdown syntax replacement, and Google
   Docs `live: bool` into Tympan's figure algebra) remains retired; the empirical reviews
   (`docs/foundation/review/REPORT.md`, `docs/foundation/look/REPORT.md`) are preserved as evidence.
2. **Five World Objects ($\mathcal{M}_{\text{tympan}}$):**
   - Multi-Sorted Ported Relational Instance $\mathcal{S} = (E, \text{Ports}, A, R, \text{loc})$
     (with total item-level source provenance `loc` and port attachments over entities and relation
     tuples) plus guarded relational projection operators
     $\mathcal{Q}(\mathcal{S}) ::= \text{filter} \mid \text{collapse} \mid \text{focus}$ and binary
     diff $\text{delta}(\mathcal{S}_0, \mathcal{S}_1)$ (where `collapse(g)` requires convexity on
     `order`/`tree` relations and wholeness on `set` zones, or refuses with a named diagnostic).
   - Perceptual Encodings (`Track`, `Metric`, `Enclose`, `Connect`, `Retinal`, `Annotate`), explicit
     spatial pins $\Pi$, and the **Ported View Interface**
     `(Measure, Tracks(t_X, t_Y), Ports, Obstacles, Floor)` (resolved in two passes: intrinsic track
     demands -> shared sibling track unification -> final `(w, h)` measurement, with Euler zones
     modeled as a non-laminar overlay layer over the laminar box tree).
   - Physical Medium $\mathcal{M} = (W, H, \Lambda, \Gamma, \Delta_{\text{px}}, \text{ppi}, s_{\text{body}}, s_{\min}, L^c_{\text{role}})$
     (width & height offer, photometric polarity/ground, normal + dichromacy + monochrome vision
     modes, pixel grid & density, host body scale, and role/size/weight-indexed APCA contrast
     `apca_threshold(role, size, weight)` — zero `live: bool`).
   - Unified Checked Scene $\Sigma_{\text{ink}}$ checked at a single choke point in `tympan-kernel`,
     paired with a runtime hull gate verifying every painted `Op` lies inside its checked `Scene`
     envelope.
   - **Claim-Erased Geometric Scene Decoder** $\mathcal{D}_{\mathcal{M}} : \text{erase}(\Sigma_{\text{ink}}) \to \text{Claims}$
     (replacing undefined "AST-blind perceptual JND/salience" prose with finite, decidable geometric
     depiction equivalences and an explicit enumerated list of forbidden false cues).
3. **Eight Falsifiable Laws (`A0` Liveness + `A1`–`A7`).** The bounded Alloy 6 model
   [`models/relational/TympanPercept.als`](../../models/relational/TympanPercept.als) checks the
   *design* of the checker for parts of **`A0`–`A5`**: for a small figure that passes the designed
   gates, a reader of the ink alone recovers what the source says, if the tool paints every thing,
   whole and with its own words and colours, and no two things have the same words. What of each law is in it is
   stated under [What the relational model checks](#what-the-relational-model-checks). It is not
   evidence about the code. Of **`A5`** it has only a definition: `tympan fmt` is planned (`#512`).
   **`A6`** (`--before` rank-inversion counting, `#513`) and **`A7`**
   (item-level `Loc`, `collet.loc.v1`, and MCP `outputSchema`, `#508`–`#511`) are planned: there is no
   proof and no enforcement yet.
4. **Core CLI Surface** (`check`, `render`, `query`, `fmt`, `fix`, `md`, `guide`/`schema`/`kit`, and
   `mcp` transport carrying `outputSchema` and `structuredContent`), gated by a **Relation-Law ×
   Encoding & View × Slot fixture verification suite** (`#518`, including held-out external figures).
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

### 5. Claim-Erased Geometric Scene Decoder $\mathcal{D}_{\mathcal{M}}$

$$\mathcal{D}_{\mathcal{M}} : (\text{erase}(\Sigma_{\text{ink}}), \mathcal{M}) \to \text{DecodedClaims}$$

Because `tympan_kernel::Scene` carries `from`, `to`, `role`, and `parent` fields, a crate-level
import ban on `tympan-source` alone does not make a reader blind to declared claims. Instead,
$\mathcal{D}_{\mathcal{M}}$ operates on $\text{erase}(\Sigma_{\text{ink}})$ (with semantic
edge/zone/group claims stripped, retaining only finished boxes, contours, curve pieces, heads,
coordinates, and colours) and verifies **concrete geometric depiction clauses** — one per relation
encoding — plus a **closed, enumerated set of forbidden false cues** (zero undefined "JND" or open
$\theta_{\text{Gestalt}}$ blocking heuristics):

1. **`Connect`:** route endpoints touch declared entity/port outlines (`check_sound_start`/`end`),
   arrowheads join route ends, and meeting curve pieces cross at **$\ge 30^\circ$ in local tangent
   cone** (closing chord-only kernel bug `#523`).
2. **`Enclose`:** every declared zone member lies strictly inside the zone's closed contour, every
   non-member stranger lies strictly outside (`#503`), and overlapping zone contours cross
   transversely without opaque/collinear occlusion.
3. **`Track` / `Order`:** relations carrying law `order` or `tree` map to strict coordinate
   monotonicity along the bound axis.
4. **`Metric`:** `Quant_ratio` values encoded by bar/mark length anchor at zero (`G015`).
5. **`Retinal`:** bound nominal/ordinal classes map to distinct chromatic roles (`slate` reserved
   exclusively for ungrouped items so unbound boxes never share an accidental chromatic hue).
6. **`Annotate`:** every floating label either carries an explicit leader / series-colour tie or
   sits strictly closer to its target than to any non-incident competing item by $\delta_{\text{attr}}$
   (`#504`).

## Eight Falsifiable Laws (`A0` Liveness + `A1`–`A7`) & Degenerate-Tool Stress Test

Every law is paired with the concrete degenerate tool $T_{\text{awful}}$ it defeats. The table states
the laws in full. Names in code such as `MisreadWrongBox` are commands of the relational model that
show the defect; which part of a law the model checks is in the table after this one. `A5`
(`#512`), `A6` (`#513`) and `A7` (`#508`–`#511`) are planned.

| Law | Formal Statement | Degenerate Tool $T_{\text{awful}}$ Defeated |
|---|---|---|
| **A0 · Non-Vacuous Liveness** | Every well-formed relational figure within stated room/floor bounds for each supported `(law × encoding)` and `(view × slot)` pair is accepted (`ok = true`). | `AlwaysRefuse` (`ok = false` on every input, which vacuously satisfies every safety-only `ok => ...` implication; the `Accepts*` runs). |
| **A1 · Zero Unchecked Ink & Hull Binding** | Every emitted `Op` (curves, heads, Euler zones, shapes) enters `tympan_kernel::check` on continuous and snapped grids, every `Op`'s hull lies inside its checked `Scene` item, and every theorem in `Calibrate.lean` guards a live checked property (never discarded). | `draw_free` curve/head bypass (`MisreadPhantomContour`, `MisreadDanglingArrow`), post-layout `zones.rs`, unsnapped curves in `raster.rs`, called-but-discarded checks (`!ok \|\| true`). |
| **A2 · Concrete Geometric Depiction & Enumerated False-Cue Ban** | `ok` holds only when all 6 concrete depiction clauses hold on $\text{erase}(\Sigma_{\text{ink}})$ (`sound` reserved for Lean-proved clauses) and zero enumerated false cues occur (stranger in zone, occluded zone contour, `< 30°` local-tangent curve crossing `#523`, unbound chromatic hue, non-zero ratio bar, phantom unowned boxes). | Zone swallowing stranger (`trials/zone.toml`, `RefusedNoRoom`), occluded zone (`MisreadHiddenZone`), cubic hugging a line at `0.85°` with `90°` chords (`#523`, `MisreadShallowCrossing`), an edge drawn to another box (`MisreadWrongBox`), arbitrary chromatic hue on ungrouped boxes. |
| **A3 · Role-Indexed Contrast, Multi-Channel Gamut & Voronoi Attribution** | Em-size floor (`print_size_exact`, `G011`), role/size/weight-indexed APCA `apca_threshold(role, size, weight)`, true-grey neutral `slate` (`>= 10` normal, `#489`), **multi-channel class discriminability** per vision mode (normal, dichromacy, monochrome: hue distance OR secondary label/dash/shape/spatial channel), local-tangent crossings $\ge 30^\circ$, and Voronoi/leader label attribution (excluding incident endpoints). | Ambiguous labels (`MisreadLabel`, `MisreadLabelAtOwnEnd`), 3.2 pt labels, cyan/slate `9.9 < 10` light-line proximity (`MisreadInMonochrome`), or an unsatisfiable monochrome-hue-only rule (`AcceptsMonochromeGroups` passes) that rejects Tympan's own 8-hue kit (where 26/36 line pairs have greyscale $|\Delta L|\times 100 < 10$). |
| **A4 · Compositional View Closure & Bilateral Host Offer** | Views compose via two-pass `(Measure, Tracks, Ports, Obstacles, Floor)` (laminar boxes + Euler zone overlay layer); bilateral `HostOffer(W_max, H_max, s_body, s_min, ground, polarity, px_ratio, kit_digest)` binds both Tympan's re-typesetting/refusal duty and the Host's 1:1 `figure_parity_ok` placement duty. | Post-raster photograph shrinking to 3.2 pt in Frisket (`MisreadShrunkByHost`); `judged.rs:79-105` 4-mode exclusion. |
| **A5 · Canonical `fmt` & Order Invariance** | Two sources $s_1, s_2$ with equivalent content, views, and pins (with explicit `id`s on parallel multi-edges; topological rank scoped to `order`/`tree` laws) satisfy `fmt(s_1) = fmt(s_2)` *iff* they carry equal semantic content, and produce identical derived layout and bytes. | Order-sensitive `noOpFmt` (`fmt(s) = s`) and meaning-collapsing constant `fmt(s) = c`, plus declaration-order layout seeding. |
| **A6 · Checkable Mental-Map Stability** | Relative to `--before s0` or pins $\Pi$, `stability::count_inversions` reports the exact orthogonal rank-inversion count (`Loc`-annotated) and preserves zero inversions among untouched acyclic items. | Unchecked "shuffle all and claim forced" heuristics or silent reshuffling on mid-flow insertion (`#464`). |
| **A7 · Total Item-Level `Loc` & Collet $\mathcal{B}_2$ Pipe Plane** | Total non-null `Loc` pointing to the offending item/key span (`FileRoot` restricted to a closed list of whole-file codes); `-` stdin/stdout; `--locs` (`collet.loc.v1`); `--debug-svg` watermarked draft on `!ok` (amendment to P9); `query`; `--kit-default`; MCP `outputSchema`. | 17–18 `location: None` sites, blanket `1:1` `FileRoot` dummy locations, 2,221-LOC unused `tympan.plan/v1-draft`, unschematized MCP text blobs. |

### What the relational model checks

The model keeps three vocabularies apart: the meaning of the source, the checked scene with its ink,
and a reader whose functions are of ink alone. An honest tool turns meaning into claims and claims
into paint; gates judge claims against geometry. The asserts for boxes, zones, edges, groups and
labels say that the reading of an accepted figure equals the meaning. Those for order, smudging,
placement and the cramped slot say less, as the table states.

**The gates are the checker as designed.** Not in the code yet: zones (`#503`), attribution
(`#504`), kit looks (`#494`), the offer (`#507`), and the rule that no line starts where the head of
another lands (`#542`), on which the edge asserts rest.

**Taken of the tool and the source, checked by nothing:** every box, zone and note is painted
(`#543`); paint fills its claimed rectangle to within a step; the words, hues and signs painted are
the source's; the claims given to the checker are the source's; no two things have the same words
(`#544`). A tool that breaks one of these is not stopped by any gate. For each, a `Limit_*` run of the
model shows an accepted figure that is then misread.

**Everything is bounded**, and each check has a scope of its own. The third column is part of what a
check says.

| Law | In the model | Largest figure checked | Not in the model |
|---|---|---|---|
| **A0** | Some chosen figures are drawn and accepted: crossing lines, a self-loop with a pair both ways, parallel lines, overlapping zones, nested zones, a zone round a stranger, labels, monochrome groups, a placed picture. A zone round a stranger in a slot with room for one row is refused. | The refusal: three boxes, one zone, 10 steps | That *every* figure within bounds is accepted. |
| **A1** | No words, box or line lies on a box or on words, and only zones are under a zone's fill, whoever painted it, on any one raster. | Two boxes, a zone, a line, two labels, 7 steps | Strokes; a zone's border over words (`Limit_BorderOnWords`); lines on lines; `Calibrate.lean`. |
| **A2** | Boxes, zones (also nested and overlapping ones) and edges are read exactly: none missing and no phantom. Every stated order is read. | Boxes: 4. Order: 4 boxes, 9 steps. Zones: 2, with 4 boxes, 13 steps. Edges: 2 between 2 boxes, 5 steps | Orders that are seen and not stated: the reader sees them and the model does not forbid it (`Limit_UnstatedOrder`). A line that ends on the middle of another (`Limit_TouchingLines`). Two lines with four different boxes. The ratio baseline (`G015`), trees and nested containers, notched contours, lines with no head or two. |
| **A3** | Groups and ungrouped boxes are read exactly in normal, dichromatic and monochrome vision; a label is read as its target's and nothing else's. | Groups: 4 boxes. Labels: one label, with 3 boxes and a line, or 2 boxes and 2 lines, 7 steps | Contrast by role and size; leaders and series-colour ties; labels beside each other. |
| **A4** | A picture that the host places as it was offered, which is at 1:1 on the offered ground, is whole, its type is legible and its colours show. This is close to the definition of "placed". | Two boxes, 5 steps | View closure, `polarity`, `px_ratio`, `kit_digest`. |
| **A5** (planned) | Nothing about Tympan: there is no `tympan fmt` yet. The model shows that a writer which emits the entries in the order of their keys would keep the meaning, be idempotent, and give the same bytes exactly for the same meaning. | 4 entries on 4 lines | The command (`#512`), derived layout, and that the output bytes do not depend on order. |

[`models/relational/calibrate.py`](../../models/relational/calibrate.py) runs the model and then
tauten's `alloy-referee`, which makes its own mutants and reports clauses no assert needs and asserts
that restate a gate.

## Six Orthogonal CLI Morphisms

| Morphism | Role | Pipe / Machine Plane |
|---|---|---|
| `tympan check` | Verify source + medium + Host Offer -> `tympan.report/v1` | `-` stdin, `--locs` (`collet.loc.v1`), `--debug-svg` on `!ok` |
| `tympan render` | Emit verified SVG / PNG / GIF (refuses bytes on `!ok`) | `-` stdin/stdout (`--format svg\|png`), Host Offer flags, `1.5x` |
| `tympan query` | Inspect ink & constraints (`--read`, `--why ID`, `--at X,Y`, `--delta`) | `-` stdin, JSON/JSONL, zero prose scraping |
| `tympan fmt` | Canonical idempotent TOML formatter (`A5`); planned (`#512`) | `-` stdin/stdout or in-place |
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

**Non-Circular Fixture & Matrix Verification (`#518`):**
1. **Expressiveness & Nesting Matrices:** Every supported `(relation law × encoding)` cell and
   `(view kind × container slot)` cell has an executable fixture that must be accepted (`A0`
   liveness) and decode cleanly through the claim-erased geometric decoder $\mathcal{D}_{\mathcal{M}}$
   (`A2`), plus **held-out external figures** not authored as roadmap backlog items.
2. **Real Negative-Control Calibration (never self-confessing flags):** Planted broken scenes and
   mutants (several are shown as figures in `models/relational/TympanPercept.als`: ink outside the
   checked scene, stranger in zone, occluded zone contour, chord-only `#523` shallow crossing, wrong
   box, and host post-raster shrink) are to be rejected by running the real checker
   and decoder—never by inspecting a self-declared `bypasses_kernel = true` metadata flag.
3. **Shipped Surfaces Retained:** `tympan md` (Markdown embedding + staleness check) and `reveal`
   multi-frame/GIF rendering remain first-class supported surfaces alongside still SVG/PNG.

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

- **2027-01-01 (`#501`):** The relational model is rebuilt: its asserts had been the gates in other words.
  What it checks of each law is now stated beside the laws, with what it takes for granted, and `A5`, `A6` and `A7` are called planned.
- **2026-12-31:** Accepted by the owner (superseding `2026-12-31-forme-foundation`,
  `2026-12-31-reachability-gate`, and `2026-12-31-one-engine`). Establishes $\mathcal{M}_{\text{tympan}}$,
  $\mathcal{B}_{\text{tympan}}$, the modular Tympan/Frisket Host Offer boundary, and the complete
  Decommissioning & Coherence Map (`#501`).
