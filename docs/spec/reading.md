# Reading rules: statement of record

This file records each reading rule, its limit, its benchmark numbers and the release in which it
was promoted to blocking ([reading rules RFC](../rfcs/2026-12-27-reading-rules.md)). `scripts/gate`
checks that every `promoted` line in [`diagnostics.toml`](../../diagnostics.toml) has a matching row
here.

A rule is promoted when on the held-out third of the benchmark of briefs:

- defaults, `tympan fix` or `tympan arrange` remove at least 90 % of its findings with no hand edit;
- the blind reader calls under 5 % of them false, with reader agreement recorded against the
  owner's marks.

A source duplicate (`W022`) blocks at once by the RFC. Crossings, the number of hues and the
direction of flow never block.

## Rules

| Code | Rule | Limit | Cure rate | False rate | Reader agreement | Promoted |
|---|---|---|---|---|---|---|
| W022 | Same edge twice (`duplicate-edge`) | 1 copy of an identical edge (same ends, heads, style and label) | n/a (blocks at once; `tympan fix` removes the duplicate) | n/a | n/a | 0.6.0 |
| W023 | Same words twice (`duplicate-label`) | 1 box per distinct plain label | — | — | — | measured only |
| W024 | A box alone (`isolated-box`) | 0 isolated leaf boxes in a diagram with edges | — | — | — | measured only |
| W025 | Crowded side (`crowded-side`) | ends at least 12 units apart; no un-paired in/out neighbours; at most 3 ends | — | — | — | — |
| W028 | More bends than needed (`more-bends-than-needed`) | 0 bends beyond the least for the two sides joined (2 for shared bus stems); replaces retired W006 | — | — | — | — |
| W029 | A long way round (`long-way-round`) | length at most 1.5x direct port Manhattan distance or at most 100 units extra; replaces retired W004 | — | — | — | — |
| W030 | Turns away (`turns-away`) | 0 ends leaving or entering a side facing away from the other box | — | — | — | — |
| W031 | Through a stranger (`through-a-stranger`) | 0 foreign containers crossed by an edge | — | — | — | — |
| W032 | Parted pair (`parted-pair`) | 0 parted ends between reciprocal edges on the same two boxes | — | — | — | — |
| W033 | Ragged siblings (`ragged-siblings`) | 0 units offset between same-kind siblings in a row or column not sharing an edge or centre | — | — | — | — |
| W034 | Hollow box (`hollow-box`) | at most 80% empty for leaf non-table/person/text/diamond boxes wider than 96 units; diamonds at most 2.2:1 | — | — | — | — |
| W035 | Fork off its middle (`fork-off-middle`) | arm ratio at most 2:1 (200%) for a parent over 2+ children in one track | — | — | — | — |
| W036 | Label sides (`label-sides`) | 0 level-edge label side disagreements within one row | — | — | — | — |
| W037 | Full gap (`full-gap`) | at most 85% of a column or row gap filled by labels or parallel routes | — | — | — | measured only |
| W038 | An empty quarter (`empty-quarter`) | 0 empty quadrants of the leaf-box bounding box (>= 4 leaf boxes) | — | — | — | measured only |
| W039 | Uneven track widths (`uneven-track-widths`) | sibling widths in one column at most 2:1 (200%) | — | — | — | measured only |
| W040 | Many hues (`many-hues`) | at most 4 distinct chromatic hues; every chromatic hue explained when a key is present | — | — | — | never |
| W041 | Edges against the flow (`against-flow`) | 0 edges against the strict dominant flow direction | — | — | — | never |
