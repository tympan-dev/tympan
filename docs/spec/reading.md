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
