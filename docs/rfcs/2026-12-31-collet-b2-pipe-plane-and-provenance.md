---
rfc: "2026-12-31-collet-b2-pipe-plane-and-provenance"
title: "Bijective Loc provenance, Collet B2 pipe plane, query/--debug-svg, --kit-default, and MCP outputSchema"
status: accepted
implementation: not-started
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/508
milestone: "0.13-M3: Collet B2 Pipe Plane, Loc Provenance & Debug Tooling"
supersedes:
  - "2026-12-24-drawing-plan"
superseded_by: []
blocked_on: []
---

# RFC: Bijective `Loc` provenance, Collet $\mathcal{B}_2$ pipe plane, `query`/`--debug-svg`, `--kit-default`, and MCP `outputSchema`

## Summary and motivation

**Decision.** Enforce Axiom **A7 (Bijective `Loc` Provenance & Collet $\mathcal{B}_2$ Closure)** in
Milestone `0.13-M3`, making Tympan a zero-scraping, composable Unix and MCP instrument while
deleting the unused 2,221-LOC `tympan.plan/v1-draft` subsystem:

1. **100% Non-Null `Loc` Provenance (`#508`):** Eliminate every `location: None` diagnostic across
   all 14 audited source files and attach exact source `Loc` spans to every tight VPSC/kernel
   constraint.
2. **Collet $\mathcal{B}_2$ Pipe Plane (`#509`):**
   - `-` stdin/stdout streaming across `check`, `render` (`--format svg|png`), `query`, `fmt`, and `fix`.
   - `--locs` emitting `collet.loc.v1` JSONL (`{"file","line","col","end_line","end_col","code","id","msg"}`)
     for direct composition with Collet (`reel`, `seam`, `xargs -r`).
   - `--kit-default` (and `tympan kit default`) printing the active embedded kit TOML verbatim.
3. **`tympan query` & `--debug-svg` (`#510`):**
   - `tympan query <file|-> --read`: exposes the AST-blind perceptual ink reader $\mathcal{P}_{\mathcal{M}}(\Sigma_{\text{ink}})$.
   - `tympan query <file|-> --why <ID>`: explains the tight VPSC/kernel constraints and source `Loc`s
     that positioned or failed `<ID>`.
   - `tympan query <file|-> --at <X,Y>`: returns every scene item, Euler zone, edge, and `Loc`
     covering scene point `(X, Y)`.
   - `tympan check <file|-> --debug-svg <OUT.svg|->`: on `!ok`, emits a **watermarked**
     (`DRAFT — UNCHECKED / COLLISIONS`) diagnostic SVG highlighting collisions in alert ink while
     keeping exit status `1` and preserving Hard Rule 1 (`render` never writes on `!ok`).
   - **Decommission `tympan.plan/v1-draft`:** delete all 2,221 LOC of `plan.rs` / `plan/` /
     `tests/plan.rs` / `plan_golden/` / `--plan` / `docs/guide/plan.md` (retiring `#312` and
     keeping `X004` reserved).
4. **MCP `outputSchema` + `structuredContent` (`#511`):** Every tool advertised by `tympan mcp`
   (`check`, `render`, `query`, `fmt`, `fix`, `guide`) declares a strict JSON Schema `outputSchema`
   and returns schema-validated `structuredContent`.

**Evidence (2026-12-31 read-only audit):**
- 18 `location: None` constructions exist across 14 files in `crates/`, breaking automated edit
  loops and `collet.loc.v1` localization.
- `crates/tympan/src/args.rs` supports `-` only on `--before`, requiring temp files for every pipe.
- `crates/tympan/src/mcp/definitions.rs` defines 5 tools with zero `outputSchema`.
- `crates/tympan-model/src/plan.rs` (547 LOC) + `crates/tympan-engine/src/plan.rs` & `plan/` (1,674
  LOC) = 2,221 LOC of unused draft format (`#312`).

## Observable behaviour

```sh
# Zero-temp-file pipe & zero-scraping Collet B2 localization
cat flow.toml | tympan check - --locs | jq -r '.line'
cat flow.toml | tympan render - -o - --format svg > flow.svg

# Visual collision diagnosis on !ok (still exits 1; visibly watermarked)
tympan check broken.toml --debug-svg broken-debug.svg

# Spatial, constraint, and AST-blind perceptual queries
tympan query flow.toml --read
tympan query flow.toml --why api_gw
tympan query flow.toml --at 240,180

# Built-in kit inspection
tympan --kit-default > custom-kit.toml
```

## Proof obligations

- **Persisted contracts (`TAU-P001`/`TAU-P002`):** Annotate `ColletLocV1`, `QueryReadReport`,
  `QueryWhyReport`, `QueryAtReport`, and updated non-null `Subject` with `#[tauten::persisted]` and
  update `tauten-persisted.lock`.
- **Capability discipline (`TAU-S050`/`TAU-E001`):** Stdin/stdout streaming and `--debug-svg`
  output go strictly through `tauten::cap` in `crates/tympan/src/main.rs`; core crates stay at
  `effects = []`.
- **Hard Rule 1 test:** Automated test proves `--debug-svg` always embeds the visible collision
  watermark + `data-tympan-status="unchecked-debug"`, always exits non-zero on `!ok`, and never
  permits `tympan render` to emit bytes on `!ok`.
- **MCP TLA+ safety:** `spec/McpServer.tla` continues passing `scripts/bounded check`.

## Design and boundaries

- **`tympan-model`:** Replaces `Option<Location>` on `Subject` with non-null `Location` (with
  explicit `LocKind::Token | FileRoot`), adds `query` and `collet.loc.v1` persisted report types,
  and deletes `src/plan.rs`.
- **`tympan-engine`:** Adds constraint provenance capture during VPSC/kernel runs (`--why`, `--at`),
  debug collision overlay builder (`--debug-svg`), and deletes `src/plan.rs` + `src/plan/`.
- **`tympan` (edge):** Adds `-` stdin/stdout handling, `--locs`, `--debug-svg`, `--kit-default`,
  `query` subcommand, and MCP `outputSchema`/`structuredContent`.

## Compatibility and reversibility

- `--plan` (`tympan.plan/v1-draft`) was explicitly marked draft and outside P18 stability; code
  `X004` remains permanently reserved.
- `tympan.report/v1` only tightens `location` from nullable to guaranteed non-null (strictly
  strengthening consumer guarantees) and adds additive query/MCP schemas.

## Alternatives

- **Keep `tympan.plan/v1-draft` alongside `query`:** rejected as dual-track bloat with zero
  consumers.
- **Let `render --force` emit unchecked SVG on `!ok`:** rejected; violates Hard Rule 1. Only
  `check --debug-svg` emits a watermarked diagnostic overlay while exiting non-zero.

## Evidence and rollout

Milestone `0.13-M3`:
1. `#508` — 100% non-null `Loc` provenance across all diagnostics and tight constraints.
2. `#509` — Collet $\mathcal{B}_2$ pipe plane (`-`, `--locs`, `--kit-default`).
3. `#510` — `tympan query` (`--read | --why | --at`) + `--debug-svg` + delete `tympan.plan/v1`.
4. `#511` — MCP `outputSchema` and `structuredContent`.

## Unresolved questions

None. All contracts (`collet.loc.v1`, MCP `outputSchema`, watermark semantics) are fixed.

## Decision log

- **2026-12-31:** Accepted by the owner under $\mathcal{M}_{\text{tympan}}$ (`#501`, `#508`–`#511`),
  superseding `2026-12-24-drawing-plan.md` (`#312`).
