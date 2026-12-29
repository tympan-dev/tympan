---
rfc: "2026-12-29-surface-v2-and-composable-primitives"
title: "Tympan Source v2: orthogonal surface/border/shape axes, span-tracked edges and composable building blocks"
status: accepted
implementation: not-started
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-29
issue: https://github.com/tympan-dev/tympan/issues/425
milestone: "0.8.0"
supersedes:
  - "2026-12-25-borders-and-words"
superseded_by: []
blocked_on: []
---

# RFC: Tympan Source v2: orthogonal surface/border/shape axes, span-tracked edges and composable building blocks

## Summary and motivation

**Decision.** Make a clean breaking cut to **Tympan Source v2**—staying on **100% valid TOML 1.1**
with flat box IDs and 2D `areas`, while eliminating ad-hoc mutual exclusions and introducing
orthogonal, Bluefish-inspired composable building blocks:

1. **Span-tracked `edges = '''...'''` micro-grammar (`#425`):** Uses `tympan-source/src/inside.rs`
   (`Text::of` byte-offset map already proven on `[sequence].steps` and `table`) to write crisp
   1-line connections (`a -> b: "label" [route = "curve", style = "dashed"]`, `a -- b`, `a <-> b`,
   `a ~> b`, chains `a -> b -> c`, slot ports `card.row -> target`, and whisker fan-outs
   `hub -> a, b, c [join = "whisker"]`), cutting figure verbosity by 50–65% while keeping `[[edge]]`
   as the equivalent expanded form and preserving 100% surgical `tympan fix` byte spans.
2. **Orthogonal chrome axes (`#425`):** Decouple `surface` (`"card" | "tint" | "solid" | "wash" |
   "none"`), `border` (`"solid" | "dashed" | "dotted" | "double" | "none"` composable with weight
   and `role = "primary"`), `shape` (valid on boxes *and* zones/containers via `ShapeEnvelope`),
   directional `accent = "w" | "n"`, container `heading` modes (`"inset" | "banner" | "badge"`),
   container `footer`, `[figure].subtitle`, and semantic `target = "column" | "wide" | "slide"`.
3. **Composable layout & content building blocks (`#426`, `#88`):**
   - **Borderless subgrids:** any container with `surface = "none"` lowers to `BoxKind::BorderlessGroup`
     (default `padding = 0` when unlabelled), decoupling nested clusters from root grid tracks.
   - **Unified `slots = '''...'''` card primitive (`#88`):** vertical compartment/slot cards with
     highlighted rows (`surface = "tint"`, `color`), `---` dividers, `meta`/`badge` columns,
     `... N more` omission rows, and `box.slot` row-level ports—unifying record cards, queues,
     lists, and UML classes alongside existing ER `table`.
   - **Non-hierarchical `[zone.<id>]` (`over = [...]`):** Bluefish `Contain` / Bubble-Set soft
     backdrop regions over arbitrary nodes (with optional `shape = "cloud-backdrop"`, `surface =
     "wash"`, `border = "none"`, `heading`, `footer`), painted behind boxes and edges.
   - **Box-anchored `[callout.<id>]` (`to`, `side`, `gap`, `leader`):** External notes attached via
     local separation constraints and checked by `Label.anchor` without hijacking grid tracks.
   - **Placeable `[key]` card in `areas`:** Titled, framed legend card (`title`, `surface`,
     `columns`, `entries`, supporting `role` swatches) placed directly in any `areas` quadrant when
     `key` is named in the grid (and falling back to a compact footer strip otherwise).
   - **Multiplicity primitives:** `copies = 2..4` stepped card echoes and `kind = "ellipsis"`
     auto-oriented `⋯` / `⋮` tokens.

**Problem.** Side-by-side comparisons against publication-grade human architecture diagrams showed
that Tympan v1 forced agents into structural compromises: no borderless subgrids (creating huge
track-coupling dead voids and forcing distinct sibling stores into one node), no soft backdrop
zones (`S013` forbids `shape` on containers), no compact highlighted-row record cards (`table` is
SQL-only), no `[figure].subtitle`, unframed bottom-only `[[key]]`, `border = "dashed"` cancelling
`role = "primary"`, and 5-line `[[edge]]` boilerplate.

**Why TOML 1.1 + `inside.rs` instead of KDL / D2 / Typst / a two-layer DSL.**
- *Bluefish* (Pollock et al., ACM UIST 2024) demonstrates that diagrams are overlapping relational
  hypergraphs, not single-parent trees: flat IDs in TOML let one box participate simultaneously in
  `areas`, `[zone.*]`, `align_with`, `[callout.*]`, and `edges` without tree-nesting friction.
