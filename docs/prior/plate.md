# Plate: the prototype and what its review found

Tympan started as a one-week prototype called Plate and an independent review of it. Both were
temporary; this file keeps what is worth keeping. `docs/prior/plate/` holds three of the
prototype's source files for reference (`marks.rs`, the five hand-drawn symbols; `typeface.rs`,
shaping and outlining in one pass; `layout.rs`, the rank layout and its checks). They are not
built and nothing depends on them.

## What the prototype was

About a thousand lines of Rust: a TOML figure with nodes, edges and author-chosen ranks; text
shaped with rustybuzz; five symbols; SVG with outlined text; PNG through resvg; a JSON report
with diagnostic codes and exit statuses 0, 1 and 2.

## What the review established

Checked by running it, unless marked otherwise.

- **The gap is real.** With the same symbols and fonts and matched type sizes, D2 0.12 collapsed
  an edge to two dots under its label, and `d2 validate --json` reported the figure valid with
  no warnings. None of D2, Typst with Fletcher, Mermaid or hand-written SVG measures the
  finished geometry and refuses a bad figure.
- **Most of the look is the kit.** The same figure was reproduced almost exactly in 60 lines of
  hand SVG, to about 90% in Typst and about 85% in D2, by reusing the symbols, typefaces and
  palette. The reviewer's estimate: roughly 70% of the look is the kit and 30% is connector and
  label craft (labels above the line with reserved room, rounded elbows, a symmetric fork,
  a shaped arrowhead). That 30% is what the other tools do not let an author control.
- **The layout engine proved nothing.** It was a table of constants tuned for one figure. Of 600
  random graphs inside its own stated limits it rejected 399, mostly because every gap had one
  routing channel. Cycles, back edges, skip edges and self-loops were refused outright.
- **It was robust and conservative.** 3,000 mutated inputs produced no panic, and in 600 random
  graphs no report said `ok` for a figure an independent overlap detector faulted. Output was
  byte-identical across two Linux hosts and across debug and release builds.
- **Pixel alignment was accidental.** A 4-unit rule was four solid pixels at 1x and smeared at
  0.5x, 1.25x and at 600 pixels wide, the sizes a document actually uses.
- **Markdown hosts draw only what they build in.** A new fenced language is never rendered and
  inline SVG is stripped, so the workable route is a committed image beside its source with a
  staleness check. SVG with outlined text or embedded font subsets renders under GitHub's
  content policy for images; external fonts and images do not load.
- **rustybuzz is archived.** HarfRust is its successor. resvg and toml had moved several
  versions on.

## What Tympan keeps

- The check loop: one command, a JSON report, stable codes, exit statuses, and a failed run that
  leaves the target untouched.
- One shaped glyph run drives both measurement and export.
- Checking the placed print size against a declared minimum type size.
- Self-contained, deterministic output: no system fonts, browser or network.
- Labels above the line with reserved room; tints derived from one palette; rounded elbows.
- Strict input validation.

## What Tympan changes, and where

| Finding | Answer |
|---|---|
| Layout by constants; two thirds of graphs rejected | The author states a grid; tracks fit content; gaps hold as many route tracks as needed ([source RFC](../rfcs/2026-12-23-source-and-kit.md)) |
| Float geometry | Integer kernel at 1/1024 unit ([kernel RFC](../rfcs/2026-12-23-kernel-and-checker.md)) |
| No pixel snapping | Snapping per export size ([export RFC](../rfcs/2026-12-23-export-and-snapping.md)) |
| A fix hint that was wrong for the case it fired on | Fixes are tried before they are offered ([diagnostics RFC](../rfcs/2026-12-23-diagnostics-and-cli.md)) |
| Symbols compiled into Rust with fixed ports; arrow gaps of 13, 17 and 33 units depending on the symbol | Symbols are kit data with declared bounds and ports; a designed plain box is first class |
| Arrowheads that do not scale with stroke | Edge styles in the kit scale the head with the stroke |
| Global SVG ids that collide when two figures share a page | Ids are prefixed per figure |
| One `<path>` per glyph occurrence (58 KB for six nodes) | Glyphs are defined once and reused |
| Type sizes capped; three faces | Typography lives in the kit, uncapped |
| Movement check covered node centres only | Deferred: a `--before` comparison is in `Later` |
| No GIF, Markdown or dark-mode design | Markdown and theme pairs in 0.2.0; GIF in 0.3.0 |

Defects that the new design makes moot (the single routing channel, detached portrait labels,
the type-size cap) are not carried as issues.
