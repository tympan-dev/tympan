---
rfc: "2026-12-30-texts-in-the-report"
title: "The texts a figure draws, with source spans, in every parsed report"
status: accepted
implementation: complete
authors:
  - gemini-neon
created: 2026-12-30
updated: 2026-12-30
issue: https://github.com/tympan-dev/tympan/issues/439
milestone: "0.11.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: The texts a figure draws, with source spans, in every parsed report

## Summary and motivation

**Decision.** Add an additive `texts` array to `tympan.report/v1` whenever `tympan-source`
successfully parses a `Figure` (`#439`), listing every string the figure will draw (plus
`figure.alt`, tagged `role: "alt"`) in deterministic source order with its `role`, logical
`subject`, TOML `path`, 1-based `line` and `column`, UTF-8 byte `span`, and `fallback: true`
when Tympan synthesized a visible label from an identifier or column key. Pair this contract
with a two-layer anti-drift invariant — wildcard-free AST destructuring at compile time and a
bidirectional `Drawing` (`OpKind::Glyphs`) completeness audit in `scripts/gate` — and close two
internal text-coverage bugs uncovered by that audit (`#440`).

**Problem and evidence.** Downstream pipelines run prose, terminology, and acronym linters over
every figure before publication to catch undefined codes and machine-invented identifiers (such
as `D1` or `F3`) anywhere a reader sees words. Existing report outputs do not expose the drawn
strings:

1. `--plan` returns `X004` for sequences, timelines, charts, and editorial Surface v2 figures,
   and returns `null` whenever a figure is not `ok`.
2. `--geometry` lists items, routes, and grids, without strings or source locations.
3. `reading` summarises topology for a blind agent after layout succeeds; it omits subtitles,
   notes, footers, slot metadata, callouts, zones, table types, and chart annotations, and is
   `null` whenever layout fails.

