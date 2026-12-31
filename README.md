<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/tympan-logo-dark.svg">
    <img src="assets/tympan-logo.svg" alt="Tympan" height="44">
  </picture>
</p>

**A diagram typesetter for agents.** You state the arrangement in a small TOML file: boxes on a
grid, edges between them. Tympan measures the text, sizes the tracks, routes the edges, places
the labels, **checks the finished geometry** and draws SVG and PNG. Its JSON report tells you
where things overlap, what is cut off and which labels need more room. For a PNG, `render`
checks again at the size you ask for. A passing figure can still have a line that goes the long
way round or a tree that looks off centre. **Look at the picture once before you publish.**

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="gallery/showcase/renders/observatory.dark.svg">
    <img src="gallery/showcase/renders/observatory.light.svg" alt="A night at the observatory: astronomers send targets to a queue on the night desk; a scheduler, told by the weather mast what the sky allows, points the telescope; the camera's frames are stored, calibrated and measured into a star catalogue the astronomers read, and a clouded frame goes back for another try.">
  </picture>
</p>

<sub>Drawn by Tympan from <a href="gallery/showcase/observatory.toml">gallery/showcase/observatory.toml</a>.</sub>

**An agent writing figures should start with [the guide](docs/guide.md)**, one page that the
binary also prints: `tympan guide`. Charts have their own: `tympan guide charts`.

## Install

