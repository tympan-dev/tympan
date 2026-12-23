<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/tympan-logo-dark.svg">
    <img src="assets/tympan-logo.svg" alt="Tympan" height="44">
  </picture>
</p>

**A diagram typesetter for agents.** You state the arrangement in a small TOML file: boxes on a
grid, edges between them. Tympan measures the text, sizes the tracks, routes the edges, places
the labels, **checks the finished geometry** and draws SVG and PNG. It reports in JSON, so an
agent that cannot see the figure still knows exactly what does not fit.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/studies/readings.dark.svg">
    <img src="docs/studies/readings.light.svg" alt="A design study: weather stations send readings through ingest and validation to an archive that feeds four forecast views; rejected readings wait in quarantine and can be replayed.">
  </picture>
</p>

<sub>A design study of the kit and placement rules, drawn by a stand-in script, not by Tympan
(source: <a href="docs/studies/readings.toml">docs/studies/readings.toml</a>).</sub>

## Status

**Nothing here draws a figure yet.** This repository holds the accepted design, a Cargo
workspace of crate skeletons, a gate that passes, and the plan. `tympan --version` is the only
thing the binary does. Follow the [0.1.0 milestone](https://github.com/tympan-dev/tympan/milestone/1)
for the first real renders. Website: <https://tympan-dev.github.io>.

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
| [Decision log](docs/spec/decisions.md) | The short list, and who decided what |
| [Kernel statement of record](docs/spec/kernel.md) | What is proved today (nothing yet) |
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
$ scripts/gate          # dependency policy, fmt, clippy, tests, cargo tauten check, process files
$ cargo run -p tympan -- --version
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Licence: [MIT](LICENSE).
