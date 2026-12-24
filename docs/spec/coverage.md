# Coverage: D2 and Typst

The owner's aim (2026-12-23): cover the ground D2 and Typst are used for in diagrams, and be
better than them in correctness, looks and work with agents. This table says where Tympan is. It
is updated with every change that moves a row. D2's list is from its documentation in December
2026; Typst means the Fletcher package, with CeTZ under it.

| Capability | D2 | Typst | Tympan |
|---|---|---|---|
| Boxes, nested containers, titles, notes | yes | yes | **yes** |
| Orthogonal routes, lanes, self-loops, shared trunks | yes | by hand | **yes** |
| Placement by hand | partly | yes | **yes**, each change checked |
| Overlap and fit errors with exact distances, as JSON | `d2 validate`, partly | no | **yes** |
| Repairs tried before they are suggested | no | no | **yes** |
| Checker proved for boxes and labels | no | no | **yes** |
| Light and dark | yes | by hand | **yes** |
| SVG, PNG | yes | yes | **yes**, PNG snapped to pixels |
| GIF | yes | no | **yes**, edges in order |
| Embedding in Markdown with a staleness check | no | no | **yes** |
| A checked plan for drawing the figure in another app | no | no | **yes**, a draft format; not charts or tables |
| Icons | yes | yes | five symbols; more through a kit (#39) |
| Box shapes | about 18 | about 13 and custom | eleven: rectangle, cylinder, document, hexagon, queue, diamond, pill, oval, circle, person, cloud; more wanted (#92) |
| Dashed and two-way lines, arrowhead kinds | yes | yes | **yes**: dashed, dotted, thick; twelve heads at either end |
| Labels at the ends of a line | yes | yes | **yes** |
| Hues | themes and any colour | any colour | **eight** and slate, contrast and distinctness tested; a kit adds more |
| Sequence diagrams | yes | by package | wanted (#40) |
| Entity-relation tables, UML classes | yes | by hand | tables joined as whole boxes; lines from row to row and classes wanted (#88) |
| Emphasis, code, lists in boxes | Markdown and code | yes | wanted (#87) |
| Charts from data (line, bar, area, scatter) | lines, partly | by package | **line, bar, one area and ranges between columns** ([compared](../../gallery/showcase/README.md)); stacked areas and scatter wanted (#230, #231) |
| Steps and scenarios | yes | by hand | wanted (#89) |
| Reuse across figures | classes, vars, imports | functions | wanted (#90) |
| PDF | yes | yes | wanted (#46) |
| Links | yes | yes | wanted, with text (#87, #36) |
| Math | LaTeX by MathJax | native | a LaTeX subset between dollars: scripts, symbols, fractions, roots, limits, delimiters, accents; no matrices or environments (#95) |
| Placing boxes without being told where | yes, three engines | no | not by default; a helper that proposes a grid later (#42) |
| Curved and slanted lines | partly | yes | not planned: lines are upright or level, which is what is checked |
| Free drawing, 3D, hand-drawn look | partly | CeTZ | not planned |