- LLMs achieve ~99% first-shot syntax accuracy on TOML 1.1 vs. 82–90% on KDL 2.0 or custom DSLs.
- Surgical `tympan fix` / `tympan arrange` requires an invertible byte-span bijection (`Located<T>`)
  that Turing-complete DSLs (Typst/Nickel) break and two-layer `.tym -> .toml` IRs desynchronize.
- `inside.rs` already maps characters inside `'''...'''` to exact file byte offsets with zero new
  dependencies.

**Outside.** Kernel geometry proofs (`2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md`),
imported shape libraries (`2026-12-29-shape-libraries-and-hermetic-imports.md`), and kit v2.1
calibration (`2026-12-29-editorial-kit-v21-and-reading-calibration.md`).

## Observable behaviour

```toml herbarium.toml
[figure]
title = "Regional herbarium digitization and seed exchange"
subtitle = "Optical intake, voucher verification and federated archive sync"
alt = "Specimens enter a record card whose flagged slot triggers a curved excursion to manual curation; verified vouchers pass through a dashed pipeline into replicated vaults and a partner cloud."
target = "wide"

areas = """
intake   verify   vault_a   partner_north
intake   verify   vault_b   partner_south
key      verify   vault_gap .
key      curation vault_n   .
"""

[box.intake]
label = "Specimen packet"
color = "blue"
accent = "w"
slots = '''
barcode:  "Tray and collector ID"       [meta = "scan"]
optics:   "600 dpi flatbed plate"       [meta = "TIFF"]
---
flagged:  "**Unresolved taxon**"        [meta = "review", surface = "tint", color = "orange"]
locality: "Coordinates and elevation"   [meta = "WGS84"]
'''

[box.verify]
label = "Voucher pipeline"
surface = "wash"
color = "iris"
border = "dashed"
heading = { at = "nw", mode = "banner" }
footer = "Batch window: 15 min"
areas = """
ocr
matcher
mint
"""

[box.ocr]
[box.matcher]
label = "Flora index match"
role = "primary"
color = "iris"
[box.mint]
label = "Catalog URI mint"

[box.curation]
label = "Botanist review bench"
color = "orange"
border = "dashed"

[callout.curation_note]
to = "curation"
side = "s"
label = "*Holds batch token up to 48 h*"

[box]
vault_a   = { shape = "cylinder", color = "jade", label = "Vault A", note = "primary" }
vault_b   = { shape = "cylinder", color = "jade", label = "Vault B", note = "mirror" }
vault_gap = { kind = "ellipsis" }
vault_n   = { shape = "cylinder", color = "jade", label = "Vault N", note = "cold archive" }
partner_north = { color = "cyan", label = "Alpine seed bank", copies = 2 }
partner_south = { color = "cyan", label = "Coastal arboretum" }

[zone.exchange]
over = ["partner_north", "partner_south"]
shape = "cloud-backdrop"
surface = "wash"
color = "cyan"
border = "none"
label = "Federated exchange"
heading = "n"

[key]
title = "Notation"
surface = "card"
entries = [
  { color = "orange", surface = "tint", label = "Manual excursion" },
  { color = "iris", border = "dashed", label = "Voucher subsystem" },
  { color = "jade", shape = "cylinder", label = "Replicated vaults" },
  { color = "cyan", surface = "wash", label = "Partner exchange zone" },
]

edges = '''
intake -> ocr: "plates"
ocr -> matcher -> mint
intake.flagged ~> curation: "ambiguous binomial" [route = "curve", lane = "below", color = "orange", style = "dashed"]
curation ~> matcher: "curated ID"                [route = "curve", color = "orange", style = "dashed"]
mint -> vault_a, vault_b, vault_n: "replicate"   [join = "whisker"]
vault_a -> partner_north: "manifest"
vault_b -> partner_south: "manifest"
'''
```

- **Span-tracked diagnostics & fixes:** A syntax or reference error inside `edges = '''...'''` or
  `slots = '''...'''` points to the exact line and column inside the TOML file via `inside.rs`,
  and `tympan fix` edits the exact byte span without rewriting unrelated lines.
- **Borderless subgrid:** Setting `surface = "none"` (and `border = "none"`, implied when
  `surface = "none"`) on any container creates an invisible local grid with `padding = 0` (when
  unlabelled), letting unrelated sibling stacks live in independent local rows/columns.
- **Composable border + role:** `role = "primary"` with `border = "dashed"` renders a prominent
  primary-weight dashed border instead of suppressing the primary stroke boost.

## Proof obligations

- **Kernel soundness (delegated to RFC `2026-12-29-kernel-v2-curves-shapes-and-bounded-specs`):**
  - Borderless subgrids lower to `BoxKind::BorderlessGroup`; `[zone.*]` lowers to
    `BoxKind::SoftBackdrop` (or `StrokeGroupKind::PassBox` when cross-cutting container trees);
    `[callout.*]` lowers to `Role::Label` with `anchor = Some(target_box)`; highlighted `slots`
    lower to child `Role::Box` + `Role::Label` inside the card's `slot`; `[key]` cards lower to
    `BoxKind::Solid` holding swatches and labels; `copies = N` expands the box's checked `rect`
    outward while keeping `slot` inside the front face.
