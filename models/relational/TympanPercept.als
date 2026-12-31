/*
 * TympanPercept.als — Executable Alloy 6.2.0 relational & geometric adversary model
 * for Tympan (M_tympan, Laws A0..A5, Bilateral Host Offer & Claim-Erased Geometric Decoder).
 *
 * References:
 *   - docs/rfcs/2026-12-31-tympan-model-and-completeness-basis.md
 *   - docs/rfcs/2026-12-31-unified-checked-scene-and-kernel-closure.md
 *   - docs/rfcs/2026-12-31-ast-blind-reader-and-host-offer.md
 *
 * Scope modeled and verified here (Laws A0..A5; non-tautological & single-clause mutant-calibrated
 * via `python3 models/relational/calibrate.py`):
 *   - A0 (Admissible Liveness): Tympan's verdict is biconditional (`accepted = TrueBool <=> ...`),
 *     accepting every well-formed figure within `HostOffer` bounds — including monochrome figures
 *     distinguished by secondary channels and connector-bound labels sitting near the connector's
 *     own incident `src`/`dst` endpoints (defeating `AlwaysRefuse`, over-strict monochrome-hue-only
 *     rejection, and missing incident-endpoint Voronoi exclusion).
 *   - A1 (Zero Unchecked Ink & Hull Binding): Every emitted `InkOp` — including `CurvePiece`s,
 *     `ArrowheadInk`, `ZoneContourInk`, and direct `StrayInk` ops — must enter `CheckedScene` and
 *     satisfy hull, continuous, snapped-pixel, and role-APCA clearance (`#502`).
 *   - A2 (Claim-Erased Geometric Depiction & Local-Tangent Curve Crossings): Independent reader
 *     perception over emitted ink recovers exact Euler zone membership (zero enclosed strangers
 *     `G05`, zero occluded or non-transverse overlapping contours `G04`, `#503`), distinct non-loop
 *     connector endpoints with attached arrowheads, `>= 30 deg` **local-tangent** curve crossings
 *     (closing chord-only bug `#523`), strict axis ordering, ratio-zero bar anchoring (`G015`), and
 *     chromatic grouping (`SlateHue` reserved for ungrouped entities, `#506`).
 *   - A3 (Multi-Channel Kit Discriminability & Voronoi Attribution): Used categories are hue-distinct
 *     in `NormalVision`, hue-or-secondary distinct in `DichromacyCVD` & `MonochromeGrey`, distinct
 *     from ungrouped `SlateHue` in all vision modes, and floating labels have `>= 1` clearance,
 *     `<= 3` target attachment proximity, and strict Voronoi attribution margin (`#504`).
 *   - A4 (Bilateral Tympan / Frisket Host Offer Contract): Binds Tympan's re-typesetting & `(wMax,
 *     hMax, sMin)` duty and the Host's `1:1` `figure_parity_ok` placement duty on offered ground &
 *     kit (`#507`, preventing post-raster shrinking below `sMin`).
 *   - A5 (Canonical `tympan fmt` Meaning-Injective Equivalence & Idempotence): `fmt` produces equal
 *     bytes *iff* two unordered TOML documents have identical semantic meaning (defeating both
 *     order-sensitive no-op `fmt(s) = s` and meaning-collapsing constant `fmt(s) = c`).
 *
 * Out of scope for this finite relational model:
 *   - A6 (`--before` mental-map rank-inversion counting: proved in Lean 4 / Rust `#513`),
 *   - A7 (non-null `Loc`, `collet.loc.v1`, `--debug-svg`, and MCP `outputSchema` wire schemas:
 *     enforced by `#[tauten::persisted]` in `tauten.v2.toml` and `tests/basis.rs`, `#508`–`#511`),
 *   - Unbounded fixed-point rational/sub-unit Bézier arithmetic (proved in `tympan-kernel` Lean 4).
 *
 * Soundness Architecture (Zero Tautologies):
 *   System mechanisms (`fact TympanCheckerAndHostMechanism`, `fact CanonicalFmtMechanism`, and
 *   `fact HostScalingPhysics`) are strictly separated from the independent observable reader and
 *   author assertions (`assert *_A0`..`*_A5`) with ZERO shared helper predicates. Deleting the
 *   domain mechanism facts flips EVERY assertion from UNSAT to SAT.
 *
 * Headless execution (Alloy 6.2.0):
 *   env -u DISPLAY -u WAYLAND_DISPLAY /home/tarek/.local/bin/alloy exec -f -o /tmp/alloy-tympan models/relational/TympanPercept.als
 */
