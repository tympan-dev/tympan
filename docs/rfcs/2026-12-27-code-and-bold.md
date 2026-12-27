---
rfc: "2026-12-27-code-and-bold"
title: "Code, bold and italic in labels"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/87
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Code, bold and italic in labels

## Summary and motivation

Agents writing software and architecture figures constantly mix prose with identifiers, paths, flags
and emphasis: `` `POST /orders` ``, `` `tympan check` ``, `**primary**`. Today a line without math
is one `Run` in a single font cut (`crates/tympan-text/src/lib.rs`, **read**), so inline code and
bold cannot be set (`#87`; `docs/spec/decisions.md` ranked emphasis and code ahead of math,
**read**). Yet the multi-run line contract built for math—`Line { parts: Vec<Part>, .. }` in
`crates/tympan-model/src/text.rs` (**read**)—already places, fits, snaps and audits multiple
`Part::Run`s on one shared baseline.

**Decision.** Every label, note, heading, edge label, sequence step, timeline item and chart label
recognises inline `` `code` ``, `**bold**` and `*italic*` (the last where the kit has an italic face)
without a figure switch. The built-in kit bundles one subsetted monospace font (`[font.mono]`),
which ER `table` column types (`crates/tympan-layout/src/table.rs`, **read**) also take.

Outside this decision: Greek, Cyrillic and symbol fallback fonts (the companion font issue of item
9), lists, links (`#36`, dropped), and inline colour. An issue alone is not enough because inline
markup changes how label strings are read, adds `[font.mono]` and optional role keys to kits, and
embeds a new font under `NOTICE.md` (`AGENTS.md` Hard Rule 11).

## Observable behaviour

```toml
[figure]
title = "Validating an order"
areas = "api worker db"

[box.api]
label = "Order API"
note = "accepts `POST /v1/orders`"
color = "blue"

[box.worker]
label = "**Primary** worker"
note = "retries on `503`"

[box.db]
label = "orders"
table = '''
id: uuid PK
payload: jsonb
'''

[[edge]]
from = "api"
to = "worker"
label = "`OrderCreated`"
[[edge]]
from = "worker"
to = "db"
to_label = "0..*"
```

- **Code spans (`` `...` ``).** Text between paired single backticks on one line is shaped in the
  kit's `mono` face, at `15/16` of the surrounding style's `size` (so its x-height matches DM Sans),
  with smart quotes (`marks.rs`), `uppercase` (`[text.group]`), `**`, `*` and `$` disabled inside
  it. An unpaired `` ` `` on a line is refused with a new T code (exit 2) and a tried fix writing
  `` \` ``. No committed `.toml` figure in `examples/` or `gallery/` holds a backtick (**read**).
- **Bold (`**...**`).** Paired `**` within one text (the marks are read from the whole text before
  lines are made; a break the author wrote ends a span, a break made by wrapping does not, and the
  span goes on in the next line; the same holds for `*italic*`)—where the opening `**` is followed
  by non-space and
  the closing `**` is preceded by non-space—raises variable-font `weight` (`400` or `500` to `700`;
  `600` to `750`; `700` to `800`). A weight is clamped to the face's axis. `kit check` refuses a kit
  in which bold differs from a role's own weight by under 100; the built-in title is set at 600 so
  that its bold is 700.
- **Italic (`*...*`, where the kit has an italic face).** `DMSans-Variable.ttf` has `opsz` and
  `wght` axes only and no italic cut (`docs/studies/typography-review.md`, **read**), so
  the built-in kit takes on DM Sans's own italic, a second file, as a Latin subset. Where a
  `[text.<role>]` names an `italic` `FontId`, flanking `*words*` (non-space inside both `*`) shapes
  in that face. In the built-in kit the roles set in DM Sans name it; `title` and `group`, set in
  Space Grotesk, do not. Where a role names none, `*words*` is refused with a new T code that
  suggests `**words**`. A character the mono or italic face lacks is looked for in the role's
  fallbacks, as the fonts issue defines, and is T001 where none has it. Non-flanking or unpaired
  `*`—such as `"0..*"` and `"1..*"` in
  `gallery/showcase/seedbank.toml` (**read**), or `"2 * 3"`—is **always literal `*`**.
- **Escapes and tables.** `` \` `` and `\*` outside code and math draw literal `` ` `` and `*`.
  Inside `$...$` (when `math = true`) and inside `table = '''...'''` row definitions, backticks and
  asterisks keep their existing meanings. Table column types (`uuid`, `jsonb`) default their kit
  style `table.type_text` to `font = "mono"`.

