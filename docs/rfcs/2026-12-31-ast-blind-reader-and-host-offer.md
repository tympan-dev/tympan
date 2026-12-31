---
rfc: "2026-12-31-ast-blind-reader-and-host-offer"
title: "AST-blind Perceptual Ink Reader (P_M) and the Tympan/Frisket Host Offer Re-Typesetting Protocol"
status: accepted
implementation: not-started
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/506
milestone: "0.13-M2: AST-Blind Ink Reader, Host Offer & Register Crispness"
supersedes:
  - "2026-12-31-fidelity"
  - "2026-12-31-one-engine"
superseded_by: []
blocked_on: []
---

# RFC: AST-blind Perceptual Ink Reader ($\mathcal{P}_{\mathcal{M}}$) and the Tympan/Frisket Host Offer Re-Typesetting Protocol

## Summary and motivation

**Decision.** Enforce Axiom **A2 (Bidirectional Perceptual Faithfulness)**, the photometric/gamut
half of Axiom **A3**, and the host-embedding half of Axiom **A4** in Milestone `0.13-M2`, paired
with the accepted [Register look refinement](2026-12-31-register.md) (`#484`):

1. **AST-Blind Perceptual Ink Reader $\mathcal{P}_{\mathcal{M}} : (\Sigma_{\text{ink}}, \mathcal{M}) \to \text{Percept}$ (`#506`):**
   Build an isolated reader component (structurally barred by `tauten.v2.toml` from importing
   `tympan-source` or `tympan_model::figure::Figure`) that recovers perceived entities,
   connectivity, Euler zone memberships, quantitative scales, Voronoi label bindings, and
   **salient unbound Gestalt cues** strictly from the kernel-checked `CheckedScene` and physical
   medium $\mathcal{M}$. A figure is `ok` only when $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}}) = \mathcal{S}$
   above JND and zero salient false Gestalt cues occur on unbound channels.
2. **Host Offer Re-Typesetting Protocol (`#507`):**
   Define the clean modular contract between **Tympan** (2D spatial figures) and **Frisket** (linear
   prose, slides, Docs sync) over their shared Ring-0/1 crates (`tympan-kernel`, `tympan-kit`,
   `tympan-text`, `tympan-export`):
   $$\text{HostOffer}(W_{\max}, s_{\text{body}}, s_{\min}, \text{polarity}, \text{ground}, \text{chrome}) \to \text{Result}\langle\text{PlacedScene}, \text{Report}\rangle$$
   Figures embedded in pages, slides, or Markdown columns are **re-typeset** for the offered room
   and body scale (never post-raster scaled down to 3.2 pt), with `tympan_kernel::print::print_size_holds`
   enforcing $k \cdot s_x \ge s_{\min}$ (`G011`) and `tympan-kit` enforcing APCA $|L^c| \ge L^c_{\min}$
   and CVD $\Delta E \ge \delta_{\text{CVD}}$ against the host's actual ground.

**Problem solved.**
- **Defeating the `read_B` quiet-channel loophole:** Fable's `2026-12-31-fidelity.md` exempted
  unbound position/hue/weight from fidelity checks, allowing a degenerate tool to emit misleading
  accidental alignment, spurious proximity clusters, or colliding hues while still reporting `ok`.
- **AST-coupled `reading` blind spots (`#466`):** Today's `reading` summary reads `Figure` rather
  than ink, skipping zones, slots, callouts, and rendered occlusions.
- **3.2 pt embedded figures (`#465`, `#485`):** Frisket placed standalone 830 px figures two-up at
  ~36% scale without handing the placed width to `print_size_exact`, producing unreadable type that
  both tools marked `ok`.

## Observable behaviour

- `tympan check` runs $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$ after kernel geometry checks:
  - Missing or occluded Euler memberships (`G04`/`G05`), broken ratio-zero bar baselines (`G015`),
    CVD-indistinguishable class colors (`A3`), and salient false Gestalt cues on unbound channels
    (e.g., unintended strict collinearity or proximity cluster exceeding threshold $\theta_{\text{Gestalt}}$)
    are reported with exact diagnostic codes and source `Loc`s.
  - The JSON report's `reading` section is produced exclusively from $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$,
    naming every drawn box, zone, slot, callout, edge, and chart point honestly.