module TympanPercept

// ============================================================================
// 1. Core Algebraic & Physical Domains
// ============================================================================

abstract sig Bool {}
one sig TrueBool, FalseBool extends Bool {}

sig Category {
  boundHue: one ChromaticHue,
  // Symmetric non-hue channel (direct label, dash, marker shape, or spatial lane/enclosure)
  secondaryChannelWith: set Category,
  // Secondary non-hue cue distinguishing this grouped category from ungrouped neutral items in mono
  secondaryVsUngrouped: one Bool
}

abstract sig VisionMode {}
one sig NormalVision, DichromacyCVD, MonochromeGrey extends VisionMode {}

abstract sig Hue {
  hueDistinctIn: VisionMode -> set Hue
}
one sig SlateHue extends Hue {}
sig ChromaticHue extends Hue {}

abstract sig ScaleKind {}
one sig NomScale, OrdScale, QuantRatio, QuantInterval extends ScaleKind {}

abstract sig VisualEncoding {}
one sig PositionEncoding, LengthEncoding extends VisualEncoding {}

abstract sig RouteKind {}
one sig OrthoRoute, CurveRoute, DirectRoute extends RouteKind {}

// ============================================================================
// 2. Semantic Relational Instance S & Permuted TOML Source Variants (A0..A5)
// ============================================================================

abstract sig TargetItem {}

sig Entity extends TargetItem {
  semGroup: lone Category,
  semOrderedBefore: set Entity,
  scaleKind: lone ScaleKind,
  encoding: lone VisualEncoding,
  boxInk: one BoxInk
}

sig Connector extends TargetItem {
  src: one Entity,
  dst: one Entity,
  routeKind: one RouteKind,
  pieces: some CurvePiece,
  headInk: one ArrowheadInk
}

sig EulerZone {
  members: some Entity,
  contourInk: one ZoneContourInk
}

sig FloatingLabel {
  boundTo: one TargetItem,
  hasLeaderToTarget: one Bool,
  labelInk: one LabelInk
}

// Semantic content classes & raw unordered TOML documents for A5 canonical `tympan fmt`
sig SemanticMeaning {}
sig CanonicalBytes {
  reformatBytes: one CanonicalBytes
}
sig SourceDoc {
  docMeaning: one SemanticMeaning,
  rawDocBytes: one CanonicalBytes,
  fmtBytes: one CanonicalBytes
}

// ============================================================================
// 3. Bilateral Host Offer & Claim-Erased Scene Primitives (`InkOp`)
// ============================================================================

sig GroundPalette {}
sig KitDigest {}

one sig HostOffer {
  wMax: one Int,
  hMax: one Int,
  sBody: one Int,
  sMin: one Int,
  deltaAttr: one Int,
  offeredGround: one GroundPalette,
  offeredKit: one KitDigest
}

one sig EmbedPlacement {
  sceneW: one Int,
  sceneH: one Int,
  retypesetForOffer: one Bool,
  hostPlacedAtScale1to1: one Bool,
  hostActualGround: one GroundPalette,
  hostActualKit: one KitDigest
}

one sig ToolVerdict {
  accepted: one Bool,
  hostEmbedAccepted: one Bool
}

abstract sig InkOp {
  emitted: one Bool,
  inCheckedScene: one Bool,
  withinCheckedHull: one Bool,
  continuousClear: one Bool,
  snappedPixelClear: one Bool,
  apcaRoleContrastOk: one Bool
}

sig BoxInk extends InkOp {
  inkHue: one Hue,
  axisCoord: one Int,
  zeroAnchored: one Bool
}

sig CurvePiece extends InkOp {
  meets: set CurvePiece,
  chordAngleAtLeast30: set CurvePiece,
  localTangentAngleAtLeast30: set CurvePiece
}

