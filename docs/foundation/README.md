# The foundation

What figures, pages and slides are made of, and what it means for Tympan and Frisket to be
complete. The [wiki](https://github.com/tympan-dev/tympan/wiki) explains the model; the RFCs decide:
[foundation](../rfcs/2026-12-31-forme-foundation.md), [fidelity](../rfcs/2026-12-31-fidelity.md),
[gate](../rfcs/2026-12-31-reachability-gate.md), [algebra](../rfcs/2026-12-31-view-algebra.md),
[derived layout](../rfcs/2026-12-31-derived-layout.md), [one engine](../rfcs/2026-12-31-one-engine.md).

| File | Holds |
|---|---|
| [Forme.lean](Forme.lean) | A sketch of the laws of composition, in Lean alone. It is **not** a proof about Tympan's code and the gate does not run it. #475 replaces it. To check it: `lean Forme.lean` in `ghcr.io/tauten-dev/tauten-lean:v2.10.0`. |
| [review/REPORT.md](review/REPORT.md) | The review of Tympan 0.12.1 and Frisket 1.2.1 of 2026-12-31, as it was written. Where an RFC says otherwise, the RFC holds. |
| [review/evidence](review/evidence) | Its trials: sources, pictures, the 37 tasks, the counts of the surface |
| [review/examples](review/examples) | Four artifacts in today's sources and in the proposed notation, which nothing implements yet |
| [look/REPORT.md](look/REPORT.md) | The review of the look of 2026-12-31, as it was written, with its [measurements](look/evidence) and direction A in [register](look/register): its kit, and mocks of a page and a slide. Some of its links go to working files that are not kept here. Decided in [the RFC](../rfcs/2026-12-31-register.md). |