## Proof obligations

**No kernel change and no new theorem.** Each span on a line becomes a `Part::Run` in `Line::parts`
at `Point { x, y: 0 }`, its `Run::ink` fitted through `tympan_kernel::fit` (`T8`) by its own cut's
`Heights` (`crates/tympan-model/src/text.rs`, **read**). `Line::ink` and `Line::unfitted` remain
the outward-rounded union over all `Part`s, checked by `G001` to `G008` and pixel-audited at 4x by
`tests/audit/tests/pixels.rs`.

## Design and boundaries

- `tympan-model`: `TextStyle` (`kit.rs`) gains `pub mono: Option<FontId>` and
  `pub italic: Option<FontId>`; `TextError` (`text.rs`) gains variants for an unpaired backtick and
  italic without an italic face.
- `tympan-kit`: bundles a subsetted OFL monospace TrueType font (JetBrains Mono or DM Mono Latin +
  box/punctuation subset, ~45 KB) as `[font.mono]` in `kits/tympan/`, records its SHA-256, licence
  file and `NOTICE.md` entry, and wires `table.type_text` to `mono`.
- `tympan-text`: new `markup.rs` beside `math/label.rs` splits a line outside `$...$` into plain,
  `Code`, `Bold` and `Italic` spans, shapes each run with `Fonts::run`, and joins advances and ink
  boxes into one `Line`.
- `tympan-engine`: reports the new T codes before layout (beside `math::check` in `pipeline.rs`),
  with `\` escaping or `**` rewrite as tried fixes.

## Compatibility and reversibility

Every existing `.toml` figure in `examples/` and `gallery/`—including `seedbank.toml`'s `"0..*"`
cardinalities—parses and draws byte-identically, except `table` boxes whose type column switches to
`mono` (P18). This is a stated exception to P18, recorded in `decisions.md`: a label that holds
paired backticks, paired `**` or paired `*` is read anew. The release notes say so and give `\` as
the way to keep the old picture. Removing the feature later affects only labels using `` ` `` or
`**`.

## Alternatives

- **Require `markup = true` on `[figure]`, as `math = true` does.** Lost: agents reach for
  `` `code` `` and `**bold**` by habit on their first draft; with flanking rules, zero existing
  labels clash, whereas `$` clashed with currency (`$5 and $10`).
- **Synthesise oblique in the exporters for `*italic*`.** Lost: shearing glyph paths in `svg.rs` and
  `png.rs` moves horizontal ink outside `tympan-text`'s shaped `Run::ink` unless a parallel sheared
  measurer is maintained. A real Latin italic subset (about 45 KB) is bundled, and `*words*` is refused
  cleanly when the kit has none.

## Evidence and rollout

1. **Monospace font and kit keys** (`tympan-model`, `tympan-kit`, `NOTICE.md`, `licenses/`):
   `[font.mono]`, `mono` and `italic` on `TextStyle`, `table.type_text` in mono, and `kit check`.
2. **Inline parser, shaper and diagnostics** (`tympan-text`, `tympan-engine`, `docs/guide.md`):
   `markup.rs`, `breaks::spaces` keeping `` `...` `` unbroken, T-code refusals with tried fixes,
   fixtures for `` `code` ``, `**bold**`, `*italic*` (with a test kit), `"0..*"`, and `$...$` beside
   `` `code` ``, audited in light and dark.

**Order.** With "Words wrap", in either order; the rule above on spans across made breaks holds
between them.

**Finish line:** Fixtures for each run kind (`plain`, `` `code` ``, `**bold**`, `*italic*`, and
table types in `mono`) pass `check` and `tests/audit/tests/pixels.rs`.

## Unresolved questions

None. The face for code is chosen in the first pull request, by its x-height and stem beside DM Sans
on a specimen that includes the dark SVG.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: The owner agreed to ship DM Sans's italic in the built-in kit, so that `*emphasis*` works,
  and to a face for code that matches DM Sans in x-height and weight.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
- 2026-12-27: Coordinated font selection with #393's unified typeface family (Inter / IBM Plex
  Sans + matching mono and native italic) and #409's fallback-list contract, with owner approval
  (`gemini-neon`).