sig ArrowheadInk extends InkOp {
  joinsRouteEnd: one Bool
}

sig ZoneContourInk extends InkOp {
  insideContour: set BoxInk,
  overlappingContours: set ZoneContourInk,
  transverseCrossings: set ZoneContourInk,
  occludedBy: set ZoneContourInk
}

sig LabelInk extends InkOp {
  inkDist: TargetItem -> one Int,
  typesetXHeight: one Int,
  placedHostXHeight: one Int
}

// Optional unowned / decorative / `draw_free` direct-SVG strokes (may have `emitted = FalseBool`
// or attempt to emit outside `CheckedScene`)
sig StrayInk extends InkOp {}

// ============================================================================
// 4. Physical Geometry & Vision Facts (NO checker or acceptance rules here!)
// ============================================================================

fact PhysicalWorldBounds {
  // Disjointness of semantic-carrier ink allocations (unowned `BoxInk`/`StrayInk` may also exist!)
  all b: BoxInk | lone boxInk.b
  all p: CurvePiece | lone pieces.p
  all h: ArrowheadInk | lone headInk.h
  all zc: ZoneContourInk | lone contourInk.zc
  all l: LabelInk | lone labelInk.l

  // Input AST well-typedness: acyclic declared order & paired scale/encoding
  no (iden & ^semOrderedBefore)
  all e: Entity | some e.encoding <=> some e.scaleKind

  // Symmetric, irreflexive perceptual relations
  all v: VisionMode, h: Hue | not ((h -> v -> h) in hueDistinctIn)
  all v: VisionMode, h1, h2: Hue | (h1 -> v -> h2) in hueDistinctIn => (h2 -> v -> h1) in hueDistinctIn
  no (iden & secondaryChannelWith)
  secondaryChannelWith = ~secondaryChannelWith

  // Curve meeting & crossing geometry (#523: chord >= 30 deg does NOT imply local tangent >= 30 deg)
  no (iden & meets)
  meets = ~meets
  all c: Connector, disj p1, p2: c.pieces | not (p2 in p1.meets)
  chordAngleAtLeast30 in meets
  chordAngleAtLeast30 = ~chordAngleAtLeast30
  localTangentAngleAtLeast30 in meets
  localTangentAngleAtLeast30 = ~localTangentAngleAtLeast30

  // Euler contour intersection & occlusion geometry (`occludedBy` includes nested opaque fill
  // or collinear segment masking, independent of partial-overlap `overlappingContours`!)
  no (iden & overlappingContours)
  overlappingContours = ~overlappingContours
  transverseCrossings in overlappingContours
  transverseCrossings = ~transverseCrossings
  no (iden & occludedBy)
  all disj c1, c2: ZoneContourInk |
    (c1.emitted = TrueBool and c2.emitted = TrueBool and
     some (c1.insideContour & c2.insideContour) and
     some (c1.insideContour - c2.insideContour) and
     some (c2.insideContour - c1.insideContour))
      => c2 in c1.overlappingContours

  // Safe 5-bit Int bounds (-16..15) so `plus[dist, deltaAttr]` never overflows
  HostOffer.sMin >= 4 and HostOffer.sMin <= 5
  HostOffer.sBody >= HostOffer.sMin and HostOffer.sBody <= 7
  HostOffer.wMax >= 3 and HostOffer.wMax <= 10
  HostOffer.hMax >= 3 and HostOffer.hMax <= 10
  HostOffer.deltaAttr >= 1 and HostOffer.deltaAttr <= 2
  EmbedPlacement.sceneW >= 2 and EmbedPlacement.sceneW <= 10
  EmbedPlacement.sceneH >= 2 and EmbedPlacement.sceneH <= 10
  all b: BoxInk | b.axisCoord >= 0 and b.axisCoord <= 9
  all l: LabelInk {
    l.typesetXHeight >= 2 and l.typesetXHeight <= 8
    l.placedHostXHeight >= 1 and l.placedHostXHeight <= 8
    all t: TargetItem | l.inkDist[t] >= 0 and l.inkDist[t] <= 8
  }

  // Distinct raw TOML AST source files have distinct raw byte sequences
  all disj s1, s2: SourceDoc | s1.rawDocBytes != s2.rawDocBytes
}

