---
rfc: "2026-12-23-diagnostics-and-cli"
title: "Diagnostics, the JSON report and the command line"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: https://github.com/tympan-dev/tympan/issues/4
milestone: "0.1.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Diagnostics, the JSON report and the command line

## Summary and motivation

The author of a Tympan figure is usually an agent that cannot look at the result. The report is
how it sees. So the report is JSON first, every problem has a stable code, the exact measurement,
the place in the source that caused it, and where possible a fix that Tympan has already tried
and found to work.

## Observable behaviour

### Commands

```console
$ tympan check FIGURE [--kit DIR] [--theme NAME] [--width PX]...   # report only
$ tympan render FIGURE -o OUT.svg|OUT.png [--width PX] [--scale N] [--theme NAME] [--selectable-text]
$ tympan explain CODE                                             # the catalogue entry for a code
$ tympan md check|render FILE.md... [--format json|text]          # Markdown embedding (0.2.0)
```

- The report is written to stdout as one JSON object. `--format text` prints a human rendering
  of the same data. Nothing else is written to stdout. `md` prints `tympan.md-report/v1`, which
  holds a `tympan.report/v1` for each figure ([export RFC, "Markdown"](2026-12-23-export-and-snapping.md#markdown-020)).
- **Exit status**: `0` the figure passed (warnings allowed unless `--deny-warnings`); `1` a scene
  was computed and has findings; `2` the input could not be used (unreadable file, invalid TOML,
  unknown key, missing glyph, bad arguments).
- **A failed run writes nothing.** Artifacts are written to a temporary file and renamed only
  after the report is `ok`. An existing output is left untouched on failure.
- No network, no system fonts, no environment-dependent behaviour.

### The report, `tympan.report/v1`

```json
{
  "schema": "tympan.report/v1",
  "tympan": "0.1.0",
  "ok": false,
  "figure": "readings.toml",
  "kit": { "name": "tympan", "theme": "light", "digest": "sha256:..." },
  "canvas": { "width": 1184, "height": 412 },
  "counts": { "error": 1, "warning": 0 },
  "diagnostics": [
    {
      "code": "G004",
      "slug": "label-overflow",
      "severity": "error",
      "message": "The label of edge[3] is 41.5 units wider than the gap it sits in.",
      "subjects": [
        { "id": "edge[3]", "path": "edge[3].label", "file": "readings.toml",
          "line": 58, "column": 9, "span": [1204, 1214] }
      ],
      "measurements": { "ink_width": 131.5, "slot_width": 90, "overflow_x": 41.5, "overflow_y": 0 },
      "fixes": [
        {
          "title": "Widen the column gap after 'validate' to 138",
          "edits": [ { "path": "figure.column_gap", "op": "set", "value": ["fit", "fit", 138, "fit"] } ],
          "tried": true,
          "result": { "ok": true, "canvas": { "width": 1232, "height": 412 } }
        }
      ]
    }
  ],
  "artifacts": []
}
```

- **Codes are stable.** A code is one letter and three digits and never changes meaning. The
  slug is for reading. The catalogue (`diagnostics.toml`, printed by `tympan explain`) is the
  list of record.

  | Class | Meaning | Severity |
  |---|---|---|
  | `S` | Source: syntax, unknown key, bad id, areas not rectangular, value out of range | error, exit 2 |
  | `K` | Kit: missing file, digest mismatch, unknown role, unsafe symbol | error, exit 2 |
  | `T` | Text: missing glyph, unshapeable run | error, exit 2 |
  | `G` | Geometry: the checker's rules G001 to G009, track misfit G010, declared type size not met G011, no route without a lane G012 | error, exit 1 |
  | `A` | Exceptions: an `[[allow]]` that matches nothing (A001) | error, exit 1 |
  | `W` | Taste: crossings W001, low contrast W002, uneven gaps W003, long detours W004 | warning |
  | `X` | Export: output too large, snapping made a finding at this size, an embedded image out of date (X003) | error, exit 1 |
  | `M` | Markdown embedding: a marker, a path or a file that cannot be used (M001 to M003) | error, exit 2 |
  | `I` | Internal: Tympan could not finish. Never treat a missing report as clean | error, exit 2 |

- **Measurements are exact.** Numbers are scene units. Sub-units are 1/1024, so every value is an
  exact binary fraction and prints without rounding.
- **Subjects point at the source**: the id, the TOML path, and the line, column and byte span of
  the value that produced the item.
- **Fixes are tried before they are offered.** For each candidate edit the engine applies it to
  the figure in memory and runs the whole pipeline again. A fix is listed only if the diagnostic
  it targets is gone and no new error appeared; `result` says what the figure would then be. A
  diagnostic with no working candidate has an empty `fixes` array and says which constraints
  block it. Tympan never offers a fix that changes meaning (shortening a label, dropping an edge).
- **Every key is always there.** A value that does not exist (a kit or canvas the run never got
  to, the id or line of a fault of a whole file) is `null`. `ok` is true only when there is no
  error and a scene was computed with a kit.
- An entry of `artifacts` is `{ "path", "format": "svg" | "png" | "gif", "width", "height" }`, in scene
  units for SVG and device pixels for PNG.
- **Geometry on request.** `--geometry` adds every placed item's rectangle, route and label slot
  with its id, so an agent can reason about positions without rendering. It is off by default to
  keep reports small, and the one key that is absent unless asked for:
  `"geometry": { "items": [ { "id", "role", "rect", "slot" } ], "routes": [ { "id", "points" } ] }`,
  where a rectangle is `{ "x", "y", "width", "height" }`, a point `[x, y]`, `role` one of `box`,
  `label`, `segment`, `mark`, and `slot` is `null` for all but labels.
- Diagnostics are sorted by severity, then source position, then code, so reports diff cleanly.

## Proof obligations

None in this RFC. The `G` diagnostics are a rendering of kernel findings; the kernel's exactness
theorem (T1c) is what makes their measurements true. The mapping from finding to diagnostic is
tested with one fixture per code.

## Design and boundaries

- The types (`Diagnostic`, `Subject`, `Fix`, `Report`) are in `tympan-model`; building and
  encoding the report, and trying fixes, are in `tympan-engine`; the catalogue is
  `diagnostics.toml` at the repository root; the committed JSON Schema is
  `schema/report-v1.json`.
- The report is a persisted shape under tauten (`tympan.report/v1`), so changing it fails the
  gate until the change is recorded.
- A code is added with its catalogue entry, a fixture that triggers it and a line in the
  changelog, in one change.

## Compatibility and reversibility

`tympan.report/v1` freezes at 0.1.0. After that, fields may be added; removing or changing one
needs `v2`. Codes are never reused.

## Alternatives

- **Human text first, JSON as an option.** The reader that matters most is an agent; text is the
  option.
- **Mnemonic-only codes** (`label-overflow`). Easy to read, but renames break consumers. Both are
  given: a fixed code and a readable slug.
- **Fix hints as prose.** The prototype's one prose hint was wrong for the case it fired on. A
  fix that has not been run is a guess, so untried fixes are not offered.

## Evidence and rollout

0.1.0: codes, measurements, subjects, exit statuses, atomic output, the schema and `explain`.
0.2.0: tried fixes, starting with label overflow, track misfit and edge-through-box.
The gallery records how many edit turns an agent needs to reach `ok` on each figure.

## Unresolved questions

- Whether `--deny-warnings` should be the default in `md check`.

## Decision log

- 2026-12-23: Diagnosis must be easy for an agent (JSON), with stable codes, exact measurements,
  source locations and suggested fixes that have been tried before being offered. Wanted by the
  owner in discussion.
- 2026-12-23: Geometry problems are errors, taste issues are warnings. Accepted by the owner (D4).
- 2026-12-23: The command set, exit statuses, the report shape, the code classes and the
  ordering rule were accepted under the owner's delegation, 2026-12-23. Open to the owner's
  revision; the report freezes at 0.1.0.
- 2026-12-23: With the model (#7): absent values are `null`; `ok` needs a computed scene; the
  shapes of an `artifacts` entry and of `geometry` are fixed; a diagnostic's slug is filled in
  from the catalogue when the report is built. Accepted under the owner's delegation.
- 2026-12-23: With Markdown embedding (#37): the class `M`, the code X003 and the report
  `tympan.md-report/v1`. Accepted under the owner's delegation.
