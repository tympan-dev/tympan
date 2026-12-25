# Coverage: D2 and Typst

The owner's aim (2026-12-23): cover the ground D2 and Typst are used for in diagrams, and be
better than them in correctness, looks and work with agents. This table says where Tympan is. It
is updated with every change that moves a row. D2's list is from its documentation in December
2026; Typst means the Fletcher package, with CeTZ under it.

| Capability | D2 | Typst | Tympan |
|---|---|---|---|
| Boxes, nested containers, titles, notes | yes | yes | **yes** |
| Orthogonal routes, lanes, self-loops, shared trunks, trees | yes | by hand | **yes** |
| Placement by hand | partly | yes | **yes**, each change checked |
| Overlap and fit errors with exact distances, as JSON | `d2 validate`, partly | no | **yes** |
| Repairs tried before they are suggested | no | no | **yes** |
| Exceptions stated in the source with a reason, and refused when stale | no | no | geometry findings **yes**; warnings wanted (#319) |
| Checker proved for boxes and labels | no | no | **yes** |
| Light and dark | yes | by hand | **yes** |
| SVG, PNG | yes | yes | **yes**, PNG snapped to pixels; `--transparent` leaves the paper out |
| GIF | yes | no | **yes**, edges in order |
| Embedding in Markdown with a staleness check | no | no | **yes** |
| A checked plan for drawing the figure in another app | no | no | **yes**, a draft format; not charts, timelines or sequences |
| Icons | yes | yes | five symbols; more through a kit, line icons with round ends among them (`tympan guide kit`) |
| Box shapes | about 18 | about 13 and custom | eleven: rectangle, cylinder, document, hexagon, queue, diamond, pill, oval, circle, person, cloud; a parallelogram later (#233) |
| Dashed and two-way lines, arrowhead kinds | yes | yes | **yes**: dashed, dotted, thick; twelve heads at either end |
| Dashed and heavier box borders | yes | yes | **yes**: `border` on any box, dashes fitted to its outline and closed where a line ends |
| Words without a box: footnotes, captions, remarks | yes | yes | **yes**: `shape = "text"`, flush with the side it is aligned to, and lines may end at it |
| Labels at the ends of a line | yes | yes | **yes** |
| Hues | themes and any colour | any colour | **eight** and slate, contrast and distinctness tested; a kit adds more |
| Sequence diagrams | yes | by package | **yes** (#40); compared in [the showcase](../../gallery/showcase/README.md#sequences) |
| Entity-relation tables, UML classes | yes | by hand | tables with **lines from row to row**, keys and crow's feet from the rows; classes wanted (#88) |
| Emphasis, code, lists in boxes | Markdown and code | yes | wanted (#87) |
| Charts from data (line, bar, area, scatter) | lines, partly | by package | **line, bar, area, stacked area, ranges between columns, scatter and small multiples** ([compared](../../gallery/showcase/README.md)) |
| Steps and scenarios | yes | by hand | steps: `reveal`, `--frames` and a GIF with fades (#89); no scenarios that change or take away |
| Timelines: lanes, spans, milestones | no | by package | **bars, milestones, arrows, days and stretches that matter** (#326); lanes of boxes without a time axis **yes**, as containers |
| Reuse across figures | classes, vars, imports | functions | wanted (#90) |
| PDF | yes | yes | later, when asked for (#46); the SVG embeds in Typst and in pages |
| Links | yes | yes | wanted, with text (#87, #36) |
| Math | LaTeX by MathJax | native | a LaTeX subset between dollars: scripts, symbols, fractions, roots, limits, delimiters, accents; no matrices or environments (#95) |
| Placing boxes without being told where | yes, three engines | no | not by default; a helper that proposes a grid later (#42) |
| Curved and slanted lines | partly | yes | not planned: lines are upright or level, which is what is checked |
| Free drawing, 3D, hand-drawn look | partly | CeTZ | not planned |