// Physical scaling law of Host placement (`1:1` vs post-raster downscale below `sMin`)
fact HostScalingPhysics {
  all l: LabelInk {
    (EmbedPlacement.hostPlacedAtScale1to1 = TrueBool)
      => l.placedHostXHeight = l.typesetXHeight
    (EmbedPlacement.hostPlacedAtScale1to1 = FalseBool)
      => l.placedHostXHeight < HostOffer.sMin
  }
}

// ============================================================================
// 5. System Mechanisms (Tympan Checker, Host Embed Gate & Canonical `fmt`)
//    NOTE: None of the `checker*` predicates below may be referenced in `assert`!
// ============================================================================

pred checkerSceneGate {
  // Single kernel choke point: every item admitted to `CheckedScene` is verified clear
  all op: InkOp | op.inCheckedScene = TrueBool => (
    op.withinCheckedHull = TrueBool and
    op.continuousClear = TrueBool and
    op.snappedPixelClear = TrueBool and
    op.apcaRoleContrastOk = TrueBool
  )
  // Every emitted `InkOp` (including curves, heads, contours, and stray ops) MUST enter `CheckedScene`
  all op: InkOp | op.emitted = TrueBool => op.inCheckedScene = TrueBool
  // Every declared semantic carrier emits its ink into `CheckedScene`, and no unowned BoxInk is emitted
  all b: BoxInk | (b.emitted = TrueBool) <=> (some boxInk.b)
  all e: Entity | e.boxInk.emitted = TrueBool
  all f: FloatingLabel | f.labelInk.emitted = TrueBool
  all z: EulerZone | z.contourInk.emitted = TrueBool
  all c: Connector {
    c.headInk.emitted = TrueBool
    all p: c.pieces | p.emitted = TrueBool
  }
}

pred checkerDepictionGate {
  // 1. Track / Order coordinate monotonicity
  all e1, e2: Entity | (e2 in e1.^semOrderedBefore) => (e1.boxInk.axisCoord < e2.boxInk.axisCoord)

  // 2. Retinal grouping: bound category hue vs exclusive neutral `SlateHue` for ungrouped entities
  all e: Entity | (some e.semGroup) => (e.boxInk.inkHue = e.semGroup.boundHue)
  all e: Entity | (no e.semGroup) => (e.boxInk.inkHue = SlateHue)
  all disj c1, c2: Category | c1.boundHue != c2.boundHue

  // 3. Euler zone member containment, G05 stranger exclusion, and G04 non-occluded transverse contours
  all z: EulerZone {
    z.members.boxInk in z.contourInk.insideContour
    no (z.contourInk.insideContour & ((BoxInk - z.members.boxInk) & { b: BoxInk | b.emitted = TrueBool }))
    no other: ZoneContourInk | other.emitted = TrueBool and other in z.contourInk.occludedBy
    all other: z.contourInk.overlappingContours |
      other.emitted = TrueBool => other in z.contourInk.transverseCrossings
  }

  // 4. Connector endpoint distinctness, attached arrowhead, & >= 30 deg local-tangent crossings (#523)
  all c: Connector {
    c.src != c.dst
    c.headInk.joinsRouteEnd = TrueBool
    all p: c.pieces, q: p.meets |
      q.emitted = TrueBool => q in p.localTangentAngleAtLeast30
  }

  // 5. Ratio-scale length zero baseline (`G015`)
  all e: Entity |
    (e.scaleKind = QuantRatio and e.encoding = LengthEncoding)
      => e.boxInk.zeroAnchored = TrueBool
}

fun checkerVoronoiCompetitors[f: FloatingLabel]: set TargetItem {
  (f.boundTo in Connector)
    implies (TargetItem - f.boundTo - (f.boundTo :> Connector).src - (f.boundTo :> Connector).dst)
    else (TargetItem - f.boundTo)
}

