# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. Tympan runs
on Linux x86_64 only.

## [Unreleased]

### Added

- **A subtitle has its own name (#528):** A diagram's subtitle is `figure.subtitle` in the report,
  the geometry and the plan, and in an exception's `items`. It went by `figure.title`: a plan
  wrote the title a second time in the subtitle's place. The framed key had the same fault: its
  card is now `key` and its title `key.label`, as they are where the key has a place in `areas`.
- **A source line (#492):** `source` in a chart or a timeline writes where the data is from in a
  quiet line under it. A report names it `chart.source`, an exception `<chart>.source`.
- **PNG at 1.5x, and `srcset` (#488):** `--scale` takes quarters (1.25, 1.5, 1.75), each fitted to
  its own pixel grid, where it took whole numbers. A Markdown PNG marker takes several,
  `scale=1,1.5,2`: `md render` writes an image of each and names them in `srcset`, and `md check`
  checks all of them. In a report, `judged[].scale` is a number and no longer only an integer.

### Changed

- **Curved and straight slanted lines are checked by the kernel (`#502`):** A line with
  `route = "curve"` or `"direct"`, a whisker, the leader of a callout and their arrowheads are items
  of the checked scene, like the legs of any other route. Before, they were looked at beside it, by a
  rule of thumb about where a line ends. They are judged again on the pixel grid of an export, so a
  collision that only a narrow width makes is `X002` and nothing is written, and the finding names the
  line in the source. That no such collision is missed is proved. With `--geometry` the report
  lists each under `geometry.items` with the new `role` `curve`.
- **Nothing is written that was not checked (`#502`):** Before an SVG or PNG is written, every entry of
  the drawing is held against what the checker judged for it. If one reaches outside, the figure fails
  with I001, as a fault of Tympan. The backdrops of zones are not covered yet (`#503`).
- **A curved or slanted line keeps off the boxes it joins (`#502`):** Past the piece that meets a box,
  such a line may not come back to that box: one that left a side and turned back through the box
  passed, and is now `G006`. So is one that runs along the border of a
  container that holds an end of it, which it may cross at 30 degrees or more. For a box with an outline
  of its own the outline counts, and the room between it and the rectangle is free. A line from a box
  to itself is held to this too.
- **Lines from one port have to part (`#502`):** Two curved or slanted lines that share a port may touch
  within four clearances of it. Further on, one along the other is `G007`; before, that passed.
- **Bands of a chart (#492):** A band or span with no `color` is a light tint of the accent blue,
  where it was a grey slab of `slate`, and every span on the x axis now has a rule where it starts.
  Its name is in the same colour, and the name of a panel's series is in the colour of its line.
  `color = "slate"` keeps the grey. Timelines are unchanged.
- **No key of a figure is passed over (`#463`):** A test now takes every key of the source in
  every place it may stand and shows that a value of it changes the drawing or the report, or is
  refused there. The keys it found to do nothing are now refused, with their place and what to
  write instead. A figure that states one of them no longer passes; take the key out, which leaves
  the drawing as it was:
  - `[component.*]`, and `component` and `params` of a box: components were never expanded.
  - `wrap` on a container, on a table and on a figure that is one chart other than a timeline.
  - `accent`, `surface` and `copies` on a table; `copies` and `symbol` on a box of slots;
    `accent`, `border`, `surface`, `role`, `shape` and `style` on an ellipsis; `accent`, `surface`
    and `role` on `shape = "text"`; `slots`, `kind` and `holds` beside `table`; `heading_mode` on
    a box with neither `areas` nor `slots`.
  - `reveal` on a zone or a callout.
  - In a preset: an unknown key or value, and `accent` or `role` used by a zone. In a shape: an
    unknown key, `aspect`, both `path` and `contour_1000`, both `slant` and `fold`. In a pack: an
    unknown key, or `pack` other than 1. A `use` of an unknown preset on a zone.
- **The built-in `editorial` pack (`#463`):** `aspect`, which did nothing, is gone from
  `cloud-backdrop`. A `sha256` pin of the pack needs the new hash.

### Fixed

- **A line starts on the outline that is drawn (`#502`):** From the slanted side of a parallelogram,
  or another shape of a pack, a line started at the rectangle around the shape, some units off, and
  the report was `ok`. It now starts and ends on the outline, and the checker refuses one that does not.
- **The codes of a curve's findings (`#502`):** A curve over a label was reported as `G007` and two
  curves along each other as `G008`, the reverse of what the catalogue says. They are `G008` and `G007`.
- **An arrowhead of a curve near a label, a box or another line (`#502`):** Only that it stays in the
  canvas was looked at.
- **A chart that comes first in a figure with a zone (`#502`):** Without a title above it, such a chart was
  painted behind its own frame, which hid all of it, and the report was `ok`. It is drawn again.
- **A crossing of two curves is judged along them (`#523`):** The angle was taken between the ends of the
  two pieces, so curves that ran together in between could pass as a clean crossing. Now they have to
  stand at 30 degrees or more to one another all along, which is proved.
- **A level curve is sharp at any width (`#502`):** On the pixel grid of a PNG or a snapped SVG, a line
  with `route = "curve"` or `"direct"` that runs level or plumb lies on whole pixels, like a leg of any
  other route; it could be spread over two rows. A bent one goes with its ends and has no kink there.
- **An embedded chart without the paper (#529):** With `--transparent`, the space round each
  point of an embedded scatter chart is painted like the panel it stands on. It was cut through the
  panel, and showed a ring of the page behind.
- **Whole ticks for whole data (#490):** Where every value on an axis is whole, so are its ticks,
  on every chart with a number axis. An axis of 0 to 2 is marked 0, 1, 2 and no longer in halves,
  and weeks 1 to 16 are no longer marked 2.5, 5.0, 7.5.
- **Figures of one width on axes and in cells only (#491):** Words in a chart (labels, notes,
  subtitles, names, categories) are set with the widths their figures have, so "12-hour" no longer
  reads "12 - hour". The ticks of an axis and the values in cells still line up. Where this leaves a
  marked point's name reachable only across the lines, the axis is now given room above for it.
- **Two-sided heat maps (#522):** With `mid`, the steps beside the middle are now the palest and
  each side deepens in its own hue, where the middle jumped between two saturated colours and both
  ends were nearly black. All values of a map are written with as many decimals as the most precise
  one (`−1.0` beside `−1.2`), and a key that goes below zero writes its ranges with "to", not
  `−1.8––1.2`.
- **A chart with `by` and only named series (`#463`):** It is refused with what to add, where it
  was reported as a bug of Tympan (I001).

## [0.12.2]

### Changed

- **Tauten `v2.10.0`:** The checks, the proofs and the library run on it, without the parts of the
  library that bring in randomness. Every crate from outside is named for each component that may
  use it, and crates for randomness or a network are refused anywhere in the tree. What Tympan
  draws and reports is unchanged.

## [0.12.1]

### Changed

- **Tauten `v2.5.0` (`#450`):** The checks and the proofs run on it.

### Fixed

- **A replaced file keeps its permissions:** A drawing written over an earlier one, by `render` or
  any other command with `-o`, stays as private or as open as that file was, where it took the
  default ones. `md render` no longer leaves the file open to others for a moment.
- **Gridlines over a tint (`#450`):** Over a band or a span, and over a band of a timeline, a
  gridline is now as far in tone from the tint as it is from the paper elsewhere. On the default
  grey the two were nearly the same, in both themes. Charts without a tint are drawn as before.

## [0.12.0]

### Changed

- **Tauten `v2.4.0` (`#445`):** Nothing is on a ratchet any more: no function, file or type is over
  its budget, and every file is read and written through a capability handed out at startup. The
  shape of the `md check` / `md render` report is now locked like that of `tympan.report/v1`. What
  Tympan draws and reports is unchanged but for the fixes below.
- **The Rust types of the model are in groups (`#445`):** `Kit`, `Figure`, `BoxDecl`, `EdgeDecl`,
  `Chart` and `Report` hold their fields by subject (`kit.typography.text`, `figure.header.title`,
  `chart.overlays.lines`, `report.findings()`). Source files, kits and JSON are as they were; code
  that uses the crates has to follow.

### Fixed

- **A subtitle takes its room (`#447`):** The canvas of a figure with a `subtitle` was sized without
  it, so the bottom margin was lost with an `ok` report, and a subtitle wider than the boxes failed
  with `G001`. Figures with a subtitle become higher by its height.
- **Negative fractions in a pack shape (`#448`):** `slot` and `aspect` read `-0.5` as `0.5`.
- **Gridlines over a shaded band (`#449`):** In a bar chart or panels with a title, a band hid the
  gridlines behind it.

## [0.11.1]

### Fixed

- **Clipped rounded-corner card chrome (`#441`):** Replaced square accent stripes (`accent = "n" | "s" | "e" | "w"`, `use = "service_card"`, `copies >= 2`, `slots`) with exact integer inward-rounded `OpKind::Symbol` curves strictly inside `within_border(rect, border)` and shared `resnap_box_chrome` re-clipping in `tympan-export` so downscaled raster exports stay free of `K009`/`E002` at every width; aligned `HeadingMode::Banner` and `slots` header bands to `inner_radius` with APCA-safe banner fills; guarded `accent` text padding to rectangular non-table boxes; and upgraded `meets::corners` to inspect `OpKind::Symbol` paths via `strays` ([#441](https://github.com/tympan-dev/tympan/issues/441)).
- **APCA-clamped derived surfaces, roles, custom `[colors]`, and closed-symbol contrast (`#442`, `#443`):** Added pure integer linear-light APCA projection in `tympan_model::color_clamp` (`ensure_pair_lc`, `ensure_border_lc`, `ensure_text_on_fill`, `ensure_solid_fill_lc`) preserving already-passing pairs byte-unchanged; applied it to derived `surface` (`tint` / `solid` / `wash`), `role` (`primary` / `quiet`), nested containers, `slots` rows, and custom `[colors]` palettes across light and dark themes; removed double `fill_shift` on `tint` + `primary` and `muted_text` bleed into `surface = "solid"`; and added closed `OpKind::Symbol` fill hit-testing (`tympan-engine::contrast_bg`) so custom pack shapes with `surface = "solid"` report true text contrast ([#442](https://github.com/tympan-dev/tympan/issues/442), [#443](https://github.com/tympan-dev/tympan/issues/443)).
- **Spanned & wide-column `align = "stretch"` text reflow (`#444`):** Added `tympan_layout::reflow` so `align = "stretch"` boxes spanning multiple columns or sitting in a wider column re-wrap labels, notes, footers, and container headings to their real stretched track span before vertical placement and skip narrow single-column `scaled_width` clamping, eliminating spurious `W034` (`hollow-box`) warnings ([#444](https://github.com/tympan-dev/tympan/issues/444)).

## [0.11.0]

### Added

- **`report.texts` drawn-text inventory (`#439`):** Added `"texts"` to `tympan.report/v1` whenever `tympan-source` parses a `Figure` (including when geometry or layout fails), listing every drawn string plus `figure.alt` and synthesized fallback labels (`[box.d1]` -> `"D1"`) with `{ text, role, subject, path, line, column, span, fallback }`, exact inner value spans in `slots` and `sequence`, a wildcard-free AST collector in `tympan-engine`, and a bidirectional `OpKind::Glyphs <-> report.texts` corpus audit in `tests/audit/tests/texts.rs` ([#439](https://github.com/tympan-dev/tympan/issues/439), [texts-in-the-report RFC](docs/rfcs/2026-12-30-texts-in-the-report.md)).

### Fixed

- **`zone.note` / `callout.note` painting & `0.8` text-site checks (`#440`):** Painted `zone.note` and `callout.note` below titles with `title_gap` clearance in `tympan-layout`, and extended `math.rs` and `markup.rs` in `tympan-engine` to cover `figure.subtitle`, `box.footer`, `slots`, `zones`, `callouts`, `key_card.title`, timelines, and sequences ([#440](https://github.com/tympan-dev/tympan/issues/440)).

## [0.10.0]

### Added

- **Tauten `v2.1.0` zero-panic & complexity governance (`#429`):** Upgraded workspace runtime, static checker, and Lean 4 calibration to `tauten v2.1.0`, enabling `[startup]`, `[structure]` with `deny_panics = true` (zero panics across all 12 crates), `tauten-effects.lock`, and shrink-only `tauten-structure-ratchet.toml` ([#429](https://github.com/tympan-dev/tympan/issues/429)).
- **Certified `tympan-kernel::zone` predicates (Lean 4 proved, 53/53 claims, 141 mutants killed):** Proved exact integer `direct_incidence_cone_ok` (`|theta_n| <= 31.98 deg`), `curve_box_clear` (`G006`), `curve_label_clear` (`G007`), `curve_pair_clear` (`G008`), `soft_backdrop_member_contained`, `soft_backdrop_foreign_disjoint`, and `adaptive_scallop_hull_ok` (`22u..28u` lobe margin), plus calibrated bounded formal specs `spec/ConnectorGrammar.als`, `spec/ProportionHarmonization.als`, and `spec/AlignmentSearch.tla` (`5` Alloy + `4` TLA+ models in `bounded.json`) ([#430](https://github.com/tympan-dev/tympan/issues/430), [#431](https://github.com/tympan-dev/tympan/issues/431), [#432](https://github.com/tympan-dev/tympan/issues/432), [#434](https://github.com/tympan-dev/tympan/issues/434), [#435](https://github.com/tympan-dev/tympan/issues/435)).
- **Checked `Drawing` & companion crate exports (`#437`, `#438`):** Exposed `tympan_engine::run_drawing` returning `Option<CheckedDrawing>` only when `report.ok()`, plus `tympan_kit::builtin_file`, `rgb_to_oklch`, and `oklch_to_rgb` for direct in-process vector embedding in Frisket ([#437](https://github.com/tympan-dev/tympan/issues/437), [#438](https://github.com/tympan-dev/tympan/issues/438)).
- **Nine-slice adaptive scallop cloud & OKLab visual-mass `[key]` auto-docking (`#435`, `#436`):** Replaced uniform-scaled `cloud-backdrop` zones with a constant-margin (`22u..28u`) nine-slice adaptive scallop envelope, honored `[key]` card properties (`title`, `surface = "card"`, `columns`) for floating legends with deterministic OKLab visual-mass balancing, and added `1u` footer hairline dividers with widened pill/meta spacing (`ROW_PAD_X = 16u`, `META_GAP = 20u`) in `slots` cards ([#435](https://github.com/tympan-dev/tympan/issues/435), [#436](https://github.com/tympan-dev/tympan/issues/436)).

### Changed

- **Certified curve checking, de Casteljau labels, and aspect-aware cubics (`#430`, `#431`):** `curve_check` enforces proved `G006`/`G007`/`G008` clearances on `OpKind::Curve`, curve labels sample exact de Casteljau arc tangents/normals certified by `curve_label_clear`, and `route/curve.rs` uses aspect-aware Hobby/Hermite handles backed by a bounded `12 × 12` kernel-pruned handle lattice ([#430](https://github.com/tympan-dev/tympan/issues/430), [#431](https://github.com/tympan-dev/tympan/issues/431)).
- **Multi-slot row-scoped QP springs & `slots` modular width snapping (`#432`, `#433`, `#434`):** Bucketed straight-edge alignment springs by `(owner, side, row)` so multi-slot edges keep independent alignment springs without avoidable Z-jogs, snapped `slots` cards onto kit modular width tiers with a `W/H >= 0.72` aspect floor, and added `harmonize` (`1.4x` peer band + `2:3` optical slack) and `align_search` (`MAX_VPSC_SOLVES = 128`) modules ([#432](https://github.com/tympan-dev/tympan/issues/432), [#433](https://github.com/tympan-dev/tympan/issues/433), [#434](https://github.com/tympan-dev/tympan/issues/434)).

## [0.9.0]

### Added

- **`tympan arrange` two-stage automatic grid finder (`#42`):** New pure stage crate `tympan-arrange` (Network-Simplex tight layering, Barycenter/Median crossing minimization with slot-row port order and `[zone.*]` cohesion, exact bounded branch-and-bound refinement for compact containers, order-preserving `--keep` placement, and Stage-2 full kernel verification in `tympan-engine`). Accepts optional `[figure].flow` (`"right"` | `"down"`), box `rank` (`"first"` | `"last"`), and unarranged container `holds = [...]` (refused by `check`/`render` with `S035` naming `tympan arrange`), writes neat column-padded `areas` back atomically (`--keep`, `--all`, `--dry-run`, `-o OUT`), never writes an unsound grid, and records `arranged` (`scored`, `checked`, `written`, `finalists`) in `tympan.report/v1` ([#42](https://github.com/tympan-dev/tympan/issues/42), [arrange RFC](docs/rfcs/2026-12-27-arrange.md)).
- **`tympan mcp` stateless JSON-RPC 2.0 MCP server (`#410`):** Zero-new-dependency stdio server exposing `guide`, `check`, `render` (base64 PNG image content or SVG text), `fix`, and `arrange` purely in memory over `tympan-engine`, with optional in-memory `files` map for packs, kits, and data files ([#410](https://github.com/tympan-dev/tympan/issues/410), [diagnostics and CLI RFC](docs/rfcs/2026-12-23-diagnostics-and-cli.md)).
- Two new `0.9.0` showcase figures arranged automatically by `tympan arrange`: `gallery/showcase/signalbox.toml` and `gallery/showcase/foundry.toml` ([#42](https://github.com/tympan-dev/tympan/issues/42)).

## [0.8.0]

### Added

- **Bounded formal specification layer (`Alloy 6` + `TLA+` / `TLC`):** Calibrated structural models (`spec/SceneAlgebra.als`, `spec/AlignmentAlgebra.als`, `spec/ArrangeGrid.als`) and protocol models (`spec/FixLoop.tla`, `spec/ArrangeSearch.tla`, `spec/McpServer.tla`) with 16 planted mutants, 6 reachability probes, byte-deterministic `bounded.json`, and offline `scripts/bounded check` wired into `scripts/gate` ([#422](https://github.com/tympan-dev/tympan/issues/422), [kernel v2 and bounded specs](docs/rfcs/2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md)).
- **`tympan-kernel` v2 certified curves & shape envelopes (Lean 4 proved):** Added `curve.rs` (`CurvePiece` lines/quadratics/cubics via exact integer Wang-Trisection flatness + Bernstein convex hull + 4-axis SAT) and `shape.rs` (`ShapeEnvelope`, `HalfPlane`, `ConvexPart`, `PortSpan`, `check_anchored_caption`), bringing the kernel proof record to **46 proved claims** (`134` in-Lean perturbations, `0` failures, `0` non-standard axioms) ([#423](https://github.com/tympan-dev/tympan/issues/423), [kernel v2 and bounded specs](docs/rfcs/2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md)).
- **Tympan Source v2 & composable primitives:** Span-tracked `edges = '''...'''` micro-grammar (`->`, `--`, `<->`, `~>`, chains, `[a, b]` lists, `box.slot` ports, inline `[attrs]`), `[figure].subtitle`, `target = "column" | "wide" | "slide"`, orthogonal `surface` (`card | tint | solid | wash | none`), directional `accent`, stepped `copies = 2..4`, `kind = "ellipsis"`, borderless subgrids, container `heading = "banner" | "badge"` + `footer`, non-hierarchical z-layer `-1` `[zone.<id>]` backdrops, box-anchored `[callout.<id>]` captions checked by `G019`, and grid-placeable framed `[key]` legend cards ([#425](https://github.com/tympan-dev/tympan/issues/425), [#426](https://github.com/tympan-dev/tympan/issues/426), [surface v2](docs/rfcs/2026-12-29-surface-v2-and-composable-primitives.md)).
- **Unified `slots = '''...'''` compartment cards:** Multi-row cards with named slot ports (`box.slot`), right-aligned `meta` tags, per-row `color`/`surface` highlights, `---` dividers, `...` omission rows, and optional footers ([#88](https://github.com/tympan-dev/tympan/issues/88), [tables and classes](docs/rfcs/2026-12-24-tables-and-classes.md)).
- **Hermetic packs & declarative parametric shape compiler:** Local relative `imports = [...]` DAG loader (`S032` missing pack, `S033` cycle/budget, `S034` SHA-256 mismatch), `[preset.<name>]` + `use`, `[shape.<name>]` compiler audited at load time by proved `tympan_kernel::shape` predicates (`K011` slot outside outline, `K012` invalid port span), and official built-in `packs/editorial.toml` (`parallelogram`, `folded-note`, `cloud-backdrop`, `chevron`, `browser-frame`, `curly-bracket`, plus presets `service_card`, `vault`, `soft_zone`) ([#427](https://github.com/tympan-dev/tympan/issues/427), [#233](https://github.com/tympan-dev/tympan/issues/233), [shape libraries](docs/rfcs/2026-12-29-shape-libraries-and-hermetic-imports.md)).
- **Certified curved, direct, quiet-tie, and whisker connectors:** `route = "curve"` (`~>`), `route = "direct"`, `--` quiet neutral ties, and `join = "whisker"` smooth tributaries rendered via `OpKind::Curve` and certified against `tympan_kernel::curve` ([#428](https://github.com/tympan-dev/tympan/issues/428), [editorial kit v2.1](docs/rfcs/2026-12-29-editorial-kit-v21-and-reading-calibration.md)).
- Flagship `0.8.0` showcase `gallery/showcase/herbarium.toml` exercising all new primitives in light and dark themes ([#428](https://github.com/tympan-dev/tympan/issues/428)).

### Changed

- **Editorial Kit v2.1 calibration:** Flipped figure-ground stroke hierarchy (`box.plain = 1.5`, `container = 1`, `role.primary = 2.5` composable with dashed/dotted borders, `edge.default = 1.5`, `edge.thick = 2.5`), widened wrap measures (`box = 136`, `note = 136`, `edge = 108`), added `3u` label-note breathing gap, richer OKLab fill/border mixes, modular widths `[84, 112, 144, 180, 224, 272]`, and calibrated `W038` (`empty-quarter`), `W040` (`many-hues`), `W024`, `W034`, and `W039` ([#424](https://github.com/tympan-dev/tympan/issues/424), [editorial kit v2.1](docs/rfcs/2026-12-29-editorial-kit-v21-and-reading-calibration.md)).

## [0.7.0]

### Added

- Reading rules `W028`–`W041` (`more-bends-than-needed`, `long-way-round`, `turns-away`,
  `through-a-stranger`, `parted-pair`, `ragged-siblings`, `hollow-box`, `fork-off-middle`,
  `label-sides`, `full-gap`, `empty-quarter`, `uneven-track-widths`, `many-hues`, `against-flow`)
  with integer evaluators, `max`-bounded `[[allow]]`, and tried `align_with` / `lane` cures;
  `W004` (`long-detour`) and `W006` (`needless-bend`) are retired with tried `A001` rewrite fixes
  to `W029` / `W028` with `max` ([#392](https://github.com/tympan-dev/tympan/issues/392),
  [reading rules](docs/rfcs/2026-12-27-reading-rules.md)).
- `tympan render -o out.svg --selectable-text` writes real `<text>` and `<tspan>` elements with
  explicit glyph positions and deterministic embedded subsetted WOFF2 data-URI fonts (supporting
  `--snap-width`, `--transparent`, and `--themes`; refused on raster `.png` / `.gif` with `S019`)
  while keeping outlined SVG as the default ([#36](https://github.com/tympan-dev/tympan/issues/36),
  [#5](https://github.com/tympan-dev/tympan/issues/5),
  [export and snapping](docs/rfcs/2026-12-23-export-and-snapping.md)).

### Changed

- Adopted the `tauten` 2.0 (`v2.0.3`) runtime library & Sovel macros while keeping
  `tympan-kernel` zero-dependency `no_std`: `#[tauten::startup]` + `tauten::cap::{ReadDir, WriteDir}`
  and crash-safe `tauten::durable::publish_atomic` (with directory fsync and `FakeFs` conformance
  tests) in the `tympan` CLI; `#[tauten::refined(..., serde)]` bounds in `tympan-model` and
  `tympan-source`; `#[tauten::persisted]` on `Report` and `Plan`; `#[tauten::pure]` and
  `#[tauten::requires]`/`#[tauten::ensures]` on stage contracts; and generative
  `tauten::brand::Brand<'id>` / `BrandedVec` track/gap index isolation in `tympan-layout`
  ([#421](https://github.com/tympan-dev/tympan/issues/421)).
- Migrated workspace static analysis and kernel proof verification from Tauten 0.12 to Tauten 2.0
  (`v2.0.3`): compiler-backed MIR effect and crate-boundary lock (`tauten.v2.toml`), transitive
  persisted ADT shape lock (`tauten-persisted.lock` for `Report` and `Plan`), zero-unsafe audit,
  and single-session in-Lean kernel proof calibration (`proofs/Calibrate.lean`, `proofs/gate.sh`)
  ([#420](https://github.com/tympan-dev/tympan/issues/420)).
- Moved own-route mark clearance (`G009` / `X002`), snapped box/label merge detection (`X002`),
  and sequence stroke-against-box (`G006`) and arrow-endpoint (`G009`) checks into
  `tympan-kernel` with Lean proofs (`check_sound_own_marks`, `check_merged_total`/`sound`/`exact`,
  `check_sound_stroke_box`, `check_sound_stroke_ends`); deleted the unproved engine copies
  (`meets::heads`, `raster::merged`) and emptied `sequence.tested_only` (`[]`) in
  `tympan.report/v1` ([#394](https://github.com/tympan-dev/tympan/issues/394),
  [settled collision rules in the kernel](docs/rfcs/2026-12-27-settled-rules-in-the-kernel.md)).

## [0.6.0]

### Added

- `[box.<id>]` accepts `align_with = { x = "<id>", y = "<id>" }` to pin horizontal and/or vertical
  centres symmetrically equal across containers (refusing unknown targets with `S012`,
  self-alignment or conflict with `offset` or `align` on that axis with `S013`, and unsatisfiable
  hard constraint chains with `G010`) ([#391](https://github.com/tympan-dev/tympan/issues/391),
  [alignment by relation](docs/rfcs/2026-12-27-alignment-by-relation.md)).
- New warning `W027` (`replaceable-offset`) flags a hand `offset` that is now redundant or
  replaceable by `align_with`, offering the removal or `align_with` rewrite as a tried fix
  ([#391](https://github.com/tympan-dev/tympan/issues/391)).
- Editorial visual hierarchy, crossing cutouts, pure optical SVGs, and calm sequences
  ([#393](https://github.com/tympan-dev/tympan/issues/393),
  [the look](docs/rfcs/2026-12-27-the-look.md)):
  - `[box.<id>]` accepts optional `role = "primary" | "quiet"` on any shape, container or table to
    promote focal boxes (heavier border and deeper fill by default) or recede background ones
    (paper fill, calmer border, muted text); kits may customise both via `[role.primary]` and
    `[role.quiet]`.
  - Nested `panel` containers step across three depth tones (`panel_depths[0..=2]`, defaulting to
    `>= 0.02` OKLab lightness steps per level, lifting depth 2+ to paper on light themes),
    customisable via `[theme.<t>.panel_depth]` (`fills`, `lines`, or `flat = true`).
  - `[theme.<t>.derive]` adds paper-relative OKLab `mix` and `hue_shift` rules and an optional
    `border` derivation (with explicit `border` overrides in `[theme.<t>.color.<c>]`), keeping
    box borders calmer than edge routes while checked under APCA `W026`.
  - Orthogonal crossings between different edge routes and crossings of routes over container
    borders leave clean 2.5-unit geometric cutouts on the background stroke in SVG and PNG
    (preserving transparency under `--transparent` and container fills inside nested groups).
  - Standard SVG exports emit pure unfitted optical glyph outlines (keeping `fit.rs` vertical
    pixel-fitting strictly on raster PNG/GIF and snapped-SVG exports) and apply variable-font
    `GRAD` (or `+35 wght` centred on nominal advances) on dark-theme SVGs with `Run::ink`
    outward-unioned so every painted outline stays inside its checked `Role::Label` rectangle.
  - Sequence lifelines and uncoloured messages default to neutral `slate` while participant headers
    keep their box colour, and `alt` / `else` / `opt` / `loop` frame headers draw inside framed
    corner badges checked by the kernel.
- Font fallback lists and inline markup in labels
  ([#409](https://github.com/tympan-dev/tympan/issues/409),
  [#87](https://github.com/tympan-dev/tympan/issues/87),
  [code, bold and italic](docs/rfcs/2026-12-27-code-and-bold.md)):
  - Kit text roles (`[text.<role>]`) accept optional `fallbacks = ["..."]`, `mono = "..."`, and
    `italic = "..."`, validated against `[font.*]` (`K003` / `K005`). When a role's primary font
    lacks a character, `tympan-text` resolves characters deterministically through `fallbacks` in
    order, splitting contiguous sub-runs fitted by each cut's own heights onto one baseline, and
    only emits `T001` when no font in the chain has the character.
  - Labels, notes, headings, edge labels, sequence steps, timeline items, and chart labels
    recognise inline `` `code` `` (shaped in `mono` at `15/16` size with smart marks, `uppercase`,
    and `$` disabled), `**bold**` (raising weight and clamping to the face's `wght` axis),
    `*italic*` (shaped in `italic` when present), and `` \` `` / `\*` escapes outside math and
    table row definitions; non-flanking or unpaired `*` (such as `0..*` and `2 * 3`) stay literal,
    and soft-wrapped lines continue bold/italic spans across breaks while author-written `\n` ends
    them.
  - New diagnostics: `T007` (`unpaired-backtick`) with a tried fix escaping the backtick, and
    `T008` (`no-italic-font`) with a tried fix rewriting `*words*` to `**words**`.
- Reading-rules frame and first measures ([#411](https://github.com/tympan-dev/tympan/issues/411),
  [#392](https://github.com/tympan-dev/tympan/issues/392),
  [reading rules](docs/rfcs/2026-12-27-reading-rules.md)):
  - `tympan.report/v1` gains `sound` and `clean` on the report and `blocks` on each diagnostic;
    `ok` now means `sound` with no unexcused finding of a promoted rule. `--format text` appends
    `, not clean` after the verdict only when `sound && !clean`.
  - `[[allow]]` accepts `max` for reading rules (`W022`–`W025`). An `[[allow]]` of a reading rule
    without `max` is refused (`S015`) with the measured value as a tried fix; when the measure
    exceeds `max` the finding comes back; when the finding is gone `A001` fires as before.
  - `diagnostics.toml` supports `promoted = "x.y.z"` on `W` codes (`catalogue::promoted`), checked
    by `scripts/gate` against the statement of record in `docs/spec/reading.md`.
  - New reading-rule warnings: `W023` (`duplicate-label`, two boxes carrying the same words),
    `W024` (`isolated-box`, a leaf box with no incident edge on itself or any enclosing container
    in a diagram with edges), and `W025` (`crowded-side`, a box side with ends closer than 12 units,
    un-paired incoming/outgoing neighbours, or more than 3 ends).
- `[box.<style>]` in a kit accepts an optional `widths` array of strictly ascending even positive
  whole scene units (empty `[]` disables quantization; malformed entries are K005). The built-in
  kit sets `widths = [96, 128, 160, 208, 272]` on `[box.plain]`, `[box.cylinder]` and
  `[box.document]` ([#389](https://github.com/tympan-dev/tympan/issues/389),
  [sizes and shapes](docs/rfcs/2026-12-27-sizes-and-shapes.md)).
- Faint borders, routes and chart lines warning and report (`W026` `faint-line`,
  [#369](https://github.com/tympan-dev/tympan/issues/369),
  [#393](https://github.com/tympan-dev/tympan/issues/393)):
  - `tympan check` warns with `W026` when a drawn border, route, arrowhead, chart series line or
    reference line falls below APCA `Lc 30` against what is painted behind it (excluding `panel`
    container rims, chart gridlines and sequence frames).
  - `report.contrast[i]` gains optional `lines` (`ratio`, `needs`, `id`) computed by the same
    function as `W026`, and `--format text` prints it beside the text contrast measures.
  - `tympan kit check` reports faint kit role lines as `W026` and deduplicates specimen `W026`
    findings for the same colour pair.

### Changed

- Built-in kit refreshed to Kit v2 ([#393](https://github.com/tympan-dev/tympan/issues/393),
  [#409](https://github.com/tympan-dev/tympan/issues/409),
  [#87](https://github.com/tympan-dev/tympan/issues/87),
  [#388](https://github.com/tympan-dev/tympan/issues/388)):
  - Unified variable typeface family: **Inter** (`Inter-Variable.ttf` and
    `Inter-Italic-Variable.ttf`, SIL OFL 1.1) replaces DM Sans and Space Grotesk, paired with
    **JetBrains Mono** (`JetBrainsMono-Variable.ttf`, SIL OFL 1.1) for inline `` `code` `` and
    table column types, and `NotoSansMath-subset.ttf` for math. Greek (`Ω α β`), Cyrillic
    (`Привет`), and common technical symbols (`✓ ✗ ⇒ ⇐ ⇔ ⌘ ⌥ ⇧ ⏎ ★ ☆ ⚠`) now render natively
    with zero missing-glyph errors while non-bundled scripts (Arabic, Hebrew, Han, Kana) still
    report `T001`.
  - 830 px-native type scale, box rhythm, and default wrapping: `title` 20/600 (`wrap_width = 720`),
    `box` 14/600 (`wrap_width = 92`), `note` 12/400 (`wrap_width = 100`), `edge` 12/500
    (`wrap_width = 66`), `group` 11/600 uppercase; `[box.plain]` `widths = [68, 92, 120, 152, 200]`;
    `column_gap = 28`, `row_gap = 30`, `clearance = 10`, `margin = 20`, `title_gap = 18`;
    compact arrowheads (`head_length = 5`, `head_width = 4`). 35 of 41 gallery and showcase
    figures (85.4%) fit natively at `<= 830` units with zero `W014` warnings, and hand `\n`
    line breaks are retired from `09-seed-library.toml` and `waterworks.toml`.
  - Editorial palette: paper-relative OKLab washes, calmer default box borders (`chroma = 0.55`,
    APCA `Lc >= 30`), near-neutral box text for one calm typographic voice, three-step `panel_depth`
    elevation, warm amber dark-theme orange, and Variant B deep chromatic dark solids (`L = 0.38..0.48`)
    paired automatically with light `kit.ink` text (`solid_ink`) across table headers, bars, and charts.
- Box placement now runs a deterministic global 1D separation-constraint solver across all nested
  containers on X and Y (retiring greedy `settle.rs` while leaving the Lean-proved `tympan-kernel`
  untouched): cross-container straight edges, fork centring, sibling container row matching and
  table row-to-row joins are solved simultaneously, straightening figures such as
  `gallery/showcase/observatory.toml` (with all five `offset` and four `min_height` overrides
  removed) and `gallery/showcase/bakery.toml` (`Delivery bicycle -> Quay café`) automatically.
  Tried fixes for `W006` and `W017` now offer `align_with` rather than pixel `offset`s
  ([#391](https://github.com/tympan-dev/tympan/issues/391),
  [alignment by relation](docs/rfcs/2026-12-27-alignment-by-relation.md)).
- Whole-side port assignment, paired reciprocals, heading-clear ports, and outer-arc self-loop
  labels ([#390](https://github.com/tympan-dev/tympan/issues/390),
  [ports per side](docs/rfcs/2026-12-27-ports-per-side.md)):
  - `SidePorts` subtracts horizontal projections of enclosing container `Frame::heading`s (grown
    by `kit.spacing.clearance` and arrowhead/stroke half-width) from `usable` spans when a child
    box's `N` or `S` edge crosses that container border, widening the box via `Demand.boxes` only
    when no clear span fits; `gallery/tympan/05-school-timetable.toml` retires `to_port = "n:+48"`.
  - Bare reciprocal edge pairs (`a -> b` and `b -> a`) route together on parallel facing or elbow
    tracks one `lane_pitch` apart with labels on opposite outer sides; where a facing side takes
    one point only, one edge takes the point and the other routes by the nearest flat side in at
    most two bends.
  - Straight facing lines keep straight-line priority and fixed positions while remaining unfixed
    ports re-spread across the clear intervals left; flat mixed-direction sides partition
    interleaved ends with at least `1.5 * apart` between groups or rebalance onto an open adjacent
    side without adding crossings; 3+ bare fan-out edges on one side share an aligned bus stem;
    self-loops carrying both middle and end labels group them along the outer arc (`seedbank`).
- Perceptual contrast evaluation in `tympan check`, `tympan kit check`, heatmap cells, timeline
  arrows and derived solid fills now uses deterministic integer/LUT APCA-W3 `|L^c|` against
  continuous size-and-weight thresholds for text (`W002`) and `Lc 30` for non-text lines (`W026`)
  instead of WCAG 2.1 ratios; `report.contrast` reports `|L^c|` values and `--format text` formats
  them as `Lc N` ([#393](https://github.com/tympan-dev/tympan/issues/393),
  [#369](https://github.com/tympan-dev/tympan/issues/369),
  [the look](docs/rfcs/2026-12-27-the-look.md)). Built-in kit `muted`, dark `text` and dark `solid`
  colours were adjusted where needed to clear APCA in both themes.
- `W022` (`duplicate-edge`) is now promoted to blocking (`promoted = "0.6.0"`, `blocks = true`):
  an unexcused duplicate edge sets `ok = false` with exit status 1 and writes no artifact; its
  tried fix removes the duplicate edge, or an `[[allow]]` with `max` excuses it
  ([#411](https://github.com/tympan-dev/tympan/issues/411),
  [#392](https://github.com/tympan-dev/tympan/issues/392)).
- Timelines with `after` arrows now choose rows independently within each lane so same-lane arrows
  stay straight or a single L and cross-lane arrows leave from the near side of their lane, grow
  corridor room on lanes crossed by multi-bend arrows when that reduces corners, and clamp each
  arrow corner's radius to its own two adjoining legs instead of the arrow's shortest leg. Plans
  without `after` stay byte-for-byte identical, and editing an item leaves the rows of other lanes
  alone ([#374](https://github.com/tympan-dev/tympan/issues/374)).
- Plain and shaped leaf boxes keep their own width (snapped up to `style.widths` when no explicit
  `width` is stated) and centre horizontally in their cell instead of stretching across the column;
  write `align = "stretch"` to fill the column. Leaf boxes also keep their own natural height rather
  than stretching vertically to match a taller neighbour in the same row, while sibling containers
  sharing a grid row default to vertical stretch so their top and bottom edges align with spare
  height below the inner grid ([#389](https://github.com/tympan-dev/tympan/issues/389)).
- `diamond`, `hexagon`, `oval` and `cloud` no longer stretch (`BoxShape::stretches` is `true` only
  for `rectangle`, `cylinder`, `document` and `queue`); equal column heights are never applied where
  they would make a diamond wider than 2.2 to 1, and `cloud` height growth caps at `2 * h + 16`
  units. `document` rounds its two upper corners (`radius = 8` in the built-in kit), `person` draws
  as a rounded card (`radius = 8`, `headroom = 0`, `padding = [38, 20, 14, 20]`) with an integrated
  20-unit head-and-shoulders outline emblem above the caption, and `[box.cylinder]` padding is
  calibrated to `[28, 20, 12, 20]` so labels sit optically centred in the open cylinder body
  ([#389](https://github.com/tympan-dev/tympan/issues/389)).

## [0.5.0]

### Added

- Charts inside a diagram and several charts in one figure: `[chart.<id>]` ids can be named in
  `[figure].areas` (or a container's `areas`) beside `[box.*]` boxes and `[[edge]]` connections,
  or arranged side by side without boxes. Standalone single charts without `areas` read and draw
  byte-identically as before; multiple charts without `areas` are refused (S004) and timelines
  inside a diagram stay refused by name (S003). Embedded charts are sized by `tympan-chart`, laid
  out as plain chart cards by `tympan-layout`, merged into one scene and drawing with disjoint
  stroke groups so `tympan-kernel::check` and `tympan-chart::findings` check every diagram and
  chart rule together (catching edge labels colliding with chart words), summarized in
  `report.charts` and `reading`, compared in `check --before`, and emitted as `"chart"` picture
  steps in `check --plan` ([#232](https://github.com/tympan-dev/tympan/issues/232),
  [#91](https://github.com/tympan-dev/tympan/issues/91),
  [charts](docs/rfcs/2026-12-23-charts.md)).
- `[figure]` accepts `edge_color = "neutral"` (default), `"target"` (the 0.4.0 rule) or `"source"`
  to choose the colour of edges (and table `->` references) that state no `color`
  ([#387](https://github.com/tympan-dev/tympan/issues/387),
  [neutral lines and a key](docs/rfcs/2026-12-27-neutral-lines-and-a-key.md)).
- `[[key]]` adds an ordered, checked figure legend below the grid on diagrams of boxes: each entry
  gives `label` and at least one of `color`, `style` (`"solid"`, `"dashed"`, `"dotted"`, `"thick"`),
  `border` or `shape` (not `"text"`), wraps within the grid's width without widening the canvas,
  emits `box`/`line`/`text` steps in `--plan`, and refuses any entry that matches no drawn box or
  edge with A002 (`unused-key`, exit 1) offering removal as a tried fix
  ([#332](https://github.com/tympan-dev/tympan/issues/332),
  [#387](https://github.com/tympan-dev/tympan/issues/387)).
- Heat maps (`kind = "heatmap"`), ISO-week calendars (`kind = "heatmap"` with daily `YYYY-MM-DD`
  dates and no `y`), and waffle charts (`kind = "waffle"`): Tympan derives a perceptually
  separated colour ramp from one kit role (or a symmetric diverging pair around `mid`), refuses
  ramps whose neighbouring steps fall below `OKLab` distance 8.0 (S012), prints centred cell
  values with automatic `ink`/`paper` contrast selection when `values = true` (omitting cells too
  small with W015), draws empty outline-only cells for missing pairs, enforces duplicate-cell and
  range checks (S012) and the 400-cell / 53-week cap (S016), fills waffle squares column-major
  bottom-to-top with a checked swatch legend, and reports cell counts, value domain and step
  thresholds in `report.charts`
  ([#331](https://github.com/tympan-dev/tympan/issues/331),
  [cells in a grid](docs/rfcs/2026-12-27-cells-in-a-grid.md)).
- Every report now includes `reading`: the placed figure in words, built from the placed scene
  (`null` when no scene was placed). In JSON it records rows, container groups, placed lines
  (ends, sides, legs, way, direction, heads and stems), dominant flow, crossings and isolated
  boxes for diagrams, and concise summaries for sequences, charts and timelines. In `--format
  text`, a `reading:` block of at most 12 lines prints after contrast and before diagnostics
  ([#386](https://github.com/tympan-dev/tympan/issues/386),
  [the figure in words](docs/rfcs/2026-12-27-the-figure-in-words.md)).
- `check --before` now compares timelines instead of refusing them: items match by `id` (or by
  lane, label and order when no `id` is stated, saying so), reporting date, lane, row and arrow
  changes as well as added and removed items. Comparing a timeline against itself exits 0 with
  empty changes ([#398](https://github.com/tympan-dev/tympan/issues/398),
  [timelines](docs/rfcs/2026-12-25-timelines.md)).
- W022 (`duplicate-edge`) warns when two edges share the same ends (including row references),
  heads, style and label, and offers removing the second edge as a tried fix
  ([#403](https://github.com/tympan-dev/tympan/issues/403)).
- `tympan fix FIGURE` applies tried fixes one after another, checking after each and keeping a fix
  only when its target diagnostic is gone and the figure is strictly better, writing the file
  atomically at the end only when something was kept. `--code` (repeatable) limits to those codes,
  `--fix N` with one `--code` and one matching diagnostic chooses its Nth fix, `--dry-run` writes
  nothing (printing `fixed_source` in JSON or a unified diff in text), and `-o OUT` writes
  elsewhere. The report gains optional `applied`, `not_kept` and `fixed_source` keys and `changes`
  against the original file; a new `[[allow]]` is never written
  ([#385](https://github.com/tympan-dev/tympan/issues/385),
  [fix command](docs/rfcs/2026-12-27-fix-command.md)).
- `to` (or `from`, not both) in `[[edge]]` may be a list of box ids: `to = ["barn", "house",
  "mill"]` expands to one edge per id in the order written, copying every other key. Edge names
  are as if written apart (`well>barn`, `well>house`, `well>mill`); `id` and `label` are refused
  on a list edge (`label` offers the separate `[[edge]]` tables as a tried fix), and
  `check --before`, findings and fixes name the entry (`edge[0].to[1]`)
  ([#405](https://github.com/tympan-dev/tympan/issues/405)).
- A box or container without `label` shows its id in words: `[box.rain_gauge]` alone says
  “Rain gauge”. Both `_` and `-` become spaces. `label = ""` still leaves the box without words,
  and tables and lifelines still use the id as written
  ([#404](https://github.com/tympan-dev/tympan/issues/404)).
- For common keys from other diagram languages, S003 now says what to write instead and offers
  a tried fix where possible. For example, `bidirectional = true` becomes `from_head = "triangle"`,
  and `direction` is removed because the order in `areas` says it
  ([#406](https://github.com/tympan-dev/tympan/issues/406)).

### Changed

- Edges without `color` now default to the kit's neutral colour (`slate`) instead of inheriting
  the target box's hue; set `edge_color = "target"` in `[figure]` to restore the 0.4.0 rule
  ([#387](https://github.com/tympan-dev/tympan/issues/387)).
- Tree forks now apply uniformly to every box shape (including labelled branches in different
  colours and spanning tree parents above or below their children), paint the shared stem and
  entire distributor bar up to each child's turn in `kit.neutral.line` when branch colours differ,
  and place branch labels on their drop legs
  ([#387](https://github.com/tympan-dev/tympan/issues/387)).
- `check` and `render` check geometry and contrast across the whole kit, including themes
  other than light and dark. A pixel grid is checked in every theme before a file is written.
  `--theme` still chooses what to draw and which result appears first. A colour missing only
  in dark mode now fails even a light-mode check, before it can break Markdown rendering
  ([#384](https://github.com/tympan-dev/tympan/issues/384)).
- A narrow figure stays at its own width on a wider page, before `--scale`. This applies to
  `check`, PNG, GIF, snapped SVG and Markdown PNGs. To fill the width as before, add `--upscale`
  or put `upscale=true` in the PNG marker. Otherwise `clamped_from` on the artifact reports a
  width that would have enlarged it; this is not a warning
  ([#384](https://github.com/tympan-dev/tympan/issues/384)).
- `check` now checks the snapped drawing too, at `--width PX` or the figure's `target.width_px`,
  otherwise 830. Use `--scale N` as for a PNG. A size limit (X001) or snapping finding (X002)
  now fails `check` at that size; the JSON report lists the pixel grids tried under `judged`
  ([#384](https://github.com/tympan-dev/tympan/issues/384)).
- Small type is now W014 on a page of 830 pixels unless you state a width. Headings and table
  keys count too. An exception for the retired W005 gets a tried edit to update or remove it
  ([#384](https://github.com/tympan-dev/tympan/issues/384)).
- T001 now names every distinct character the kit's fonts lack (up to eight, with a count of
  the rest), with its Unicode code point and script, and points its span at the first missing
  character instead of the whole string
  ([#407](https://github.com/tympan-dev/tympan/issues/407)).

### Fixed

- Self-loops now work on `pill`, `oval`, `circle`, `cylinder`, `queue`, `hexagon` and `diamond`
  boxes (using a same-side U-loop on flat `Span::All` sides and open corner loops on curved
  shapes), and G017 names the shapes that take a loop when refused on a `cloud`
  ([#402](https://github.com/tympan-dev/tympan/issues/402)).
- Sequence `alt` and `else` guards of a frame now align on one shared x coordinate and widen the
  frame leftward rather than crossing an activation bar
  ([#399](https://github.com/tympan-dev/tympan/issues/399)).
- Sequence frame borders and dashed branch dividers now break cleanly around activation bars they
  cross, including under `--transparent`
  ([#400](https://github.com/tympan-dev/tympan/issues/400)).
- A `document` box now accepts a bottom (`s`) port at the lowest point of its wave (`s:1/4`), so
  an edge to a box directly below routes straight down instead of detouring round the side
  ([#401](https://github.com/tympan-dev/tympan/issues/401)).

### Fixed

- On a timeline, a span whose label does not fit inside its bar on one line is now tried inside
  the bar broken into two balanced lines before moving outside. When it still sits outside, it
  stands within the kit's label gap of its own bar and keeps at least twice that gap before the
  next item on the row (pushing the next item to another row when nearer), so a short bar no
  longer reads as blank beside a label that looks attached to its neighbour
  ([#397](https://github.com/tympan-dev/tympan/issues/397)).

## [0.4.0]

### Added

- The report of a figure without an error says what contrast was measured on its text, under
  `contrast`, and `--format text` in a line after the first: in each theme drawn, the text nearest
  to being too faint on a fill, on the paper and on a solid
  ([#330](https://github.com/tympan-dev/tympan/issues/330)).
- Where a label is too long for its place (G004), or type is too small for where the figure is
  shown (W005, W014, G011), the labels broken into lines of even width are offered as a tried fix:
  the fewest labels and lines that cure it, at spaces only, in boxes, notes, lines' labels, the
  title and a sequence's words. It is listed after a fix that keeps your lines
  ([#329](https://github.com/tympan-dev/tympan/issues/329)).
- A kit's symbol may have round line ends and joins (`stroke-linecap`, `stroke-linejoin`) and say
  `currentColor`, the box's line, so that line icons come over with a small rewrite, shown by
  `tympan guide kit`. What a round end paints counts against the symbol's bounds
  ([#328](https://github.com/tympan-dev/tympan/issues/328)).
- `reveal = 2` on a box or an edge says in which frame it first appears. The figure is laid out
  once, every frame is checked, and `check` says how many there are, with what each adds under
  `frames`. A number that says less than what holds, or a frame that adds nothing, is S030 with a
  tried fix. `render --frames` writes one SVG or PNG to each, `loaf.1.png` on (with `--themes`,
  `loaf.light.1.png`), the last the same bytes as without it. A GIF of such a figure holds each
  frame and fades only what is new into the next, and each step of its plan says its `reveal`;
  `tympan guide frames` is the guide
  ([#89](https://github.com/tympan-dev/tympan/issues/89),
  [frames](docs/rfcs/2026-12-25-frames.md)).
- A timeline, `kind = "timeline"`: lanes, a bar for each stretch of work and a diamond for each
  milestone on a time axis, with the words inside a bar or beside it, and S031 for an item whose
  dates, as written, are over before what it comes `after` ends. A kit sizes it in `[timeline]`.
  `after` draws an arrow from the earlier item to the later one, round what stands between; an
  arrow with no way is G018 and one of more than four corners is warned of (W021), with a wider
  size or two lanes swapped offered where that cures it.
  `lines` marks a day down all lanes with a dashed line and `bands` tints a stretch of time behind
  them, each named above the lanes: names that would meet stand to either side or in another row,
  and one with no place is G004 with a tried fix. W007 warns of two too close to tell apart.
  `[[allow]]` accepts a warning of a timeline as of a diagram or a chart; an error of one is not
  accepted.
  `tympan guide timelines` is the guide
  ([#326](https://github.com/tympan-dev/tympan/issues/326)).
- Proved: the test behind G011 for a printed page is now in the kernel, and `print_size_exact`
  says it decides `em * width_mm * 720 >= min_pt * canvas * 254` exactly, for every input. No
  verdict changes ([#33](https://github.com/tympan-dev/tympan/issues/33)).
- Proved: the kernel's functions that had no proof of returning have one: `crossings` on every
  admitted scene, `stroke_meets`, `snap_rect` and `size_tracks` on every input
  ([#33](https://github.com/tympan-dev/tympan/issues/33)).
- Proved: track sizing gives each row and column at least its content's size, or exactly its fixed
  size, one after another with exactly their gaps, and places them whenever it can
  ([#33](https://github.com/tympan-dev/tympan/issues/33)).
- `check --plan` gives a table as a step, `"draw": "table"`: its place, head and border, and in
  `rows` each row's rectangle, words and keys. Each end of a line has a `row`, the one it is at, or
  `null`. A figure with a table was refused before (X004)
  ([#327](https://github.com/tympan-dev/tympan/issues/327)).

### Fixed

- The dashed or dotted border of a table had gaps beside its head, or was solid below it, where the
  figure was moved down to make room for a line or a label at the top
  ([#362](https://github.com/tympan-dev/tympan/issues/362)).
- A box pushed over its neighbour's round corner was reported as K009, about the box it lies over.
  It is now told as what it is, the two too near (G003), with the fixes for that; K009 is for what
  a box holds itself, and for what exceptions would let cross a corner
  ([#359](https://github.com/tympan-dev/tympan/issues/359)).

## [0.3.0]

Words without a box, borders that say something, warnings that can be accepted, and lines named by
their ends. What it does and does not do is in the [release notes](docs/releases/0.3.0.md).

### Added

- Where edges of one `trunk` find no way, or meet, and the figure draws with no error as separate
  lines, taking that `trunk`'s keys out is offered as a tried fix, after the best fix that keeps it
  ([#350](https://github.com/tympan-dev/tympan/issues/350)).
- `shape = "text"` is a box of words alone, without outline or fill: a footnote, a caption, a remark
  with a line to what it is about. It is as large as its words, `align` places it and its lines are
  flush with that side; it is checked as every box is
  ([#322](https://github.com/tympan-dev/tympan/issues/322)). **A kit that extends the built-in one
  and has a `[box.text]` of its own** is refused until the style says `shape = "rectangle"`, which
  keeps what it drew: K010, with that as a tried fix.
- A box takes `border = "dashed"`, `"dotted"` or `"thick"`, whatever its shape, also a container or a
  table: for what is planned, a looser grouping, or the one box that matters. Dashes are fitted to
  each side, corners are solid, and a line never ends in a gap. A kit restates them or adds its own
  in `[border.<name>]`; `--geometry` and the plan give the border. Figures without the key are drawn
  as before, but the built-in kit has a new digest, so `tympan md check` asks for one `md render`
  ([#321](https://github.com/tympan-dev/tympan/issues/321)).
- An `[[allow]]` may name a warning: it is then listed under `excused` with its reason, no longer
  counts for `--deny-warnings`, and is A001 once the warning is gone. `items` names all the
  subjects of the warning, three for W003; a wrong number, or a warning that depends on a size
  given on the command line, is S015 ([#319](https://github.com/tympan-dev/tympan/issues/319),
  [accepted warnings](docs/rfcs/2026-12-25-accepted-warnings.md)).
- A report lists what a figure's `[[allow]]` excuse under `excused`, each with the finding's
  message, subjects and measurements and the exception's `index`, `line` and `reason`, and counts
  them in `counts.excused`; the text reports say it too. Both keys are always there, in
  `tympan.report/v1` and in the counts of the Markdown report
  ([#319](https://github.com/tympan-dev/tympan/issues/319)).
- A kit in Arimo, `kits/arimo`, for a figure drawn again in another app from its plan: Arimo has the
  widths of Arial and Liberation Sans, so words take the same room there. It is in the repository,
  not in the binary ([#295](https://github.com/tympan-dev/tympan/issues/295)).

### Changed

- A fix whose application would leave an `[[allow]]` unused (A001) is no longer offered
  ([#319](https://github.com/tympan-dev/tympan/issues/319)).
- An edge with no `id` is named by its ends, `desk>shelf`, and no longer `edge[3]`: in subjects,
  messages, `--geometry`, `--before`, the plan and the `items` of an `[[allow]]`. A second edge
  with the same ends is `desk>shelf~2`, and only such an id is `positional` in the plan. An
  `[[allow]]` that names an edge as `edge[3]` is refused (S029) with a tried fix that writes the
  id ([#318](https://github.com/tympan-dev/tympan/issues/318)).

### Fixed

- Under a kit with arrowheads wider than a route's distance from its boxes, a route no longer turns
  where its own head lies over it ([#305](https://github.com/tympan-dev/tympan/issues/305)).
- A label of very many lines is refused at once: one of 200,000 lines took some twenty seconds to
  be told it does not fit, and takes under one
  ([#353](https://github.com/tympan-dev/tympan/issues/353)).

## [0.2.1]

Sequence diagrams, pictures without a background, ranges inside one another, and a `trunk` that is
checked in full. What it does and does not do is in the [release notes](docs/releases/0.2.1.md).

### Added

- A kit that names a font without its `sha256` is told the digest and offered it as a tried fix
  ([#324](https://github.com/tympan-dev/tympan/issues/324)).
- `tympan guide recipes`: swimlanes, a box that stands out, a heading that keeps its case and an
  animated GIF ([#325](https://github.com/tympan-dev/tympan/issues/325)).
- `tympan render --transparent` leaves the theme's paper out of an SVG or a PNG, for a picture on a
  slide or a page of its own colour. The figure is drawn, checked and coloured for its theme as
  before, and the report's entry for the file says `"paper": "none"` with the `theme_paper` its
  contrast was measured on. A GIF is refused (S019)
  ([#320](https://github.com/tympan-dev/tympan/issues/320)).
- Sequence diagrams are drawn: participants, messages, replies, messages to oneself, activation
  bars, `loop`, `opt` and `alt` frames, notes and gaps are placed, checked and written in every
  output; a GIF draws one message at a time and `--before` compares step by step; `tympan guide
  sequence` teaches it and the showcase has three, one beside D2 and Typst. The report says
  what a sequence holds and a kit spaces it in `[sequence]`, with `bar_width` and `frame_inset`
  ([#40](https://github.com/tympan-dev/tympan/issues/40)).
- Ranges between columns may lie inside one another, up to three, as the likeliest 5 in 10 inside
  a wider 8 in 10: drawn widest first, each a step deeper in one hue. Ranges that cross are still
  refused, now with the row, and W020 tells of one among them that has no name
  ([#284](https://github.com/tympan-dev/tympan/issues/284)).

### Fixed

- A chart takes `[figure] target`, as a diagram does, and is judged against it: W014 or G011 where
  its type is too small there, with a tried `size` that fits where one does
  ([#323](https://github.com/tympan-dev/tympan/issues/323)).

### Fixed

- A `trunk` excuses only what its edges run together from a port they share. Routes that part
  and meet again, or an arrowhead on a trunk mate that does not arrive with it, are now G007,
  also for routes given by `via` ([#278](https://github.com/tympan-dev/tympan/issues/278),
  [#304](https://github.com/tympan-dev/tympan/issues/304)). Some figures with a `trunk` that reported `ok`
  with such a drawing now report G012 (no route) with fixes, or are drawn otherwise.
- Two edges of one trunk, one to a box and one to what holds it, no longer draw their arrowheads
  one behind the other on one line: where a line of a trunk runs into another's head, the two are
  drawn apart, if that draws clean ([#303](https://github.com/tympan-dev/tympan/issues/303)).
- Under a kit whose line height is no whole number of units, two lines of a label could overlap by
  a fraction of a unit: their ink was kept apart before each baseline went to its whole unit, and
  that could bring them together ([#301](https://github.com/tympan-dev/tympan/issues/301)).

## [0.2.0]

Charts that hold more, tables joined row to row, math in labels, trees, and a plan for drawing a figure in
another app. What it does and does not do is in the [release notes](docs/releases/0.2.0.md).

### Added

- The checker's kernel is proved to miss no fault and to report no false one for G001 to G009,
  G013 (lines and points) and A001; `tympan explain` says so
  ([#32](https://github.com/tympan-dev/tympan/issues/32)).
- `tympan check FIGURE --plan` adds to the report how to draw a checked figure in another app, for
  an agent that holds the app's tools: one step for each thing, in drawing order, with its place,
  text, colours and line ends. The plan is `null` unless the report is `ok`; a chart or a table has
  none and is refused by name (X004). Its format, `tympan.plan/v1-draft`, may change until it has been
  tried on real apps. `tympan guide plan` says how to use it, `tympan schema plan` prints its
  schema ([#280](https://github.com/tympan-dev/tympan/issues/280)).
- `kind = "scatter"` draws a point for each value over an `x` in any order, which may be on a log
  scale. `names` says which column names the rows, a mark finds its point by `name`, and `{name}`
  writes it. Points have paper round them, which gives way to deeper tones where many crowd, and
  W009 counts those that others hide. More than 20,000 points are refused (S016)
  ([#231](https://github.com/tympan-dev/tympan/issues/231)).
- A box holds a table: `table`, one string with a row to a line, `id: integer PK`, drawn under a
  head in the box's colour with the names, types and keys (PK, UQ) in columns. `... 12 more
  columns` says openly what is left out. Lines written as in SQL, Mermaid or D2 are refused with
  the line to write, as a tried fix where one is certain (S027). A kit may size them under
  `[table]`
  ([#88](https://github.com/tympan-dev/tympan/issues/88)).
- Lines go from row to row: `member_id: integer -> member.id` in a table marks the row FK and
  draws the line, with the crow's feet that the keys and a `?` after the type say; an `[[edge]]`
  may end at `loan.due`. Tables move within their cells until joined rows stand level, lines
  within a column run beside it, and a row that is not there is S028
  ([#88](https://github.com/tympan-dev/tympan/issues/88)).
- `[sequence]` is read: participants in `lifelines`, one step to a line of `steps`, with the
  bars a reply closes. Its lines are checked (S025, S026), Mermaid's spellings are answered
  with the line to write, and each fix is tried. A sequence is not drawn yet, so it is never
  `ok` ([#40](https://github.com/tympan-dev/tympan/issues/40)).
- A chart with `panels = true` takes bands over x: each is tinted in every plot and named once
  ([#248](https://github.com/tympan-dev/tympan/issues/248)).
- With `by`, one series of long-form data is labelled or coloured by an entry
  `{ value = "...", label = "...", color = "..." }`
  ([#251](https://github.com/tympan-dev/tympan/issues/251)).
- `stack = true` with `kind = "area"` piles several series up to a whole. Each name stands in its
  layer, or at the right where the layer is too thin, which the report tells in
  `named_at_right`. A value that is missing or below zero is refused (S021)
  ([#230](https://github.com/tympan-dev/tympan/issues/230)).
- W019 warns when one series of a stack, of bars or of areas, is in every row the sum of all the
  others: a total, counted twice
  ([#230](https://github.com/tympan-dev/tympan/issues/230)).
- `bands = [{ y = ["low", "high"] }]` draws the range between two columns of the data under the
  lines of a chart, such as a forecast's. The axis holds both columns, a row without both ends is
  a gap, and the name stands inside the range where there is room
  ([#230](https://github.com/tympan-dev/tympan/issues/230)).
- `kind = "area"` fills one series of a chart from its line to zero. Its axis always holds zero,
  a missing value is a gap, and a stated end that leaves zero out is refused (G015); for bars
  and areas the report now offers to put that end at zero
  ([#230](https://github.com/tympan-dev/tympan/issues/230)).
- `by` reads data with one value a row, a series for each value of the column it names.
  `panels = true` gives each series of a line chart its own plot, on shared scales, headed by
  its name and last value, up to 16. A mark's note that leaves it no place is offered to be
  taken out
  ([#229](https://github.com/tympan-dev/tympan/issues/229)).
- A new warning, W018, for a line that crowds words which are not its own: a leg or head nearer
  to the title or a container's heading than the kit's clearance, or as near to an edge's label
  as the label's own line. The message gives the distances and how far to move which way
  ([#261](https://github.com/tympan-dev/tympan/issues/261)).
- `tympan COMMAND --help` and `-h` print what a command does, its options and their defaults,
  one example and the exit statuses; an option a command does not take is refused naming the
  command that has it ([#236](https://github.com/tympan-dev/tympan/issues/236)).
- `tympan explain` says for G001 to G009, G013 and A001 what the measurements of a finding
  are: which is a move that cures it and which only a size
  ([#32](https://github.com/tympan-dev/tympan/issues/32)).
- The report of a PNG, GIF or snapped SVG says how large the type is in the file's pixels, and
  how wide a border and a route are. A width asked for that brings type under 8 pixels (the kit's
  `min_px`) is warned of (W014). `[figure.target]` takes a screen page, `width_px` with `min_px`
  or without, beside the print pair
  ([#191](https://github.com/tympan-dev/tympan/issues/191)).
- A chart reads ` +0000`, ` UTC` and ` GMT` after a time, a `.csv` file with `separator = ";"`
  and `decimal = ","`, and Unix time where x says `time = "unix"` or `"unix-ms"`. Numbers that
  look like Unix time are warned of (W016). Dates with slashes, other zone names and a
  semicolon file read without its key are refused with what to write instead. An `x.unit` is on
  the last x label.
- A chart's x takes timestamps as exports write them: seconds, fractions to a microsecond, and
  `Z` or a fixed offset such as `+02:00` when every row has the same one, shown as written.
  `x = { column, title, unit }` titles the x axis.
- A figure with a chart takes `[[allow]]` (G001, G002, G004, G005 and G013, naming labels and
  lines), and marks, lines and `y` bands take `label_offset`.
- A bar chart that cannot write every value says so (W015), naming them, and a fix that was
  tried lays the bars down or enlarges the chart. Before, they were left out without a word.
- `check --before` compares two versions of a chart: which series and rows came or went, how
  many values changed and the largest change, the axes, marked points and the labels that moved
  ([#128](https://github.com/tympan-dev/tympan/issues/128)).
- Math in labels: with `math = true` in `[figure]`, what stands between `$` in any text of a
  diagram or a chart is set as math from a LaTeX subset (scripts, Greek, operators, fractions,
  roots, sums with limits, growing delimiters, accents) in Noto Sans Math. What cannot be set is
  refused (T002 to T006, K008) with a tried fix where there is one; letters of a word set as
  math (W012) and a forgotten switch (W013) are warnings. `tympan guide math` is the guide to it,
  and a kit names its math font in `[math]`
  ([#95](https://github.com/tympan-dev/tympan/issues/95)).
- Six more box shapes, sized from their words: diamond, pill, oval, circle, person and cloud
  ([#124](https://github.com/tympan-dev/tympan/issues/124)).
- A cloud keeps its proportion: it grows with its words, then grows wider with one more lobe,
  and a label too long for that is refused with a tried fix that breaks it
  ([#124](https://github.com/tympan-dev/tympan/issues/124)).
- Layout sizes a diamond, pill, oval or circle from its words, centres its neighbours in a row
  instead of stretching them to its height, seats a person's body on the middle of its row so
  that its lines run level, and refuses a fixed size that cannot hold the words
  ([#124](https://github.com/tympan-dev/tympan/issues/124)).
- `tympan kit check DIR` reads a kit alone: its faults, the contrast of every colour in every
  theme, and a specimen figure to look at
  ([#178](https://github.com/tympan-dev/tympan/issues/178)). `kits/drafting` passes it: two of
  its lines and one solid tone are darker on cream.
- The figure format is written down in `docs/spec/figure.md`, beside the kit format, with a JSON
  Schema of each in `schema/`; `tympan schema figure` and `tympan schema kit` print them. A test
  holds the schemas to what the readers read. An unknown key of a kit now lists the valid ones
  ([#178](https://github.com/tympan-dev/tympan/issues/178)).
- Pixel snapping is now proved: order survives it, nothing moves by more than half a pixel,
  rectangles that were apart do not come to overlap, and no rule disappears
  ([#33](https://github.com/tympan-dev/tympan/issues/33)).

### Changed

- The heads `cf-one` and `cf-many` have the ring that crow's foot notation gives them, zero or one
  and zero or many. Without it an optional end read as a required one. Both are longer for it, so a
  figure that uses them may grow by a few units
  ([#88](https://github.com/tympan-dev/tympan/issues/88)).
- What a new release owes a figure you have: until 1.0 the format is not frozen, but a figure or
  kit that is `ok` in one release is read in the next with the same meaning, or gets a diagnostic
  that gives the rewrite as a tried fix, listed in the release notes
  ([#100](https://github.com/tympan-dev/tympan/issues/100)).
- A tree draws as a tree with no keys: edges from one box to the boxes of one row (or column)
  on one side of it leave as one stem and part, and a label stands on its branch's drop.
  Labelled edges in different colours stay apart, except from a diamond. A stated `from_port`
  (or lane, waypoints, trunk) takes an edge out. `--geometry` names the `stem` a route shares,
  and `tympan guide trees` is the guide to it
  ([#174](https://github.com/tympan-dev/tympan/issues/174)).
- A chart with much data is drawn faster: looking for a series that lies under others no longer
  takes time that grows with the square of its rows
  ([#241](https://github.com/tympan-dev/tympan/issues/241)).
- Diamonds, and ovals, alone in cells of one column take one height, the lowest of theirs, and
  grow wider instead, by at most a quarter over the widest
  ([#264](https://github.com/tympan-dev/tympan/issues/264)).
- A size the report names is a size the figure accepts: a row or column pinned at what
  `--geometry` gives for it could be refused (G010), because it was judged by the room that
  lines asked for while ways were tried that were then given up
  ([#135](https://github.com/tympan-dev/tympan/issues/135)).
- A figure with many routes is drawn faster: a path search asked again unchanged is answered from
  memory ([#240](https://github.com/tympan-dev/tympan/issues/240)).
- Straight lines that run on through a box stand at one height, the middle of the row that
  most of their ends share, where all the sides allow it: two lines could meet one box a few
  units apart. A straight line that is left off the middle of a box is a new warning, W017,
  which offers the move that brings the boxes into line, tried
  ([#164](https://github.com/tympan-dev/tympan/issues/164)).
- A figure renders faster: the kit's digest is computed without allocating or copying the fonts, and
  the fonts compiled into the binary are no longer hashed a second time to be checked
  ([#211](https://github.com/tympan-dev/tympan/issues/211)).
- The released static binary draws far faster: it takes its memory through `dlmalloc`, written in
  Rust, in place of musl's allocator
  ([#211](https://github.com/tympan-dev/tympan/issues/211)).
- Letters that are spaced apart are no longer joined: a role with tracking above 0 (notes and
  edge labels in the built-in kit) forms no optional ligature, so a label holding `fi`, `ffl` or
  `ft` may grow by a unit or two ([#213](https://github.com/tympan-dev/tympan/issues/213)).
- Lines of different colours that share a stem no longer paint over each other: the shared
  stretch is drawn in the kit's neutral line colour, up to where the lines part
  ([#173](https://github.com/tympan-dev/tympan/issues/173)).
- A port layout places stands at least 8 units from a corner of its box, also where the kit's
  boxes are square. The built-in kit's figures are as before
  ([#202](https://github.com/tympan-dev/tympan/issues/202)).
- A 1 on a value axis keeps its own width where other digits follow it, so that "115" no
  longer reads "1 1 5"; a font with tabular figures sets the axis with its own
  ([#192](https://github.com/tympan-dev/tympan/issues/192)).
- A line that goes round the outside of a figure keeps the margin, and so does a label beside
  it: where either would stand in the margin, the figure moves right and down and the canvas
  grows, with every route as it was ([#196](https://github.com/tympan-dev/tympan/issues/196)).
- Text stands by one rule in diagrams and charts: every baseline is on a whole unit, so the
  SVG shown at its own size or at twice it has sharp baselines; a line is centred in its box
  by its capitals, whatever room the kit's font leaves above and below them; and a title or a
  container's heading set flush left starts with its ink on the edge, in line with what stands
  under it. Text moves by less than a unit and no figure changes size
  ([#188](https://github.com/tympan-dev/tympan/issues/188)).

- Small text is crisp: the top of the lowercase and the top of the capitals stand on pixel
  edges, as baselines do, in a PNG, a GIF and an SVG with `--snap-width` at the size exported,
  and in the plain SVG at the figure's own size. Only heights move, by half a pixel at most;
  widths, places and the size of every box and canvas stay. Formulas, and type whose capitals
  are under four pixels, are drawn as before. The `rect` of a label in `--geometry` is that of
  the fitted letters ([#189](https://github.com/tympan-dev/tympan/issues/189)).

### Fixed

- `--geometry` lists the route of an edge with a `from_head` from the border of the box it leaves,
  and no longer from the base of that head
  ([#309](https://github.com/tympan-dev/tympan/issues/309)).
- In a kit whose lines are thick against their heads, a crow's foot or a hollow triangle stays
  within the space that was checked for it
  ([#88](https://github.com/tympan-dev/tympan/issues/88)).
- Two lines of one label, title or note could overlap by a fraction of a unit where marks
  stacked over a capital stood under a stroke reaching below the line: lines were kept apart by
  the ink the font draws, not as painted with heights fitted to the grid
  ([#287](https://github.com/tympan-dev/tympan/issues/287)).
- A container's symbol no longer touches what the container holds under a kit with little or no
  `heading_gap`: at least 4 units part them
  ([#288](https://github.com/tympan-dev/tympan/issues/288)).
- Edges of one `trunk` no longer put one's head on the port another leaves by, run over one
  another without sharing a port, or meet again after parting: a port is shared only between
  lines that leave by it or lines that arrive, only lines that share one are checked as one, and
  lines that would cross again are drawn apart ([#278](https://github.com/tympan-dev/tympan/issues/278)).
- A chart with a marked point exports at any width from 400 pixels to twice its own: its
  label could stand so near a line, its leader's among them, that rounding to whole pixels
  brought the two together and the export was refused (X002)
  ([#246](https://github.com/tympan-dev/tympan/issues/246)).
- `from_label` and `to_label` are placed where they do not read as another line's: where one of
  the places beside their own line stands farther from every other line and head than from
  their own, it is taken ([#274](https://github.com/tympan-dev/tympan/issues/274)).
- A box of a pointed shape keeps its border inside its box at every proportion: a diamond flatter
  than twice as wide as high drew its left and right points past it. Outline joins are round
  ([#92](https://github.com/tympan-dev/tympan/issues/92)).
- The value beside a series' name says when it is from where the series ends before the chart
  does; before, it read as the latest. The report counts those rows in `missing_at_end`
  ([#252](https://github.com/tympan-dev/tympan/issues/252)).
- A chart's stated `y.from` or `y.to` that the usual ticks miss takes a finer step that holds
  it, where the labels fit; before, the plot ran on past its last label.
- A name in a line chart no longer lies across the edge of a span's tint where another place is
  as good.
- A line refused for want of a place on an outline (G017) says which side, and which edge holds
  it; a diamond, pill, oval, circle or cloud fixed too small at both sizes is offered both at
  once, and the size the message asks for holds the words
  ([#124](https://github.com/tympan-dev/tympan/issues/124),
  [#92](https://github.com/tympan-dev/tympan/issues/92)).
- A chart's `y.unit` is seen on the axis: its topmost label carries it (`18°C`), and a y title
  stands 4 units further above it. Before, a line
  chart showed it only in the labels of marks, levels and bands.
- `check --before` reads the data files and the kit that the earlier figure names beside that
  figure, not beside the new one, and says when both versions read one data file
  ([#128](https://github.com/tympan-dev/tympan/issues/128)).
- Subscripts, superscripts and limits in a label of ordinary weight no longer look bold beside
  their base: they are the plain glyphs shrunk, never thicker on paper than the letters they
  stand on ([#220](https://github.com/tympan-dev/tympan/issues/220)).
- A symbol and its words that came to touch at a snapped width were reported `ok`, most easily
  with a kit of little or no side padding; in a container's heading the symbol's strokes, rounded
  to whole pixels, were not looked at. Such a width is now X002, and a symbol always stands at
  least four units from its words, whatever the padding
  ([#208](https://github.com/tympan-dev/tympan/issues/208)).
- Words, a symbol or a box inside were drawn across the round corner of a box, and reported
  `ok`, where the radius was large beside the padding. A kit whose corner reaches into a box
  style's padding is now refused (K009, naming the least padding, with a tried fix), and so is a
  container whose own `padding` lets something cross, as `padding = 0` does with the built-in
  kit ([#215](https://github.com/tympan-dev/tympan/issues/215)).

## [0.1.0]

The first release: checked diagrams and charts from a TOML file, as SVG, PNG and GIF. What it
does and does not do is in the [release notes](docs/releases/0.1.0.md).

### Added

- A statically linked Linux x86_64 binary that writes the same bytes as an ordinary build, an
  archive with its SHA-256 and licences, and `install.sh`, which checks it before installing and
  needs no root. `tympan --version` names the version and the commit
  ([#183](https://github.com/tympan-dev/tympan/issues/183)).
- A figure drawn in several themes (`--themes`, or Markdown) reports what any of them warns of,
  not only the first: a colour that only the dark theme hides warns with `--themes light,dark`
  ([#175](https://github.com/tympan-dev/tympan/issues/175)).
- A warning, W010, for a series that lies under another along more than half of its length
  ([#159](https://github.com/tympan-dev/tympan/issues/159)).
- Charts take bands over a span of x, `bands = [{ x = [from, to], label = "..." }]`: numbers,
  dates or categories, named once for every span that carries the same label
  ([#158](https://github.com/tympan-dev/tympan/issues/158)).
- `[figure] kit` names a kit directory, within the figure's repository, so that folders can share
  one. A fault of a kit says the file, line and column, names the near key or role, and where the
  change is certain offers a tried fix of `kit.toml` (the fix's edits name their `file`).
  `tympan guide kit` is the guide to your own look, and `kits/drafting` a second kit to read
  ([#39](https://github.com/tympan-dev/tympan/issues/39)).
- `[colors]` in a figure and a kit: colours of your own, by one `#RRGGBB` or `oklch()` value,
  named like the kit's in every `color`. The line is the value itself in each theme, lifted or
  darkened only where the paper would hide it; the report's `colors` states each such move, and
  W011 warns where the drawn colour is no longer the written one. The kit format is written down
  in `docs/spec/kit.md`; kit themes take `line_contrast`
  ([#175](https://github.com/tympan-dev/tympan/issues/175)).
- Bar charts: `kind = "bar"` with grouped, stacked and horizontal bars over categories in the
  order written, values at the bars, stack totals that add up exactly, and names on the bars
  before a key. Bars start at zero (G015). Category names that do not fit are refused with
  `horizontal = true` as a tried fix. Kit colours gain a `solid` tone for bars that hold text.
  The report's chart entry gains `kind` ([#94](https://github.com/tympan-dev/tympan/issues/94)).
- `tympan guide charts`: charts have their own guide, and the main guide stays short enough to
  load whole ([#167](https://github.com/tympan-dev/tympan/issues/167)).
- A crossing of two edges (W001) comes with a tried fix when exchanging two boxes in `areas`, a
  lane or another side parts them and makes nothing worse
  ([#160](https://github.com/tympan-dev/tympan/issues/160)).
- `from_label` and `to_label` on an edge: a short text beside the line next to that end, placed
  clear of the head and checked like any label
  ([#124](https://github.com/tympan-dev/tympan/issues/124)).
- `--geometry` lists each grid's column widths, row heights and gaps as `grids`, so a gap can be
  read and pinned without arithmetic ([#112](https://github.com/tympan-dev/tympan/issues/112)).
- The checker is now proved sound for routes too: when it reports nothing, every edge is one
  unbroken chain from box to box that keeps its distance from other boxes, borders, labels and
  edges, except where an `[[allow]]` names the pair
  ([#32](https://github.com/tympan-dev/tympan/issues/32)).

### Changed

- The lines and points of a chart are judged by the kernel's proved rules (G001, G002, G013),
  at the chart's size and on the snapped grid. A line chart no longer lists G013 as tested only
  ([#91](https://github.com/tympan-dev/tympan/issues/91)).
- Labels are set with the marks a compositor would choose: `'` and `"` become ’ ‘ “ ”, and
  `...` becomes …, in every label, note, title and heading. After a digit they stay as typed,
  hyphens are never changed, and nothing inside a formula is. A figure whose label holds one
  of them may grow by a unit or two, since the marks are wider
  ([#190](https://github.com/tympan-dev/tympan/issues/190)).
- In a PNG or GIF, text lighter than its ground carries the weight of its outline from 14
  pixels of type up, where it is mixed as light. At 9 pixels and under it is drawn as before,
  since its letters would run together, and between the two sizes in proportion. Dark text on
  light is unchanged, and so is every SVG
  ([#187](https://github.com/tympan-dev/tympan/issues/187)).
- A PNG states its pixel density (`pHYs`), so that a program which places images by their
  density shows a `--scale 2` image at the size of the figure, or as wide as `[figure.target]`
  says ([#193](https://github.com/tympan-dev/tympan/issues/193)).
- Charts write every number of four digits or more with its separators, on axes, at values and in
  labels alike ([#94](https://github.com/tympan-dev/tympan/issues/94)).
- Charts write negative numbers with the minus sign (U+2212), not a hyphen
  ([#94](https://github.com/tympan-dev/tympan/issues/94)).
- A label of an edge keeps out of the figure's padding: the canvas grows to the right or below,
  or room is made on the left ([#157](https://github.com/tympan-dev/tympan/issues/157)).
- A line's label and the labels of its ends stand on one side of it where they can.
- A word that is no misspelling but names a thing the kit calls otherwise is told that name, with
  the tried fix: `purple` and `violet` are `iris`, `teal` is `cyan`, `navy` is `blue`, `grey` and
  `gray` are `slate`, `database` and `db` are a `cylinder`. A kit lists its own words under
  `[color_words]`; they are not aliases ([#81](https://github.com/tympan-dev/tympan/issues/81)).
- A labelled upright line between two rows has as much clear line above and below its label as a
  level one has before and after its own
  ([#166](https://github.com/tympan-dev/tympan/issues/166)); gaps the author pins stay.
- Lines meet the middle of a side, not its corner
  ([#155](https://github.com/tympan-dev/tympan/issues/155)): a line made straight keeps further
  from the corners; a box with room in its row moves to stand level with what it is joined to,
  unless it is placed by `offset` or `align`; a line between two boxes that are no longer level
  turns once. Forks and hubs stay evenly between their partners.
- Lines keep to the outlines of shaped boxes: ports are spread along what a side offers, a side
  with one point takes one line and the others go to another side, so far fewer figures with
  shapes are refused as G017 ([#124](https://github.com/tympan-dev/tympan/issues/124)).
- A misspelt colour, style, text role, symbol, theme or shape with exactly one close name is
  offered that name as a tried fix, and a fix is no longer withheld only because it lets a
  stopped run go on and find another fault
  ([#81](https://github.com/tympan-dev/tympan/issues/81)).
- Return lines look as a person would draw them
  ([#111](https://github.com/tympan-dev/tympan/issues/111)): `lane = "below"` (and `above`,
  `left`, `right`) takes the nearest free gap beyond the two ends instead of going round the
  whole grid; with no lane, two boxes in line are joined under or beside what stands between
  them; a searched route prefers fewer bends to a shorter path.
- Which way a searched route takes follows the grid, not measured sizes: a title, a longer label
  or an edge added elsewhere no longer sends a return line to the other side or another gap
  ([#109](https://github.com/tympan-dev/tympan/issues/109),
  [#110](https://github.com/tympan-dev/tympan/issues/110)).
- Ink that only touches no longer passes. A line or arrowhead keeps one unit from every box it
  does not join, from every label and from other edges, and a leg may cross the border of its
  container but not run along it. Two self-loops that were drawn against each other can now be
  G012 ([#76](https://github.com/tympan-dev/tympan/issues/76)).
- A container's room is the inside of its border: a box or label drawn onto the border is G002
  or G005 ([#82](https://github.com/tympan-dev/tympan/issues/82)).
- Iris and blue are a shade further apart, iris darker and more violet, blue lighter, so they can
  be told apart, also with colour blindness. Only colour changes
  ([#86](https://github.com/tympan-dev/tympan/issues/86)).
- Figures with many edges route far faster, and draw the same. A figure whose routes would take
  more than a fixed amount of work to find is refused with S016 within about a second instead of
  running for minutes, and tried fixes are not run again for it
  ([#79](https://github.com/tympan-dev/tympan/issues/79)).

### Fixed

- Float arithmetic in the output path is pure Rust (the `libm` crate), so a statically linked
  build and an ordinary one write the same bytes; a round join of a chart line could differ by
  one level in two pixels before ([#183](https://github.com/tympan-dev/tympan/issues/183)).
- A chart that passed could fail with X002 at some widths, because a label at its edge had no
  room to be rounded to whole pixels
  ([#185](https://github.com/tympan-dev/tympan/issues/185)).
- The two names over the first group of bars could stand so close that they read as one
  ([#185](https://github.com/tympan-dev/tympan/issues/185)).
- A line with waypoints beside a nudged box could be given up and taken back for ever, so that
  `check` answered with tens of thousands of copies of one G012
  ([#145](https://github.com/tympan-dev/tympan/issues/145)).
- A line or edge label going over the top row ran against the title; the grid now moves down so
  that it keeps the title's gap, as a `lane = "above"` does
  ([#123](https://github.com/tympan-dev/tympan/issues/123)).
- A self-loop with no lane whose preferred corner is shut takes another one
  ([#82](https://github.com/tympan-dev/tympan/issues/82)).
- A label nudged into a container that holds neither end of its edge was reported `ok`; it is
  G005 ([#118](https://github.com/tympan-dev/tympan/issues/118)).
- Two loops from a box to itself take corners of their own, and a box whose side holds two ends
  grows to keep them apart; before, many such pairs had no route.
- `offset` on a box could resize a gap, moving boxes it does not name, when the nudge
  straightened or bent an edge ([#115](https://github.com/tympan-dev/tympan/issues/115)).
- A route or an edge label could be drawn over the symbol in a container's heading and the
  report said `ok`. The symbol is now kept clear like a text, and `--geometry` lists it as
  `NAME.symbol` ([#75](https://github.com/tympan-dev/tympan/issues/75)).
- Lines of one label, note or title no longer overlap when marks are stacked on a letter: the
  line moves down as far as its ink needs. Ordinary text is set as before
  ([#77](https://github.com/tympan-dev/tympan/issues/77)).
- Numbers in layout messages show at most two decimals, needs rounded up and the room there is
  rounded down, and values the figure states are shown as written.
- In a PNG or a snapped SVG, two lines of one text no longer run into one another when their
  baselines round towards each other: the lower one goes a pixel further down
  ([#77](https://github.com/tympan-dev/tympan/issues/77)).
- At very small widths an arrowhead could cover a bend of its own line, or a box's symbol reach
  onto its border, and the report said `ok`. Both are X002, which names a width that works
  ([#78](https://github.com/tympan-dev/tympan/issues/78),
  [#104](https://github.com/tympan-dev/tympan/issues/104)).

### Added

- `[figure.target]` is checked: type smaller than `min_pt` at `width_mm` is G011. Before, such a
  figure was refused ([#35](https://github.com/tympan-dev/tympan/issues/35)).
- Warnings for text with little contrast against what is behind it, in either theme (W002), two
  nearly equal spaces in a run of boxes (W003), and an edge that a tried change draws far
  shorter (W004) ([#35](https://github.com/tympan-dev/tympan/issues/35)).
- Warnings, which never block a render: edges that cross (W001), labels too small on a page (W005),
  and a bend that moving one box would remove, with the tried move as a fix (W006)
  ([#35](https://github.com/tympan-dev/tympan/issues/35)).
- Boxes can be a `shape = "cylinder"`, `"document"`, `"hexagon"` or `"queue"`. A line that would
  end where the outline is not is refused (G017)
  ([#92](https://github.com/tympan-dev/tympan/issues/92)).
- Line charts from data: a figure with one `[chart.<id>]` draws up to eight series from a `.csv`
  file beside it or from columns in the figure, over numbers or dates, with gaps kept as gaps and
  values placed exactly. The report counts what was drawn and what the data lacks. New codes:
  S020 to S022 for data, G013 for a label within a unit of a line (tested, not yet proved) and
  G014 for a value outside the stated range, with the wider range offered as a tried fix
  ([#91](https://github.com/tympan-dev/tympan/issues/91)).
- Charts take reference lines, bands and marked points whose labels place themselves, `y.unit`
  and `end_label`. Names at line ends are centred on the ends they name, and a series that stops
  early is named beside its last point; a leader over another point or leader is G016. Series
  take eight hues in the vocabulary's order.
- Ordinary charts are no longer refused for want of room: a line's or band's name with no clear
  place along it stands at the right with the series' names, a marked point's name is sought on
  every side and then anywhere with a leader, and the axis takes a step more above a point at the
  top. A size is offered only when it was tried and works.
- A marked point's name prefers a place whose leader crosses no line of data and lies along no
  gridline, that is nearer its own point than another, and that no band's edge runs through. A
  chart with long numbers separates four-digit ones too.
- Chart data may be a `.json` file: an object of arrays or an array of objects, `null` for a gap.
- W008: two series given colours that look alike. W009: neighbouring data points that share a
  column of pixels at the width drawn.
- W007: two reference lines, or a line and a band's edge, too close to tell apart.
- `y = { scale = "log" }` gives a chart a logarithmic value axis, between round numbers.
- `md render`, `md check` and `render --themes` read a chart's data files, inside the Markdown
  file's repository only, and an embedded image is stale when its data changes.
- Lines can be `style = "dashed"`, `"dotted"` or `"thick"`; `from_head` and `to_head` choose an
  arrowhead at either end, or `"none"`: `triangle`, `open`, `hollow-triangle`, `diamond`,
  `hollow-diamond`, `circle`, `hollow-circle`, `cross`, `cf-one`, `cf-many`, `cf-one-required`,
  `cf-many-required`. A kit edge style takes `dash = [on, off]`
  ([#86](https://github.com/tympan-dev/tympan/issues/86)).
- Four more hues in the built-in kit: `red`, `green`, `pink` and `cyan`, in both themes, eight in
  all beside slate. The four older ones are unchanged, and figures draw the same pixels; the
  kit's digest changes, so `md check` asks for committed images to be rendered again
  ([#86](https://github.com/tympan-dev/tympan/issues/86)).
- [A guide for agents](docs/guide.md): how to write a figure, choose an arrangement, refine it
  without disturbing the rest and read a report. `tympan guide` prints it
  ([#85](https://github.com/tympan-dev/tympan/issues/85)).
- `tympan check FIGURE --before OLD`: the report's `changes` says what differs from an earlier
  source of the figure (`-` reads it from standard input): the values that changed, what moved,
  one entry per displacement, what changed size, came or went, and which routes now run another
  way or cross something else. It never changes the verdict. An earlier version that cannot be
  used is S023 ([#44](https://github.com/tympan-dev/tympan/issues/44)).
- The checker is proved sound for boxes and labels: when it reports nothing, every box and label
  is placed as the rules say, except where an `[[allow]]` names the pair. A scene now holds at
  most 65,536 exceptions, one for each violation an `[[allow]]` covers; past that nothing is
  excused and the figure fails ([#23](https://github.com/tympan-dev/tympan/issues/23)).
- A failing report now offers **fixes that were tried**: each is the bytes of the source to
  replace, and was run through the whole pipeline before being listed. Errors that follow from
  one override carry `cause`, the index of the one to fix. Messages show at most two decimals.
  A file that cannot be read or written is S018 and bad usage S019, no longer I001
  ([#34](https://github.com/tympan-dev/tympan/issues/34)).
- `tympan render -o FILE.gif`: the whole figure first, then each edge traced in the order the
  source states them, the others faded. Takes `--width` and `--scale` like PNG. The report does
  not yet list a GIF under `artifacts`
  ([#41](https://github.com/tympan-dev/tympan/issues/41)).
- `tympan render -o FILE.png`, with `--width` and `--scale`: the drawing is snapped to whole
  device pixels for exactly that size, so borders and lines are solid at any width, and the
  snapped figure is checked again. `--snap-width` writes an SVG snapped for one width. A size
  over 16,384 pixels a side or 64 million in all is X001; a size at which snapping would break
  the figure is X002, with a width that works. PNG bytes are promised on Linux x86_64 only
  ([#25](https://github.com/tympan-dev/tympan/issues/25)).
- Figures in Markdown: `<!-- tympan: figure.toml -->` names a figure, `tympan md render` writes
  its light and dark SVG and the `<picture>` markup, and `tympan md check` exits 1 when either is
  missing or out of date, by a content digest in each image. `format=png width=PX` in the
  comment embeds PNGs instead. `render --themes light,dark` writes the same pair without
  Markdown. New codes: X003 (out of date), M001 (bad marker), M002 (bad
  figure path), M003 (would overwrite); the report is `tympan.md-report/v1`
  ([#37](https://github.com/tympan-dev/tympan/issues/37)).
- A `dark` theme in the built-in kit, with the light theme's hues on a deep blue paper, and the
  symbols `store`, `queue`, `service`, `document` and `screen`, drawn in the colours of their box.
  Kits declare symbols in `[symbol.<name>]` with bounds and four ports; the files are a safe
  subset of SVG, and anything else, or ink outside the bounds, is K007
  ([#27](https://github.com/tympan-dev/tympan/issues/27)).
- Edges are drawn: straight, round one elbow, or in a Z through the gap between neighbouring
  columns or rows, with an arrowhead, `from_port` and `to_port`, and gaps and boxes that grow to
  hold them. An edge with no clear way is G012 and nothing is drawn.
  ([#19](https://github.com/tympan-dev/tympan/issues/19)).
- Feedback edges and skips: `lane` outside the grid or through an inner gap (`row:2`,
  `column:3`), self-loops, `trunk`, and routes that find their way round a box in between when no
  simpler shape serves. A Z too shallow for its bends is straightened or made a plain step
  ([#21](https://github.com/tympan-dev/tympan/issues/21)).
- The ten gallery figures written for Tympan, in `gallery/tympan`.
- Every override of boxes, tracks and edges is applied: `align`, `offset` and `via` join the
  rest. An override moves only what it names, is checked like anything else, and a failure names
  it and says by how much it is off; a fixed gap too small for its line or label, or a fixed
  container size that would eat its `padding`, is G010. One fixture that passes and one that is
  refused for each are in `examples/overrides`
  ([#26](https://github.com/tympan-dev/tympan/issues/26)).
- Boxes in one row are equally tall, a box over an odd number of rows is centred on the middle
  one, a self-loop leaves a straight line in the middle of its side, and a routed line keeps the
  kit's clearance from a heading where its box has room
  ([#29](https://github.com/tympan-dev/tympan/issues/29)).
- Edge labels are placed beside their own lines, clear of every line, box and label, with
  `label_at`, `label_offset` and `text`; gaps, ports and boxes grow to fit them, and the canvas
  widens for one beside a line at its edge. A label with no clear place is drawn where it belongs
  and `check` says what it meets ([#20](https://github.com/tympan-dev/tympan/issues/20)).
- Beside a symbol, the label and note of a box are flush left and the group stays centred.
- The routes in `--geometry` end on the box border, where the edge arrives, not at the base of
  the arrowhead.
- Outer boxes line up with a tall box or container that spans their rows, and the top margin of a
  figure ends at the top of its title's capitals.
- `tympan check` prints the JSON report of a figure and `tympan render -o FILE.svg` draws it,
  with `--theme`, `--kit`, `--format text`, `--geometry` and `--deny-warnings`; `tympan explain`
  prints a catalogue entry. Exit status is 0, 1 or 2, every failure is a report, and a failed
  run writes nothing. `[figure.target]` is refused for now. An
  `[[allow]]` about an edge covers every leg and bend of it
  ([#17](https://github.com/tympan-dev/tympan/issues/17)).
- The figure format is read: `tympan-source` turns TOML into the figure model, or into the
  source diagnostics S001 to S017, all found in one run
  ([#10](https://github.com/tympan-dev/tympan/issues/10)).
- The `tympan.report/v1` JSON encoding, its schema (`schema/report-v1.json`), the catalogue of
  diagnostic codes (`diagnostics.toml`) and the messages for the geometry findings G001 to G009
  and A001 ([#14](https://github.com/tympan-dev/tympan/issues/14)).