- CLI and library Host Offer flags (`--host-width`, `--body-pt`, `--min-pt`, `--ground`, `--bare`)
  re-typeset the figure natively without outer margin/title when `--bare` / `chrome = Embedded` is
  set, refusing impossible narrow offers with `G011`.

## Proof obligations

- **Structural AST-blindness (`tauten.v2.toml`):** Declare an explicit `engine_ink_reader`
  component in `tauten.v2.toml` with `effects = []` and `allowed_deps` excluding `tympan-source`
  and `tympan_model::figure`. `TAU-M002` / `TAU-M003` mechanically guarantee the reader cannot peek
  at the source AST.
- **Legibility floor (`print_size_exact`):** Existing Lean theorem `Tympan.Kernel.print_size_exact`
  receives the Host Offer's real placed width and minimum em size; tested end-to-end across column,
  slide, and standalone offers.
- **Register crispness (`#487`):** If odd-width strokes shift by half a unit for crisp 1x/2x/3x
  SVG rendering, outward rounding enters `tympan-kernel` per Hard Rule 2 with updated snapping
  theorems.

## Design and boundaries

- **Tympan / Frisket separation:** Frisket links `tympan-kernel`, `tympan-kit`, `tympan-text`,
  `tympan-export`, and calls Tympan's `HostOffer` API for embedded figures. Tympan never models
  prose pagination, slide decks, or Google Docs `live: bool` sync.
- **`tympan-model`:** Adds `#[tauten::persisted]` types `Medium`, `HostOffer`, `Percept`, and
  `GestaltCue` (recorded in `tauten-persisted.lock`).
- **`tympan-kit`:** Houses the single shared kit contract and kit checks (`#494`: APCA $|L^c|$,
  CVD $\Delta E \ge \delta_{\text{CVD}}$, true-grey slate `#489`, whole-pixel stroke rules),
  consumed identically by Tympan and Frisket.

## Compatibility and reversibility

Existing standalone `tympan check` / `render` calls default to the standard 830 px standalone Host
Offer, preserving clean figures. Figures that previously emitted misleading ink or failed CVD
distinguishability fail cleanly with exact diagnostics.

## Alternatives

- **Merge Frisket's document/slide engine into Tympan (`2026-12-31-one-engine.md`):** rejected;
  shared Ring-0/1 crates + Host Offer give full cross-tool fidelity and shared look without
  corrupting Tympan's 2D relational model.
- **Keep `read_B` quiet channels unchecked:** rejected by the Degenerate-Tool Stress Test (allows
  visually lying figures to pass `ok`).

## Evidence and rollout

Milestone `0.13-M2`:
1. `#506` — AST-blind Perceptual Ink Reader $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$
   with salient unbound Gestalt cue rejection & ratio-zero enforcement (retires AST `reading` summary).
2. `#507` — Host Offer Re-Typesetting Protocol & shared Ring-0/1 kit contract (unifies `#465`,
   `#485`, `#481`).
3. Register visual/chart refinement suite (`#484`, `#486`–`#494`): 1u/2u stroke trial (`#486`),
   crisp 1x/2x/3x SVG (`#487`), 1.5x PNG + `srcset` (`#488`), true-grey slate (`#489`), whole
   chart ticks (`#490`), tabular figures (`#491`), chart bands/labels/source (`#492`), 3+ line
   flush-left labels (`#493`), and kit checks (`#494`).

## Unresolved questions

- Empirical calibration of Gestalt salience threshold $\theta_{\text{Gestalt}}$ (proximity ratio
  and collinearity tolerance) on the 56 committed figures so false positives remain `< 2%` while
  killing planted misleading witnesses (`#506`).
- Owner visual sign-off on 1u/2u strokes (`#486`).

## Decision log

- **2026-12-31:** Accepted by the owner under $\mathcal{M}_{\text{tympan}}$ (`#501`, `#506`,
  `#507`), superseding the reading half of `2026-12-31-fidelity.md` and `2026-12-31-one-engine.md`,
  and integrating `2026-12-31-register.md` into `0.13-M2`.