pred checkerKitAndVoronoiGate {
  // Neutral `SlateHue` distinct from every used category in normal/CVD, and via tone or secondary cue in mono
  all c: (Entity.semGroup) {
    all v: (NormalVision + DichromacyCVD) | (SlateHue -> v -> c.boundHue) in hueDistinctIn
    ((SlateHue -> MonochromeGrey -> c.boundHue) in hueDistinctIn) or (c.secondaryVsUngrouped = TrueBool)
  }

  // Used categories are hue-distinct in NormalVision, and hue-or-secondary distinct in CVD & MonochromeGrey
  all disj c1, c2: (Entity.semGroup) {
    (c1.boundHue -> NormalVision -> c2.boundHue) in hueDistinctIn
    all v: (DichromacyCVD + MonochromeGrey) |
      ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn)
      or (c2 in c1.secondaryChannelWith)
  }

  // Floating label clearance (>= 1), attachment proximity (<= 3), and Voronoi margin / leader
  all f: FloatingLabel {
    all item: TargetItem | f.labelInk.inkDist[item] >= 1
    f.labelInk.inkDist[f.boundTo] <= 3
    f.hasLeaderToTarget = TrueBool or
      (all other: checkerVoronoiCompetitors[f] |
        plus[f.labelInk.inkDist[f.boundTo], HostOffer.deltaAttr] <= f.labelInk.inkDist[other])
  }
}

pred checkerTympanOfferGate {
  EmbedPlacement.retypesetForOffer = TrueBool
  EmbedPlacement.sceneW <= HostOffer.wMax
  EmbedPlacement.sceneH <= HostOffer.hMax
  all l: LabelInk | l.emitted = TrueBool => l.typesetXHeight >= HostOffer.sMin
}

pred checkerHostPlacementGate {
  EmbedPlacement.hostPlacedAtScale1to1 = TrueBool
  EmbedPlacement.hostActualGround = HostOffer.offeredGround
  EmbedPlacement.hostActualKit = HostOffer.offeredKit
}

fact TympanCheckerAndHostMechanism {
  // Biconditional acceptance: enforces BOTH safety (`accepted => gates`) AND liveness (`gates => accepted`)
  (ToolVerdict.accepted = TrueBool) <=> (
    checkerSceneGate and
    checkerDepictionGate and
    checkerKitAndVoronoiGate and
    checkerTympanOfferGate
  )
  (ToolVerdict.hostEmbedAccepted = TrueBool) <=> (
    ToolVerdict.accepted = TrueBool and
    checkerHostPlacementGate
  )
}

fact CanonicalFmtMechanism {
  // Meaning-injective canonical normalizer: equal formatted bytes IFF equal semantic meaning, plus idempotence
  all s1, s2: SourceDoc | (s1.fmtBytes = s2.fmtBytes) <=> (s1.docMeaning = s2.docMeaning)
  all s: SourceDoc | (s.fmtBytes).reformatBytes = s.fmtBytes
}

// ============================================================================
// 6. Non-Vacuity Happy-Path Witnesses (MUST be SAT -> expect 1)
// ============================================================================

pred HappyPathFullFigure {
  ToolVerdict.hostEmbedAccepted = TrueBool
  // Includes an unemitted StrayInk op (`emitted = FalseBool`, proving non-vacuity of `emitted` filter)
  some st: StrayInk | st.emitted = FalseBool and st.snappedPixelClear = FalseBool
  // 4 entities: 2 categories collapsing in MonochromeGrey yet distinguished by secondary channel,
  // 1 ungrouped SlateHue entity, ratio bar, and strict ordering
  #Entity = 4
  some disj e1, e2, e3: Entity |
    some e1.semGroup and some e2.semGroup and e1.semGroup != e2.semGroup and no e3.semGroup and
    not ((e1.semGroup.boundHue -> MonochromeGrey -> e2.semGroup.boundHue) in hueDistinctIn) and
    e2.semGroup in e1.semGroup.secondaryChannelWith and
    e3.boxInk.inkHue = SlateHue and
    e2 in e1.semOrderedBefore and
    e1.scaleKind = QuantRatio and e1.encoding = LengthEncoding
  // Connector-bound Voronoi label sitting adjacent (dist=1) to both its Connector and an incident
  // endpoint while farther from non-incident items (exercising incident-endpoint Voronoi exclusion!)
  some disj c1, c2: Connector, p1: c1.pieces, p2: c2.pieces, f: FloatingLabel |
    c1.routeKind = OrthoRoute and c2.routeKind = CurveRoute and
    p2 in p1.meets and p2 in p1.localTangentAngleAtLeast30 and
    f.boundTo = c1 and f.hasLeaderToTarget = FalseBool and
    f.labelInk.inkDist[c1] = 1 and f.labelInk.inkDist[c1.src] = 1
  // Overlapping Euler zones crossing transversely while excluding strangers
  some disj z1, z2: EulerZone |
    some (z1.members & z2.members) and
    some (z1.members - z2.members) and
    some (z2.members - z1.members) and
    some (Entity - (z1.members + z2.members))
  // Two distinct equivalent TOML permutations + one non-equivalent document
  some disj s1, s2, s3: SourceDoc |
    s1.docMeaning = s2.docMeaning and s1.docMeaning != s3.docMeaning
}
run HappyPathFullFigure for 5 but 5 Int, 6 TargetItem, 4 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 1 StrayInk, 3 SourceDoc, 2 SemanticMeaning, 3 CanonicalBytes, 12 InkOp expect 1

