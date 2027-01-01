# The foundation

Empirical audits and historical drafts behind Tympan's mathematical model ($\mathcal{M}_{\text{tympan}}$)
and completeness basis ($\mathcal{B}_{\text{tympan}}$).

The [wiki](https://github.com/tympan-dev/tympan/wiki) presents the current accepted model. The
authoritative accepted RFCs are:

- [The Tympan world model ($\mathcal{M}_{\text{tympan}}$) and completeness basis ($\mathcal{B}_{\text{tympan}}$)](../rfcs/2026-12-31-tympan-model-and-completeness-basis.md) (`#501`)
- [Unified CheckedScene, Euler zone closure, Voronoi attribution, and live-caller gate](../rfcs/2026-12-31-unified-checked-scene-and-kernel-closure.md) (`#502`)
- [AST-blind Perceptual Ink Reader and Host Offer Re-Typesetting Protocol](../rfcs/2026-12-31-ast-blind-reader-and-host-offer.md) (`#506`)
- [The look, refined: Register](../rfcs/2026-12-31-register.md) (`#484`)
- [Bijective Loc provenance, Collet B2 pipe plane, query/--debug-svg, and MCP outputSchema](../rfcs/2026-12-31-collet-b2-pipe-plane-and-provenance.md) (`#508`)
- [Order-invariant derived layout, mental-map stability, closed Ported View IR, and relational projections](../rfcs/2026-12-31-order-invariant-layout-and-ported-view-ir.md) (`#512`)

The earlier *Forme*-merger RFCs (`2026-12-31-forme-foundation` through `2026-12-31-one-engine`)
are marked `superseded`; the empirical audit reports below are preserved as historical evidence.

| File | Holds |
|---|---|
| [world-charter.md](world-charter.md) | **Draft, not accepted.** The entities, outside actors, shipped verbs and proposed objectives, with the evidence each has today and the choices left to the owner (`#501`). |
| [Forme.lean](Forme.lean) | Historical Lean sketch over a toy model (not linked to shipped Rust; not run by the gate). Scheduled for deletion in `#515` once the 4-tuple Ported View IR is proved over extracted `tympan-kernel`. |
| [review/REPORT.md](review/REPORT.md) | Empirical review of Tympan 0.12.1 and Frisket 1.2.1 (2026-12-31), preserved as evidence for concrete defects (`t02-zone`, `t12-zone-foreign`, `org.png`, 3.2 pt embedded figures, 166/173 uncured warnings). Where the accepted $\mathcal{M}_{\text{tympan}}$ RFCs differ (e.g., modular Tympan/Frisket boundary, AST-blind Gestalt rejection, 4-tuple View Interface), the accepted RFCs hold. |
| [review/evidence](review/evidence) | Trial sources, witness renders, and surface counts from the empirical review. |
| [review/examples](review/examples) | Historical *Forme* notation examples (retired; Tympan keeps TOML figures with `tympan fmt` and relational projections). |
| [look/REPORT.md](look/REPORT.md) | Empirical review of the look (2026-12-31) with measurements in [look/evidence](look/evidence) and direction A in [look/register](look/register). Decided in [Register](../rfcs/2026-12-31-register.md) (`#484`). |