Linux x86_64 (WSL2 included): one static binary, no root. This installs the newest
[release](https://github.com/tympan-dev/tympan/releases) to `~/.local/bin/tympan`, after checking
its SHA-256:

```sh
curl -fsSL https://tympan.dev/install.sh | sh
```

For a stated version add `-s -- --version 0.12.2` after `sh`; to remove Tympan, delete the file.
While the releases page is empty, or to build it yourself (Rust 1.98.0):
`cargo build --release -p tympan`, which leaves `target/release/tympan`.

## Companion: Frisket

Need checked prose documents, 2-column academic papers, or Swiss 16:9 slide decks with native
in-process vector Tympan figures, pure-Rust `.pptx`, HTML Diff-Hunk Workbench, and comment-safe
Google Docs / Slides sync? See **[Frisket](https://github.com/tympan-dev/frisket)**,
Tympan's companion document and slide-deck typesetter sharing the same exact integer unit law and
APCA-checked typography kits.

## Status

**Diagrams, sequences, timelines, charts, `tympan arrange`, and `tympan mcp` ship end to end.**
What version 0.12.2 does and does not do is in its [notes](docs/releases/0.12.2.md). `tympan render figure.toml -o
figure.svg` lays out a grid of boxes and containers with the built-in kit's fonts, routes the
edges through the gaps (or via certified Bézier curves and direct rays), places their labels,
checks the finished geometry and writes an SVG; `tympan arrange figure.toml` automatically finds
and verifies clean `areas` from pure boxes, `holds`, and edges; `tympan mcp` exposes the full
pipeline as a stateless JSON-RPC 2.0 stdio MCP server; and `tympan check figure.toml` checks the
pixel grid too, at `target.width_px` or 830 by default, and prints only the JSON report. Give
`check` and `render` the same `--width` and `--scale` to check a particular PNG size. A narrower
figure stays at its own width unless you add `--upscale` to both commands. Both check the
geometry and contrast in every theme of the kit; `--theme` chooses which is drawn and reported
first. `-o figure.gif` traces the edges in turn. Where the layout is not what you want, you can
place it by hand: track sizes and gaps, box sizes, alignment and offsets, ports, lanes, waypoints
and label nudges, each still checked. With `[figure.target]` the type size at a placed width is
checked. A failing report offers fixes it has tried, as bytes of the source to replace, and says
which errors follow from which.
The checker is proved sound in Lean 4 (**66 claims proved, 264 mutants killed, 0 panics, 0 unsafe**,
backed by **5 Alloy 6** and **4 TLA+** bounded specs) across boxes, labels, orthogonal routes,
certified Bézier curves, nine-slice adaptive scallop envelopes, and the lines of charts: when it
reports nothing, the geometry it was given breaks none of their rules, apart from what an
`[[allow]]` names. Line, bar, area, scatter, heatmap, calendar, and waffle charts are drawn from
data written in the figure or in a file (`tympan guide charts`). A plan with dates is a timeline:
bars and milestones in lanes, with arrows for what waits for what (`tympan guide timelines`).
Colours of your own go in `[colors]`, reusable shape libraries load via hermetic `imports`, and
several figures can share a look of their own, a kit (`tympan guide kit`). With `math = true` a
label may hold formulas (`tympan guide math`). Sequence diagrams are written one message to a
line, with replies, loops, alternatives and notes; activation bars follow from the replies
(`tympan guide sequence`). For full PDF documents and 16:9 slide decks with native embedded
Tympan figures, use companion **[Frisket](https://github.com/tympan-dev/frisket)**.
The order of work is in the [roadmap](https://github.com/tympan-dev/tympan/issues/103), and
where Tympan stands beside D2 and Typst in [coverage](docs/spec/coverage.md). Website:
<https://tympan.dev>.

```console
$ cargo run -p tympan -- render examples/boxes.toml -o boxes.svg
$ cargo run -p tympan -- render examples/boxes.toml -o boxes.png --width 830
$ cargo run -p tympan -- check examples/boxes.toml --format text
examples/boxes.toml: ok, 0 error(s), 0 warning(s), canvas 670 x 309
contrast, light: text on a fill 5.34 to 1 at the least ('swaps.note'; needs 4.5), text on the paper 16.48 to 1 ('figure.title'; needs 3)
$ cargo run -p tympan -- explain G004
```

<p><img src="crates/tympan/tests/golden/boxes.svg" alt="A seed library through the year, drawn by Tympan: four boxes in two rows beside a seed vault that holds two shelves."></p>

After an edit, ask what it did. `--before` takes the earlier source, from a file or, for the
version git has, from standard input:

```console
$ git show HEAD:figure.toml | tympan check figure.toml --before - --format text
figure.toml: ok, 0 error(s), 0 warning(s), canvas 889 x 185

changes against -:
  source: edge[0].label "ticket" -> "paper ticket, numbered"
  canvas: 769 x 185 -> 889 x 185
  what the edit names:
    resized signin>queue.label: 37.49 x 10.6 -> 156.84 x 13.51, its corner 0.39 right
    same path, new lengths: signin>queue
  what followed:
    moved 120 right: queue>bench, bench>test, test>home, test>queue, queue, bench, test, home
  unmoved: 2 other(s)
```

Exit status is 0 when the figure passed, 1 when it has findings and 2 when the input could not
be used. A run that fails writes no file and leaves an existing one untouched.

## In Markdown

Keep the figure's source beside the page and name it in a comment:

```markdown
<!-- tympan: figures/orders.toml -->
```

`tympan md render README.md` draws it in light and dark and writes a `<picture>` after the
comment, with the figure's `alt` (`format=png width=830` in the comment gives PNGs up to 830
pixels wide; add `upscale=true` to fill that width, and `scale=1,1.5,2` for sharp images on
denser screens, named in `srcset`). `tympan md check README.md` exits 1 when an image or that
markup is missing or older than its source, kit or Tympan, and names the command that repairs
it. For a pre-commit hook or CI: `tympan md check $(git ls-files '*.md')`. A working page is in
[examples/markdown](examples/markdown/README.md).

## What it is for

D2, Typst and Mermaid draw whatever they are given: an edge can collapse under its label or a
label can overrun its box, and the tool reports success. Tympan is built around a small checker
that judges the finished figure. A report says `ok` only when nothing overlaps that the author
did not allow, nothing leaves the canvas, and every label is inside its room.

- **Not an automatic layout engine.** The author places things; Tympan does the measuring,
  routing and checking.
- **Typography and colour live in a kit**: fonts, sizes, weights, tracking, colour roles, box and
  edge styles, symbols, light and dark.
- **Pixel snapping per export size**, so rules are crisp at the size a document actually uses.
- **Diagnostics for agents**: stable codes, exact measurements, source locations, and fixes that
  were tried before being offered.

## Design

| Read | For |
|---|---|
| [Architecture](docs/rfcs/2026-12-23-architecture.md) | Crates, tiers, the pipeline, and what is proved, tested and trusted |
| [Kernel and checker](docs/rfcs/2026-12-23-kernel-and-checker.md) | Integer geometry, the rules, the theorems |
| [Source and kit](docs/rfcs/2026-12-23-source-and-kit.md) | The TOML format and the kit format |
| [Diagnostics and CLI](docs/rfcs/2026-12-23-diagnostics-and-cli.md) | The JSON report, codes, exit statuses |
| [Export and snapping](docs/rfcs/2026-12-23-export-and-snapping.md) | SVG, PNG, snapping, Markdown |
| [Foundation](docs/foundation/README.md) | What a figure, a page and a slide are made of, and what complete means; explained in the [wiki](https://github.com/tympan-dev/tympan/wiki). Accepted, not built yet |
| [Decision log](docs/spec/decisions.md) | The short list, and who decided what |
| [Kernel statement of record](docs/spec/kernel.md) | What is proved, tested and trusted today |
| [Coverage](docs/spec/coverage.md) | Where Tympan stands beside D2 and Typst |
| [Prior work](docs/prior/plate.md) | The prototype and what its review found |

## Crates

```text
tympan (edge) ─▶ tympan-engine ─▶ tympan-source ─┐
                               ├▶ tympan-kit ────┤
                               ├▶ tympan-text ───┼─▶ tympan-model ─▶ tympan-kernel
                               ├▶ tympan-layout ─┤                       ▲
                               └▶ tympan-export ─┘   (layout, export) ───┘
```

The kernel is integer-only, `no_std`, dependency-free Rust, written to be proved in Lean 4
through Charon and Aeneas. The stage crates depend on the model and never on each other.

## Build

Linux x86_64, Rust 1.98.0.

```console
$ scripts/gate          # dependency policy, fmt, clippy, tests, tauten 2.0 check & audit, process files
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Licence: [MIT](LICENSE).