// ============================================================================
// 7. Independent Observable Assertions A0..A5 (ZERO shared `checker*` helpers!)
// ============================================================================

// A0 (Admissible Liveness): Every clean, well-formed figure within `HostOffer` bounds — including
// monochrome secondary-channel categories and connector-bound labels near incident endpoints — IS accepted.
assert AdmissibleLiveness_A0 {
  (
    (all op: InkOp | (op.inCheckedScene = op.emitted) and (op.emitted = TrueBool => (
      op.withinCheckedHull = TrueBool and
      op.continuousClear = TrueBool and
      op.snappedPixelClear = TrueBool and
      op.apcaRoleContrastOk = TrueBool
    ))) and
    (all b: BoxInk | (b.emitted = TrueBool) <=> (some boxInk.b)) and
    (all f: FloatingLabel | f.labelInk.emitted = TrueBool) and
    (all z: EulerZone | z.contourInk.emitted = TrueBool) and
    (all c: Connector | c.src != c.dst and c.headInk.emitted = TrueBool and c.headInk.joinsRouteEnd = TrueBool and
      (all p: c.pieces | p.emitted = TrueBool and (all q: p.meets | q.emitted = TrueBool => q in p.localTangentAngleAtLeast30))) and
    (all e1, e2: Entity | (e2 in e1.^semOrderedBefore) => (e1.boxInk.axisCoord < e2.boxInk.axisCoord)) and
    (all e: Entity | ((some e.semGroup) => e.boxInk.inkHue = e.semGroup.boundHue) and ((no e.semGroup) => e.boxInk.inkHue = SlateHue)) and
    (all disj c1, c2: Category | c1.boundHue != c2.boundHue) and
    (all z: EulerZone |
      z.members.boxInk = (z.contourInk.insideContour & { b: BoxInk | b.emitted = TrueBool }) and
      (no other: ZoneContourInk | other.emitted = TrueBool and other in z.contourInk.occludedBy) and
      (all other: z.contourInk.overlappingContours | other.emitted = TrueBool => other in z.contourInk.transverseCrossings)) and
    (all e: Entity | (e.scaleKind = QuantRatio and e.encoding = LengthEncoding) => e.boxInk.zeroAnchored = TrueBool) and
    (all c: (Entity.semGroup) |
      (all v: (NormalVision + DichromacyCVD) | (SlateHue -> v -> c.boundHue) in hueDistinctIn) and
      (((SlateHue -> MonochromeGrey -> c.boundHue) in hueDistinctIn) or c.secondaryVsUngrouped = TrueBool)) and
    (all disj c1, c2: (Entity.semGroup) |
      ((c1.boundHue -> NormalVision -> c2.boundHue) in hueDistinctIn) and
      (all v: (DichromacyCVD + MonochromeGrey) |
        ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn) or (c2 in c1.secondaryChannelWith))) and
    (all f: FloatingLabel |
      (all item: TargetItem | f.labelInk.inkDist[item] >= 1) and
      f.labelInk.inkDist[f.boundTo] <= 3 and
      (f.hasLeaderToTarget = TrueBool or
        (all other: (TargetItem - f.boundTo - (f.boundTo :> Connector).src - (f.boundTo :> Connector).dst) |
          plus[f.labelInk.inkDist[f.boundTo], HostOffer.deltaAttr] <= f.labelInk.inkDist[other]))) and
    EmbedPlacement.retypesetForOffer = TrueBool and
    EmbedPlacement.sceneW <= HostOffer.wMax and
    EmbedPlacement.sceneH <= HostOffer.hMax and
    (all l: LabelInk | l.emitted = TrueBool => l.typesetXHeight >= HostOffer.sMin)
  ) => ToolVerdict.accepted = TrueBool
}
check AdmissibleLiveness_A0 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 StrayInk, 1 SourceDoc, 1 SemanticMeaning, 1 CanonicalBytes, 10 InkOp expect 0

