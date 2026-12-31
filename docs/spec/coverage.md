# Coverage: D2 and Typst

The owner's aim (2026-12-23): cover the ground D2 and Typst are used for in diagrams, and be
better than them in correctness, looks and work with agents. This table says where Tympan is. It
is updated with every change that moves a row. D2's list is from its documentation in December
2026; Typst means the Fletcher package, with CeTZ under it.

After the [critique of 0.4.0](../studies/critique-0.4.0.md), core diagrams come first. **Active**
means scheduled on the [roadmap](https://github.com/tympan-dev/tympan/issues/103), **later**
means no release is set, **not planned** means a decision against it. Until the benchmark meets
its targets, charts, timelines, math, frames, GIF and the drawing plan take fixes, not new
features, apart from the requests below ([P38](decisions.md#accepted-after-the-critique-of-040-2026-12-27)).

| Capability | D2 | Typst | Tympan |
|---|---|---|---|
| Boxes, nested containers, titles, notes | yes | yes | **yes** |
| Orthogonal routes, lanes, self-loops, shared trunks, trees | yes | by hand | **yes** |
| Placement by hand | partly | yes | **yes**, each change checked |
| Overlap and fit errors with exact distances, as JSON | `d2 validate`, partly | no | **yes** |
| Repairs tried before they are suggested | no | no | **yes** |
| Exceptions stated in the source with a reason, and refused when stale | no | no | **yes**, geometry findings and warnings (#319) |
| Checker proved for boxes and labels | no | no | **yes** |
| Light and dark | yes | by hand | **yes** |
| SVG, PNG | yes | yes | **yes**, PNG snapped to pixels; `--transparent` leaves the paper out |
| GIF | yes | no | **yes**, edges in order |
| Embedding in Markdown with a staleness check | no | no | **yes** |
| A checked plan for drawing the figure in another app | no | no | **yes**, a draft format (embedded charts emit a `"chart"` picture step); not standalone charts, timelines or sequences. Stable format later (#312); reading a drawing back not planned (#296) |
| Icons | yes | yes | five symbols; more through a kit, line icons with round ends among them (`tympan guide kit`) |
| Box shapes | about 18 | about 13 and custom | eleven built-in today; declarative parametric `[shape.<name>]` packs + kernel `ShapeEnvelope` (parallelogram, folded-note, cloud-backdrop, curly-bracket, chevron) active in `0.8.0` (#423, #427, #233) |
| Dashed and two-way lines, arrowhead kinds | yes | yes | **yes**: dashed, dotted, thick; twelve heads at either end |
| Dashed and heavier box borders | yes | yes | **yes**: `border` on any box, dashes fitted to its outline and closed where a line ends |
| Words without a box: footnotes, captions, remarks | yes | yes | **yes**: `shape = "text"`, flush with the side it is aligned to, and lines may end at it |
| Labels at the ends of a line | yes | yes | **yes** |
| Hues | themes and any colour | any colour | **eight** and slate, contrast and distinctness tested; a kit adds more |
| A key for colours and line styles | by hand | by hand | **yes** (`[[key]]`); titled framed `[key]` card placeable inside `areas` active in `0.8.0` (#426) |
| Sequence diagrams | yes | by package | **yes** (#40); compared in [the showcase](../../gallery/showcase/README.md#sequences) |
| Entity-relation tables, UML classes, record cards | yes | by hand | ER tables with **lines from row to row**, keys and crow's feet **yes**; unified `slots` record cards & UML classes active in `0.8.0` (#88) |
| Emphasis, code, lists in boxes | Markdown and code | yes | bold, italic and inline code active (#87); lists and syntax colouring later |
| Wrapping and more scripts | partly | yes | tried line breaks **yes**; automatic wrapping (#388), Greek and Cyrillic (#409) active; Arabic, Hebrew and CJK later (#45) |
| Charts from data (line, bar, area, scatter, heatmap, waffle) | lines, partly | by package | **line, bar, area, stacked area, ranges between columns, scatter, small multiples, matrix heat maps, ISO-week calendars and waffle charts** (#331; [compared](../../gallery/showcase/README.md)) |
| Charts inside diagrams, several charts | partly | by package | **yes** (#232, #91): charts in `areas` with edges, containers, merged checking, `--before`, `--plan` and multi-chart reports |
| Steps and scenarios | yes | by hand | steps: `reveal`, `--frames` and a GIF with fades (#89); changes and removals later |
| Timelines: lanes, spans, milestones | no | by package | **bars, milestones, arrows, days and stretches that matter** (#326); lanes of boxes without a time axis **yes**, as containers |
| Reuse across figures | classes, vars, imports | functions | kits **yes**; hermetic relative `imports`, `[preset]`/`[component]` & parametric shape packs active in `0.8.0` (#427) |
| PDF | yes | yes | later, when asked for (#46); the SVG embeds in Typst and in pages |
| Links | yes | yes | links later, outside the inline text work (#87); selectable text later (#36) |
| Math | LaTeX by MathJax | native | a LaTeX subset between dollars: scripts, symbols, fractions, roots, limits, delimiters, accents; matrices and environments later (#95) |
| Placing boxes without being told where | yes, three engines | no | active: `tympan arrange` to propose a grid (#42); the saved grid stays explicit |
| Curved and slanted lines | partly | yes | active in `0.8.0`: opt-in `route = "curve"` (cubic Bézier) and `route = "direct"` (angled) proved via Wang-Trisection flatness in `tympan-kernel` (#423, #428); since #502 items of the checked scene, arrowheads and the outlines they leave included, on the pixel grid too |
| Free drawing, 3D, hand-drawn look | partly | CeTZ | not planned |