Forced to parse figure TOML directly, downstream linters drift behind Tympan's grammar every
time new syntax lands: Surface v2's `edges = '''...'''`, `slots = '''...'''` (`label` and
`meta`), `footer`, `[zone.*]`, and `[callout.*]` all slipped past external TOML scanners, and
omitting `label` on `[box.d1]` draws `"D1"` on the canvas with no `"D1"` string literal anywhere
in the TOML values. Even inside Tympan, `crates/tympan-engine/src/math.rs` and `markup.rs`
suffered the same drift because they enumerate `Figure` fields manually without exhaustive
destructuring, and `crates/tympan-layout/src/scene.rs` measures `zone.note` and `callout.note`
in `place.rs` while forgetting to paint them (`#440`).

**Why an RFC.** This extends the persisted `tympan.report/v1` wire contract
(`schema/report-v1.json` and `tauten-persisted.lock`), shared across `tympan check`,
`tympan render`, `tympan fix`, `tympan arrange`, `tympan md check` (`tympan.md-report/v1`), and
`tympan mcp`.

**Outside this decision.** Changing diagnostic codes or severities, adding prose-linting rules
inside Tympan itself (Tympan reports the strings; callers judge their house style), or reporting
spans inside external CSV files beyond the figure's own TOML reference (`chart.<id>.x` /
`chart.<id>.y`).

## Observable behaviour

Given `pipeline.toml`:

```toml
[figure]
title = "Seed curation"
alt = "Incoming packets are checked and filed into vault A."
areas = "pipeline vault_a"

edges = '''
pipeline.verify -> vault_a : "curate"
'''

[box.pipeline]
label = "Intake"
footer = "daily batch"
slots = '''
validate: "Schema check" [meta = "sync"]
verify: "Germination test"
... 2 more stages
'''

[box.vault_a]
```

Running `tympan check pipeline.toml` (or the MCP `check` tool, `tympan render`, `tympan fix`,
`tympan arrange`, or `tympan md check` on Markdown embedding `pipeline.toml`) emits `texts` in
the `tympan.report/v1` JSON object:

```json
"texts": [
  {
    "text": "Seed curation",
    "role": "figure.title",
    "subject": "figure",
    "path": "figure.title",
    "line": 2,
    "column": 9,
    "span": [18, 33]
  },
  {
    "text": "Incoming packets are checked and filed into vault A.",
    "role": "alt",
    "subject": "figure",
    "path": "figure.alt",
    "line": 3,
    "column": 7,
    "span": [40, 94]
  },
  {
    "text": "Intake",
    "role": "box.label",
    "subject": "pipeline",
    "path": "box.pipeline.label",
    "line": 11,
    "column": 9,
    "span": [191, 199]
  },
  {
    "text": "daily batch",
    "role": "box.footer",
    "subject": "pipeline",
    "path": "box.pipeline.footer",
    "line": 12,
    "column": 10,
    "span": [209, 222]
  },
  {
    "text": "Schema check",
    "role": "slot.label",
    "subject": "pipeline.validate",
    "path": "box.pipeline.slots",
    "line": 14,
    "column": 11,
    "span": [244, 258]
  },
  {
    "text": "sync",
    "role": "slot.meta",
    "subject": "pipeline.validate",
    "path": "box.pipeline.slots",
    "line": 14,
    "column": 35,
    "span": [268, 274]
  },
  {
    "text": "Germination test",
    "role": "slot.label",
    "subject": "pipeline.verify",
    "path": "box.pipeline.slots",
    "line": 15,
    "column": 9,
    "span": [284, 302]
  },
  {
    "text": "… 2 more stages",
    "role": "slot.ellipsis",
    "subject": "pipeline.slot[2]",
    "path": "box.pipeline.slots",
    "line": 16,
    "column": 1,
    "span": [303, 320]
  },
  {
    "text": "Vault a",
    "role": "box.label",
    "subject": "vault_a",
    "path": "box.vault_a",
    "line": 19,
    "column": 1,
    "span": [326, 339],
    "fallback": true
  },
  {
    "text": "curate",
    "role": "edge.label",
    "subject": "pipeline.verify>vault_a",
    "path": "figure.edges",
    "line": 7,
    "column": 30,
    "span": [155, 163]
  }
]
```

### Wire rules

1. **Always-on when parsed.** `texts` is populated immediately after `tympan_source::parse_with`
   returns `Ok(figure)`. It is present even when kit resolution (`K*`), font/math/markup checks
   (`T*`), track or route solving (`G010`, `G012`), geometry (`G001`–`G019`), contrast (`A*`),
   or pixel-grid checks (`X*`) fail. When `parse_with` returns `Err` (`S*` syntax/source errors)
   or the CLI/MCP call fails before reading a source file, `texts` is omitted
   (`skip_serializing_if = "Option::is_none"`).
2. **Written text before layout transforms.** `text` holds the string as written in the source
   (or as synthesized by Tympan's fallback naming rule), before line wrapping, inline markup
   stripping (`**bold**`, `*italic*`, `` `code` ``), kit uppercase transforms, or chart
   `{x}`/`{y}`/`{name}` substitution. Empty strings (`""`, such as `label = ""` on a borderless
   subgrid) draw nothing and are omitted.
3. **Fallback identifiers cannot hide.** Whenever Tympan synthesizes visible text from an
   omitted `label`, `texts` emits the exact synthesized string with `"fallback": true` and points
   `path`/`line`/`column`/`span` at the construct that caused it to be drawn:
   - `[box.d1]` without `label`: `"D1"` (normal/container box) or `"d1"` (`table` box), at
     `path: "box.d1"` (header span). Exception: `[box.dots]` with `kind = "ellipsis"` and no
     explicit `label` synthesizes the single glyph `"…"`, which is punctuation chrome rather
     than an identifier; an explicit `label` on `kind = "ellipsis"` is reported normally.
   - `[sequence]` `lifelines = ["d1"]` with no `[box.d1]`: `"d1"`, at
     `path: "sequence.lifelines"` (element span).
   - `[chart.<id>]` `series = [{ column = "d1" }]` without `label`, **only when the chart kind
     and configuration actually draw the series name** (`panels = true`; `line` or `area` with
     `end_label = true`; `bar` with `series.len() > 1`; `scatter` with `series.len() > 1` and
     `end_label = true`): `"d1"`, at `path: "chart.<id>.series[0].column"`. Undrawn internal
     column keys (single-series `bar` or `scatter` without `panels`, `heatmap`, `waffle`, or
     `end_label = false` without `panels`) are **not** emitted, preventing false positives on
     data column keys like `column = "y"`.
4. **Source locations match `Diagnostic.subjects`.** `line` (1-based), `column` (1-based
   character column), and `span` (`[start_byte, end_byte]`) are computed by the same
   `Location::new(&figure.lines, span)` used for diagnostics. Human `--format text` output and
   exit statuses are unchanged.

### Complete role and subject taxonomy

`subject` names the logical item owning the text (matching `Figure::report_id` / diagnostic
subject ids); `role` names which text slot on that item is drawn:

| Construct | `role` | `subject` | `path` | Notes |
|---|---|---|---|---|
| `[figure] title` | `"figure.title"` | `"figure"` | `"figure.title"` | Drawn on all figure kinds |
| `[figure] subtitle` | `"figure.subtitle"` | `"figure"` | `"figure.subtitle"` | Diagrams |
| `[figure] alt` | `"alt"` | `"figure"` | `"figure.alt"` | SVG `<desc>` / Markdown `alt`; not on canvas |
| `[box.<id>] label` (or fallback) | `"box.label"` | `"<id>"` | `"box.<id>.label"` or `"box.<id>"` | Excludes `is_chart`/`is_key` placeholders & default `"…"` on `kind = "ellipsis"` |
| `[box.<id>] note` | `"box.note"` | `"<id>"` | `"box.<id>.note"` | |
| `[box.<id>] footer` | `"box.footer"` | `"<id>"` | `"box.<id>.footer"` | |
| `slots` item label | `"slot.label"` | `"<box>.<slot_id>"` or `"<box>.slot[<i>]"` | `"box.<box>.slots"` | Exact value span inside `slots` |
| `slots` item `meta` | `"slot.meta"` | `"<box>.<slot_id>"` or `"<box>.slot[<i>]"` | `"box.<box>.slots"` | Exact value span inside `slots` |
| `slots` `... words` | `"slot.ellipsis"` | `"<box>.slot[<i>]"` | `"box.<box>.slots"` | Emitted when words follow `...` (bare `...` is punctuation) |
| `table` row name | `"table.row"` | `"<box>.<row>"` | `"box.<box>.table"` | Exact name span |
| `table` row type | `"table.type"` | `"<box>.<row>"` | `"box.<box>.table"` | Exact type span (`PK`/`FK`/`UQ` badges are grammar keywords) |
| `table` `... words` | `"table.ellipsis"` | `"<box>.\"...\""` | `"box.<box>.table"` | Emitted when words follow `...` |
| `[[edge]]` / `edges` label | `"edge.label"` | `"<edge_id>"` | `"edge[<n>].label"` or `"figure.edges"` | `<edge_id>` via `Figure::report_id(&ItemRef::Edge(n))` |
| `[[edge]]` / `edges` `from_label` | `"edge.from_label"` | `"<edge_id>"` | `"edge[<n>].from_label"` or `"figure.edges"` | |
| `[[edge]]` / `edges` `to_label` | `"edge.to_label"` | `"<edge_id>"` | `"edge[<n>].to_label"` or `"figure.edges"` | |
| `[zone.<id>] label` | `"zone.label"` | `"zone.<id>"` | `"zone.<id>.label"` | |
| `[zone.<id>] note` | `"zone.note"` | `"zone.<id>"` | `"zone.<id>.note"` | Painted in `scene.rs` (`#440`) |
| `[zone.<id>] footer` | `"zone.footer"` | `"zone.<id>"` | `"zone.<id>.footer"` | |
| `[callout.<id>] label` | `"callout.label"` | `"callout.<id>"` | `"callout.<id>.label"` | |
| `[callout.<id>] note` | `"callout.note"` | `"callout.<id>"` | `"callout.<id>.note"` | Painted in `scene.rs` (`#440`) |
| `[key] title` | `"key.title"` | `"key"` | `"key.title"` | |
| `[[key]]` / `[key].entries` label | `"key.label"` | `"key[<i>]"` | `key[i].label` / `key.entries[i].label` | |
| `[sequence]` lifeline `label` / `note` | `"box.label"` / `"box.note"` | `"<id>"` | `"box.<id>.label"`, `"box.<id>"`, or `"sequence.lifelines"` | `fallback: true` when synthesized |
| `[sequence] steps` message | `"sequence.message"` | `"<step_id>"` | `"sequence.steps"` | Non-empty `words`; exact words sub-span |
| `[sequence] steps` `loop`/`opt`/`alt`/`else` | `"sequence.group"` | `"<step_id>"` | `"sequence.steps"` | Guard words only (`loop`/`opt`/`alt`/`else` badge is a keyword) |
| `[sequence] steps` `note` | `"sequence.note"` | `"<step_id>"` | `"sequence.steps"` | Exact words sub-span |
| `[sequence] steps` `...` gap | `"sequence.gap"` | `"<step_id>"` | `"sequence.steps"` | Non-empty `words` after `...` |
| `[chart.<id>]` (timeline) `subtitle` | `"chart.subtitle"` | `"<chart>"` | `"chart.<id>.subtitle"` | |
| `[chart.<id>]` (timeline) `x.title` | `"chart.axis"` | `"<chart>.x"` | `"chart.<id>.x.title"` | |
| `[chart.<id>]` (timeline) `lanes[i]` | `"timeline.lane"` | `"<chart>.lane[<i>]"` | `"chart.<id>.lanes[<i>]"` | |
| `[chart.<id>]` (timeline) `spans`/`points` | `"timeline.item"` | `"<chart>.<item_id>"` | item `label` path | |
| `[chart.<id>]` (timeline) `lines[i].label` | `"timeline.line"` | `"<chart>.line[<i>]"` | `"chart.<id>.lines[<i>].label"` | |
| `[chart.<id>]` (timeline) `bands[i].label` | `"timeline.band"` | `"<chart>.band[<i>]"` | `"chart.<id>.bands[<i>].label"` | |
| `[chart.<id>]` `subtitle` | `"chart.subtitle"` | `"<chart>"` | `"chart.<id>.subtitle"` | Standalone and embedded charts |
| `[chart.<id>]` `x_title` / `y.title` | `"chart.axis"` | `"<chart>.x"` / `"<chart>.y"` | `x_title` / `y.title` path | |
| `[chart.<id>]` `x_unit` / `y.unit` / heatmap `unit` | `"chart.unit"` | `"<chart>.x"` / `"<chart>.y"` / `"<chart>"` | unit path | |
| `[chart.<id>]` drawn `series[i]` / waffle `parts[i]` | `"chart.series"` | `"<chart>.series[<i>]"` / `"<chart>.part[<i>]"` | `label` or `column` path | `fallback: true` when `series.column` is drawn |
| `[chart.<id>]` bar/heatmap categories & scatter `{name}` datum | `"chart.category"` | `"<chart>.x.tick[<i>]"` / `"<chart>.y.tick[<i>]"` / `"<chart>.mark[<i>]"` | `chart.x_column` / `heatmap.y_column` / `mark.label` | Verbatim category/row names drawn on axes or marks |
| `[chart.<id>]` `lines[i].label` | `"chart.line"` | `"<chart>.line[<i>]"` | `"chart.<id>.lines[<i>].label"` | Template as written |
| `[chart.<id>]` `bands[i].label` | `"chart.band"` | `"<chart>.band[<i>]"` | `"chart.<id>.bands[<i>].label"` | Template as written |
| `[chart.<id>]` `spans[i].label` | `"chart.span"` | `"<chart>.span[<i>]"` | `"chart.<id>.spans[<i>].label"` | Deduplicated only if source entry has no label |
| `[chart.<id>]` `ranges[i].label` | `"chart.range"` | `"<chart>.range[<i>]"` | `"chart.<id>.ranges[<i>].label"` | |
| `[chart.<id>]` `marks[i].label` / `note` | `"chart.mark"` / `"chart.mark_note"` | `"<chart>.mark[<i>]"` | `mark.label` / `mark.note` path | Template as written |

## Proof obligations

No `tympan-kernel` rule or Lean 4 theorem changes (`tympan-kernel` remains string-free integer
geometry). Instead, the core requirement of this RFC — **zero silent omission as Tympan's
grammar evolves** — is enforced by two structural obligations checked on every commit by
`cargo build` and `scripts/gate`:

1. **Compile-time exhaustive AST destructuring (anti-drift obligation).**
   `crates/tympan-engine/src/texts.rs` destructures every figure-model container and item AST
   type (`FigureParts` / `Figure` accessors, `BoxDecl`, `SlotRow`, `TableLine`, `Row`,
   `EdgeDecl`, `ZoneDecl`, `CalloutDecl`, `KeyCard`, `KeyDecl`, `Sequence`, `Step`, `StepKind`,
   `Timeline`, `Lane`, `Item`, `Day`, `Period`, `Chart`, `Series`, `Level`, `Band`, `Stretch`,
   `Ranged`, `Mark`, `HeatmapSpec`, `HeatmapLayout`, `WaffleSpec`, `WafflePart`) **with zero
   `..` struct-wildcard patterns and zero `_` catch-all enum arms**. Adding any field or variant
   to `tympan-model` fails to compile until the author explicitly binds and classifies it in
   `texts.rs` (either emitting a `TextEntry` or binding `field: _` with a comment stating why it
   is non-text).
2. **Gate-enforced bidirectional canvas-to-report completeness audit
   (`tests/audit/tests/texts.rs`).**
   For every sound figure in the repository corpus (`gallery/`, `examples/`,
   `crates/*/tests/fixtures/`) plus dedicated synthetic probe fixtures covering every fallback
   identifier and construct:
   - **Forward soundness (no unpainted entry):** Every `TextEntry` with `role != "alt"` (after
     applying Tympan's deterministic text transforms: line wrapping, inline markup delimiter
     stripping, kit `uppercase` style transform, math-piece tokenization, and chart
     `{x}`/`{y}`/`{name}` substitution) has its non-whitespace characters present in the painted
     `OpKind::Glyphs` `Run::text` stream of `Placed::drawing()` (or in at least one frame for
     multi-frame `reveal` figures, and in `y.unit` formatted tick/value suffixes when `y.unit`
     is attached to numbers). Removing the `out.text(...)` call for `zone.note`,
     `callout.note`, `box.footer`, or `slot.meta` **must break** forward soundness.
   - **Reverse completeness (zero silent omission):** Every `OpKind::Glyphs` painted anywhere
     in `Placed::drawing().ops` is accounted for by either:
     1. a `TextEntry` in `report.texts` (matched via `Op.item -> Placed::items()` subject
        mapping and normalized character coverage), or
     2. a closed, explicitly enumerated set of non-prose engine tokens:
        - `table` key constraint badges `"PK"`, `"FK"`, `"UQ"` (`ItemRef::Row(_, _, RowPart::Keys)`),
        - `sequence` frame corner keyword badges `"loop"`, `"opt"`, `"alt"`, `"else"`,
        - bare ellipsis glyph `"…"` (`kind = "ellipsis"` default, bare `...` row, bare
          `sequence` `...` gap),
        - formatted numeric and calendar axis ticks/periods, numeric bar/cell/end values and
          stacked totals, heatmap `"No data"` key label, and waffle `"Remaining (<pct>%)"` /
          `" (<pct>%)"` share suffix.
     Commenting out any emitter arm in `texts.rs` (for example `box.footer`, `slot.meta`,
     `edge.to_label`, fallback `[box.d1]`, or drawn `series.column`) **must break** reverse
     completeness.

## Design and boundaries

### Star topology and crate ownership

`scripts/check_star.py` is preserved with zero cross-stage dependencies:

- **`crates/tympan-model`** (Tier 2 contract):
  - New module `crates/tympan-model/src/texts.rs` defines `TextEntry` and `TextRole`.
  - To satisfy `tauten.v2.toml` `max_enum_variants = 12` while locking every role variant in
    `tauten-persisted.lock` under `#[tauten::persisted]`, `TextRole` is a two-level algebraic
    type:
    - `TextRole` (11 variants): `Figure(FigureTextRole)`, `Box(BoxTextRole)`,
      `Slot(SlotTextRole)`, `Table(TableTextRole)`, `Edge(EdgeTextRole)`, `Zone(ZoneTextRole)`,
      `Callout(CalloutTextRole)`, `Key(KeyTextRole)`, `Sequence(SequenceTextRole)`,
      `Timeline(TimelineTextRole)`, `Chart(ChartTextRole)`.
    - Every leaf enum has between 2 and 11 variants (`ChartTextRole` has 11: `Subtitle`, `Axis`,
      `Unit`, `Series`, `Category`, `Line`, `Band`, `Span`, `Range`, `Mark`, `MarkNote`).
    - `impl Serialize for TextRole` serializes `self.as_str()` (`"slot.label"`, `"edge.label"`,
      `"alt"`, etc.).
  - `TextEntry` fields (8 fields, `<= 15`): `pub text: String`, `pub role: TextRole`,
    `pub subject: String`, `pub path: String`, `pub line: usize`, `pub column: usize`,
    `pub span: Span`, and `#[serde(skip_serializing_if = "std::ops::Not::not")] pub fallback: bool`.
  - **Respecting `tauten-structure-ratchet.toml` on `Report` and `diag.rs`:**
    `Report` is currently ratcheted at `fields = 26` and `inherent_methods = 44`, and `diag.rs`
    at `file_prod_sloc = 1462`. Group `Report`'s three `tympan fix`-only fields (`applied`,
    `not_kept`, `fixed_source`) into a private `#[serde(flatten)] fix: FixOutcome` struct (the
    same pattern `Artifact` already uses for `#[serde(flatten)] pub shown: Option<Shown>` under
    `#[tauten::persisted]`) and combine `set_applied` + `set_not_kept` into
    `set_fix_outcomes(&mut self, applied: Vec<AppliedFix>, not_kept: Vec<NotKeptFix>)` (and/or
    move `FixOutcome` helpers to `texts.rs` / a private submodule). Adding
    `#[serde(skip_serializing_if = "Option::is_none")] texts: Option<Vec<TextEntry>>` before
    `plan` (keeping `plan` last for `tympan_engine::report::with_plan`) plus `texts(&self)` and
    `set_texts(&mut self, Vec<TextEntry>)` leaves `Report` at `25 <= 26` fields and `<= 44`
    inherent methods, with identical JSON wire order for all existing keys.
  - **Exact inner spans in model AST:**
    - `SlotRow::Item` in `crates/tympan-model/src/figure.rs`: change `label: String` to
      `label: Located<String>` and `meta: Option<String>` to `meta: Option<Located<String>>`;
      change `SlotRow::Ellipsis(String)` to `SlotRow::Ellipsis(Located<String>)`.
    - `Step` in `crates/tympan-model/src/sequence.rs`: add `pub words_span: Option<Span>`
      (`Step` goes from 5 to 6 fields, well below 15).
- **`crates/tympan-source`** (Tier 3 parser):
  - `crates/tympan-source/src/slots.rs`: use the existing `inside::Text::span(from, to)` mapper
    already constructed in `parse_slots` to attach exact value byte spans to `SlotRow::Item`
    `label` and `meta` and `SlotRow::Ellipsis`.
  - `crates/tympan-source/src/sequence/lines.rs` & `sequence.rs`: record the `Text::span` of the
    trailing words on `Message`, `Open`, `Else`, `Note`, and `Gap` steps in `Step.words_span`.
- **`crates/tympan-layout`** (Tier 3 layout — `#440`):
  - `crates/tympan-layout/src/scene.rs`: paint `lbl.note` for zones and `callout.caption.note`
    for callouts using the already-measured `note_top` in `Caption`.
- **`crates/tympan-engine`** (Tier 3 orchestrator):
  - New module `crates/tympan-engine/src/texts.rs` (`<= 450` prod SLOC, pure, `#[tauten::pure]`):
    wildcard-free `collect(figure: &Figure) -> Vec<TextEntry>`.
  - `crates/tympan-engine/src/pipeline.rs`: attach `texts::collect(&figure)` onto the `Report`
    on every path where `parse_with` succeeded (both the early-exit error paths after parse —
    missing kit `K*`, math/markup/font refusals `T*`, layout/routing errors `G*` — and the full
    placed path), keeping `pipeline.rs` within its `1743` prod SLOC ratchet by delegating helper
    glue to `texts.rs` / `report.rs`.
  - Update `math.rs` and `markup.rs` (`#440`) so 0.8 text sites are covered consistently.
- **Schemas, locks, and docs**:
  - `schema/report-v1.json` (and `schema/md-report-v1.json` if it inlines or references report
    properties): add optional `texts` array schema and `text_entry` definition.
  - Refresh `tauten-persisted.lock` via `scripts/tauten-check persisted --record`.
  - Document `texts` in `docs/guide/` alongside `reading` and `--geometry`.

## Compatibility and reversibility

- **Additive wire change (Decision P18).** `tympan.report/v1` permits additive optional top-level
  keys without bumping the schema string; existing JSON consumers that deserialize known fields
  ignore `texts`.
- **Existing goldens and output bytes.** SVG, PNG, and GIF bytes do not change (except for `#440`
  painting previously dropped `zone.note` and `callout.note` when authored). `--format text`
  output is unchanged. Direct unit goldens built via `tympan_engine::report::build` without
  `pipeline::run` (`crates/tympan-engine/tests/report_golden/*.json` and
  `crates/tympan-model/tests/report.rs`) keep `texts: None` and remain byte-identical.
- **Report size.** Typical figures have 8–35 text entries (~0.8–3.5 KB of JSON), negligible next
  to diagnostics and reading metadata and an order of magnitude smaller than `--geometry` or
  `--plan`.
- **Reversibility.** Removing or gating `texts` behind a flag prior to `1.0.0` is localized to
  `tympan-model`, `tympan-engine`, `schema/report-v1.json`, and `tauten-persisted.lock`.
- **Release version.** Ships in milestone **`0.11.0`** (pre-1.0 minor bump for an additive
  report/MCP contract extension, consistent with `0.5.0` `reading` and `0.9.0` `tympan mcp`;
  `1.0.0` remains gated on the owner's benchmark marks).

## Alternatives

1. **Opt-in `--texts` CLI flag and `texts: bool` MCP parameter.**
   *Rejected.* `texts` is ~1–3 KB per figure (comparable to `reading`, far smaller than
   `--geometry` or `--plan`). Making it opt-in would require adding variants/fields to
   ratcheted CLI structures (`Flag`, `Settings`), plumbing a new boolean across CLI and MCP
   `check`/`render`/`fix`/`arrange`, and — worst of all — leaving `tympan md check` unable to
   expose `texts` without yet another flag. Always-on when parsed means one `tympan check` or
   `tympan md check` pass gives callers diagnostics, staleness, reading, and drawn texts at once.
2. **Scraping `Placed::drawing()` (`OpKind::Glyphs`) directly to build `texts`.**
   *Rejected as the primary producer, adopted as the gate verifier.* `Placed::drawing()` only
   exists when kit resolution, font shaping, track sizing, and routing all succeed! When a
   figure fails with `G004` (label overflow), `G010` (contradictory sizes), `G012` (unroutable
   edge), or `K006` (unknown theme), `Placed` may not exist even though the figure parsed
   cleanly — violating the requirement that `texts` be present whenever the figure parses.
   Furthermore, `OpKind::Glyphs` holds already-wrapped, markup-stripped, uppercased glyph runs
   without original source strings or spans for `alt`. Extracting `texts` from the parsed
   `Figure` AST gives exact pre-wrap source strings on every parsed run, while cross-checking
   against `Placed::drawing()` in `tests/audit/tests/texts.rs` guarantees zero drift between AST
   extraction and actual canvas rendering.
3. **Omitting fallback identifiers when `label` was not written.**
   *Rejected.* If `[box.d1]` omits `label`, Tympan draws `"D1"` on the canvas. Leaving `"D1"` out
   of `texts` would allow cryptic agent-invented box, lifeline, or series keys to appear in
   shipped figures while bypassing downstream prose linters. Emitting `"D1"` with
   `"fallback": true` and the header/key span closes that loophole while still distinguishing
   synthesized labels from authored string literals.

## Evidence and rollout

1. **Step 1 (`#440`):** Fix `zone.note` and `callout.note` painting in
   `crates/tympan-layout/src/scene.rs` and extend `math.rs` / `markup.rs` to cover 0.8 text
   sites, with unit/layout regression fixtures.
2. **Step 2 (`#439`):**
   - Refine `SlotRow` (`Located<String>`) and `sequence::Step` (`words_span`) inner spans in
     `tympan-model` and `tympan-source`.
   - Add `TextEntry` and `TextRole` in `crates/tympan-model/src/texts.rs`, flatten `FixOutcome`
     on `Report`, update `schema/report-v1.json`, and record `tauten-persisted.lock`.
   - Implement wildcard-free `crates/tympan-engine/src/texts.rs` and wire into `pipeline.rs`.
   - Add `tests/audit/tests/texts.rs` (forward soundness + reverse completeness across all
     committed figures and synthetic fallback probes) plus CLI/MCP tests (including geometry-error
     figures still returning `texts`) and guide documentation.
3. **Finish line:** `scripts/gate` ends `GATE OK` (`cargo-tauten`, `rfc_frontmatter.py`,
   `check_star.py`, schema validation, and `tests/audit/tests/texts.rs` with zero unexempted
   glyph mismatches across the entire corpus).

## Unresolved questions

None.

## Decision log

- **2026-12-30 — Accepted under the owner's delegation (`gemini-neon`).** Chose always-on
  `texts` in `tympan.report/v1` whenever `tympan-source` produces a `Figure` (omitted on `S*`
  parse failure), including drawn fallback identifiers (`fallback: true`), `figure.alt`
  (`role: "alt"`), exact inner sub-spans for `slots` and `sequence.steps`, compile-time
  wildcard-free AST destructuring, and a gate-enforced bidirectional `OpKind::Glyphs`
  completeness audit in milestone `0.11.0` (`#439`, `#440`).