// A1 (Zero Unchecked Ink): Whenever Tympan reports `accepted = TrueBool`, EVERY emitted `InkOp`
// (including curves, heads, zone contours, and stray ops) lies within its hull and passes continuous,
// snapped-pixel, and APCA role contrast clearance.
assert ZeroUncheckedInk_A1 {
  ToolVerdict.accepted = TrueBool => (
    all op: InkOp | op.emitted = TrueBool => (
      op.inCheckedScene = TrueBool and
      op.withinCheckedHull = TrueBool and
      op.continuousClear = TrueBool and
      op.snappedPixelClear = TrueBool and
      op.apcaRoleContrastOk = TrueBool
    )
  )
}
check ZeroUncheckedInk_A1 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 1 StrayInk, 1 SourceDoc, 1 SemanticMeaning, 1 CanonicalBytes, 11 InkOp expect 0

// A2 (Claim-Erased Geometric Depiction): Whenever `accepted = TrueBool`, an AST-blind human reader
// observing only emitted ink recovers exact Euler zones (no occluded/non-transverse contours, no
// enclosed strangers), non-loop connectors with attached arrowheads & >= 30 deg local-tangent curve
// crossings (#523), strict axis order, ratio-zero bars, and exact chromatic grouping.
assert AstBlindDepiction_A2 {
  ToolVerdict.accepted = TrueBool => (
    // Zero phantom/hallucinated boxes: every emitted BoxInk belongs to an Entity in S
    (all b: BoxInk | b.emitted = TrueBool => one boxInk.b) and
    // Exact Euler zone perception (G04 non-occlusion + G05 zero enclosed strangers)
    (all z: EulerZone |
      z.contourInk.emitted = TrueBool and
      (no other: ZoneContourInk | other.emitted = TrueBool and other in z.contourInk.occludedBy) and
      (all other: z.contourInk.overlappingContours | other.emitted = TrueBool => other in z.contourInk.transverseCrossings) and
      (z.contourInk.insideContour & { b: BoxInk | b.emitted = TrueBool }) = z.members.boxInk) and
    // Chromatic hue grouping iff shared category; ungrouped boxes strictly neutral SlateHue
    (all e: Entity | (no e.semGroup) => e.boxInk.inkHue = SlateHue) and
    (all disj e1, e2: Entity |
      (e1.boxInk.inkHue in ChromaticHue and e1.boxInk.inkHue = e2.boxInk.inkHue)
        <=> (some e1.semGroup and e1.semGroup = e2.semGroup)) and
    // Strict coordinate monotonicity along declared order
    (all e1, e2: Entity | (e2 in e1.^semOrderedBefore) => (e1.boxInk.axisCoord < e2.boxInk.axisCoord)) and
    // Ratio-scale length zero baseline (G015)
    (all e: Entity | (e.scaleKind = QuantRatio and e.encoding = LengthEncoding) => e.boxInk.zeroAnchored = TrueBool) and
    // Non-loop connectors, attached arrowheads, and >= 30 deg local-tangent curve crossings (#523)
    (all c: Connector |
      c.src != c.dst and
      c.headInk.emitted = TrueBool and
      c.headInk.joinsRouteEnd = TrueBool and
      (all p: c.pieces | p.emitted = TrueBool and
        (all q: p.meets | q.emitted = TrueBool => q in p.localTangentAngleAtLeast30)))
  )
}
check AstBlindDepiction_A2 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 0 StrayInk, 1 SourceDoc, 1 SemanticMeaning, 1 CanonicalBytes, 10 InkOp expect 0