- **Relational verification (`spec/SceneAlgebra.als`):** Verified in Alloy 6 that `reveal`
  monotonicity holds across `parent`, `anchor`, `BorderlessGroup`, `[zone.*]`, and `[key]` cards
  so no frame can emit orphan callouts or `A002` legend mismatches.
- **Tested:** `inside.rs` span roundtrips, `tympan fix` surgical edits inside `edges` and `slots`,
  4x pixel audits in `tests/audit/tests/pixels.rs`, and `crates/tympan/tests/guide.rs`.

## Design and boundaries

- **`tympan-model`:**
  - `Figure`: gains `subtitle: Option<Located<String>>`, `zones: Vec<ZoneDecl>`,
    `callouts: Vec<CalloutDecl>`, `key_card: Option<KeyCardDecl>`, `target` semantic presets.
  - `BoxDecl`: gains `surface: Option<Located<Surface>>`, `border: Option<Located<BorderSpec>>`
    (composable pattern + weight), `accent: Option<Located<Side>>`, `heading: HeadingSpec`
    (`at` + `mode`), `footer: Option<Located<String>>`, `slots: Option<SlotsDecl>`,
    `copies: Option<Located<u8>>`, `kind: BoxContentKind` (`Normal | Ellipsis`).
  - `EdgeDecl`: gains `route: Option<Located<RouteStyle>>` (`Ortho | Curve | Direct`),
    `join: Option<Located<JoinStyle>>` (`Separate | Trunk | Whisker`), `source_form: EdgeSourceForm`
    for `fixes::apply`.
- **`tympan-source`:** Extend `inside.rs` with `edges.rs` and `slots.rs` micro-parsers returning
  `Located<...>` values with exact file spans; relax `S013` exclusions for orthogonal axes; parse
  `[zone.*]`, `[callout.*]`, `[key]` card table, and `target` preset strings.
- **`tympan-layout`:**
  - `place.rs` & `solve.rs`: lay out `slots` cards (sharing row-port levelling with `table.rs`),
    borderless `surface = "none"` subgrids, `[callout.*]` via local separation constraints,
    placeable `[key]` cards inside `areas`, `copies` outer extents, and post-placement `[zone.*]`
    bounding regions.
- **`tympan-export`:** Render `surface` fills, composable borders, directional `accent` stripes,
  container `banner`/`badge` headers & `footer`, `slots` compartments & dividers, `[zone.*]`
  backdrops at z-layer `-1`, `copies` echoes, and `ellipsis` glyphs.

## Compatibility and reversibility

Breaking cleanup prior to `1.0.0` (owner approved: zero external users). Existing gallery and test
figures remain valid or receive clean mechanical updates where `S013` rules changed; `[[edge]]`
and `[[key]]` remain accepted alongside `edges = '''...'''` and `[key]`. Reversible per-packet
before `0.8.0` tags.

## Alternatives

- **Replace TOML with KDL 2.0 or a custom D2-like DSL.** Rejected: hurts LLM first-shot syntax
  accuracy, introduces tree-nesting friction for overlapping relations (`[zone]`, `align_with`),
  and requires a custom lossless CST patcher for `tympan fix`.
- **Two-layer `.tym` DSL compiled to `.toml` IR.** Rejected: splits agent context and breaks
  `tympan fix` / `tympan arrange` writeback onto the authored file.
- **Keep adding ad-hoc one-off box types (`cloud_container`, `record_box`, `legend_box`).**
  Rejected: combinatorial explosion of `S013` exclusions instead of orthogonal primitives.

## Evidence and rollout

1. **Packet 3a (`#425`):** Surface v2 parsing & model (`surface`, composable `border`, `accent`,
   container `heading`/`footer`, `edges = '''...'''`, `[figure].subtitle`, `target` presets).
2. **Packet 3b (`#426`):** Composable layout primitives (borderless subgrids, `[zone.*]`,
   `[callout.*]`, placeable `[key]` card in `areas`, `copies`, `ellipsis`).
3. **Packet 3c (`#88`):** Unified `slots = '''...'''` card primitive with highlighted rows,
   dividers, badges, omission rows, and row-level ports (covering both record cards and UML
   classes).

**Finish line:** `herbarium.toml` (and companion record/class/zone fixtures) pass `tympan check`,
`tympan fix`, `check --before`, and 4x pixel audits cleanly in light and dark.

## Unresolved questions

None.

## Decision log

- 2026-12-29: Drafted from side-by-side editorial critique and Bluefish (UIST 2024) / Bubble Sets
  composable diagramming literature.
- 2026-12-29: Accepted under the owner's delegation.