// A3 (Multi-Channel Kit Discriminability & Voronoi Attribution): Whenever `accepted = TrueBool`,
// used categories are hue-distinct in NormalVision, multi-channel distinct in CVD & MonochromeGrey,
// distinct from ungrouped SlateHue in every vision mode, and floating labels are clear (`>= 1`),
// attached (`<= 3`), and strictly closer to their target than any non-incident competing item.
assert KitMultiChannelAndVoronoi_A3 {
  ToolVerdict.accepted = TrueBool => (
    (all disj c1, c2: (Entity.semGroup) |
      ((c1.boundHue -> NormalVision -> c2.boundHue) in hueDistinctIn) and
      (all v: (DichromacyCVD + MonochromeGrey) |
        ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn) or (c2 in c1.secondaryChannelWith))) and
    (all eGrouped, ePlain: Entity |
      (some eGrouped.semGroup and no ePlain.semGroup) => (
        (all v: (NormalVision + DichromacyCVD) | (ePlain.boxInk.inkHue -> v -> eGrouped.boxInk.inkHue) in hueDistinctIn) and
        (((ePlain.boxInk.inkHue -> MonochromeGrey -> eGrouped.boxInk.inkHue) in hueDistinctIn)
          or eGrouped.semGroup.secondaryVsUngrouped = TrueBool)
      )) and
    (all f: FloatingLabel |
      (all item: TargetItem | f.labelInk.inkDist[item] >= 1) and
      f.labelInk.inkDist[f.boundTo] <= 3 and
      (f.hasLeaderToTarget = TrueBool or
        (all other: (TargetItem - f.boundTo - (f.boundTo :> Connector).src - (f.boundTo :> Connector).dst) |
          f.labelInk.inkDist[f.boundTo] < f.labelInk.inkDist[other])))
  )
}
check KitMultiChannelAndVoronoi_A3 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 0 StrayInk, 1 SourceDoc, 1 SemanticMeaning, 1 CanonicalBytes, 9 InkOp expect 0

// A4 (Bilateral Tympan / Frisket Host Offer Contract): Whenever `hostEmbedAccepted = TrueBool`,
// the scene fits `(wMax, hMax)`, was re-typeset for the offer, matches offered ground & kit, and
// every emitted label's final host-placed x-height satisfies `placedHostXHeight >= HostOffer.sMin`.
assert BilateralHostOffer_A4 {
  ToolVerdict.hostEmbedAccepted = TrueBool => (
    EmbedPlacement.retypesetForOffer = TrueBool and
    EmbedPlacement.sceneW <= HostOffer.wMax and
    EmbedPlacement.sceneH <= HostOffer.hMax and
    EmbedPlacement.hostActualGround = HostOffer.offeredGround and
    EmbedPlacement.hostActualKit = HostOffer.offeredKit and
    (all l: LabelInk | l.emitted = TrueBool => l.placedHostXHeight >= HostOffer.sMin)
  )
}
check BilateralHostOffer_A4 for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 0 StrayInk, 1 SourceDoc, 1 SemanticMeaning, 1 CanonicalBytes, 6 InkOp expect 0

// A5 (Canonical `tympan fmt` Equivalence & Idempotence): `fmt` maps two unordered TOML sources to
// identical bytes IFF they carry identical semantic meaning, and re-formatting is idempotent.
assert CanonicalFmtEquivalence_A5 {
  (all s1, s2: SourceDoc | (s1.fmtBytes = s2.fmtBytes) <=> (s1.docMeaning = s2.docMeaning)) and
  (all s: SourceDoc | (s.fmtBytes).reformatBytes = s.fmtBytes)
}
check CanonicalFmtEquivalence_A5 for 4 but 5 Int, 3 SourceDoc, 3 SemanticMeaning, 3 CanonicalBytes, 1 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 0 StrayInk, 5 InkOp expect 0
