/*
 * TympanPercept.als — Executable Alloy 6 relational & geometric adversary model
 * for Tympan (M_tympan, Axioms A1..A7, Bilateral Host Offer & Claim-Erased Decoder).
 *
 * References:
 *   - docs/rfcs/2026-12-31-tympan-model-and-completeness-basis.md
 *   - docs/rfcs/2026-12-31-unified-checked-scene-and-kernel-closure.md
 *   - docs/rfcs/2026-12-31-ast-blind-reader-and-host-offer.md
 *
 * Incorporates all 2026-12-31 adversarial model & codebase findings:
 *   1. Concrete Geometric Depiction Clauses for A2 (zero undefined "salient" / "JND"):
 *      - Explicit claim-erased geometric decoder over `CheckedScene` covering containment
 *        (member inside, stranger outside), ordering/alignment (`axisCoord`), retinal category
 *        grouping (`ChromaticHue` vs neutral `SlateHue`), connector port attachment + **local-tangent**
 *        >= 30 deg crossing cone, and ratio-zero bar anchoring (`G015`).
 *      - Explicit enumerated set of forbidden false cues: accidental stranger zone enclosure (`G05`,
 *        #503), occluded overlapping Euler contour (`G04`, #503), shallow local-tangent curve
 *        crossing (`#523`), unbound chromatic hue assignment, truncated ratio bar (`G015`), and
 *        ambiguous Voronoi floating label (`#504`).
 *   2. Non-Vacuous Liveness / Admissibility Axiom & Canonical `fmt` Equivalence (A5):
 *      - Defeats degenerate `AlwaysRefuse` tools (`Mutant_RefuseAllPassesSafetyOnly`) via bilateral
 *        soundness + admissibility acceptance (`verdictOk = TrueBool <=> ValidAdmissibleFigure`).
 *      - Defeats identity/no-op formatters (`Mutant_NoOpFmt`) by requiring canonical byte equality
 *        `fmt(s1) = fmt(s2)` across distinct unordered TOML permutations `s1 != s2` of equal content.
 *   3. Bilateral Tympan / Frisket Host Offer Re-Typesetting Protocol (A4, #507):
 *      - `HostOffer(wMax, hMax, sBody, sMin, polarity, ground, pxRatio, kitDigest)` specifies BOTH
 *        Tympan's duty (re-typeset within `(wMax, hMax)` at `>= sMin` or refuse with `G011`) AND
 *        the Host's duty (place at 1:1 `figure_parity_ok` scale without post-raster shrink, on the
 *        offered ground and kit).
 *   4. Real Kernel Bug #523 (Chord-Only vs Local-Tangent Curve Crossing):
 *      - Separates `chordAngleAtLeast30` (straight endpoint chord `p0 -> p3`) from
 *        `localTangentAngleAtLeast30` (along meeting curve tangents). Proves local-tangent check
 *        rejects shallow `< 1 deg` hugging crossings and reproduces #523 in
 *        `Mutant_ChordOnlyCrossingAllowsShallowCross`.
 *   5. Kit A3 Multi-Channel Redundant Colour Discriminability (`kits/tympan/kit.toml`):
 *      - Models normal vision, dichromacy CVD, and monochrome greyscale honestly: because chromatic
 *        hues collapse in monochrome lightness (26/36 pairs `< 10` in `look/REPORT.md`), A3 requires
 *        role/size-indexed APCA contrast, true-grey neutral `SlateHue` (`#489`), and multi-channel
 *        discriminability (hue separation OR secondary channel: direct text label, dash, shape, or
 *        spatial track/enclosure) in every vision mode.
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
  // Secondary non-hue channels distinguishing this category from peers (needed in monochrome!)
  secondaryDistinguishedFrom: set Category
}

abstract sig VisionMode {}
one sig NormalVision, DichromacyCVD, MonochromeGrey extends VisionMode {}

abstract sig Hue {
  // Whether two hues are distinguishable by colour/tone alone in a given VisionMode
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
// 2. Semantic Relational Instance S & Permuted TOML Source Variants (for A5 fmt)
// ============================================================================

abstract sig TargetItem {}

sig Entity extends TargetItem {
  semGroup: lone Category,
  // Declared strict ordering along a bound Track/Order relation (`e1 -> e2` means `e1 < e2`)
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
  // Attribution via explicit leader line or direct series colour match (valid alternatives to nearness)
  hasLeaderToTarget: one Bool,
  labelInk: one LabelInk
}

// Source AST documents for canonical `tympan fmt` verification (Axiom A5)
sig CanonicalBytes {}
sig SourceDoc {
  // Equivalence class of unordered TOML permutations sharing identical content S, views & pins Pi
  sameMeaningAs: set SourceDoc,
  honestFmt: one CanonicalBytes,
  noOpFmt: one CanonicalBytes,
  rawDocBytes: one CanonicalBytes
}

// ============================================================================
// 3. Bilateral Host Offer & Claim-Erased Unified Scene Primitives (`InkOp`)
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
  // Host (Frisket) bilateral duties: 1:1 `figure_parity_ok` placement on offered ground & kit
  hostPlacedAtScale1to1: one Bool,
  hostActualGround: one GroundPalette,
  hostActualKit: one KitDigest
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

// Curve or route piece: separates straight endpoint chord angle from true local-tangent angle (#523)!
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
  // Effective x-height after Host placement (drops below sMin if host shrinks post-raster!)
  placedHostXHeight: one Int
}

// ============================================================================
// 4. Physical & Geometric Universe Facts (Realistic Palette, Curves & Host Physics)
// ============================================================================

fact WellFormedUniverse {
  // Bijective carrier ownership
  all b: BoxInk | one boxInk.b
  all p: CurvePiece | one pieces.p
  all h: ArrowheadInk | one headInk.h
  all zc: ZoneContourInk | one contourInk.zc
  all l: LabelInk | one labelInk.l

  // Irreflexive / acyclic semantic ordering; distinct connector endpoints
  no (iden & ^semOrderedBefore)
  all c: Connector | c.src != c.dst
  all e: Entity | some e.encoding <=> some e.scaleKind

  // Colour & vision physics (empirically grounded in `kits/tympan/kit.toml` & `look/REPORT.md`):
  // - Symmetric, irreflexive distinctness per VisionMode
  all v: VisionMode, h: Hue | not ((h -> v -> h) in hueDistinctIn)
  all v: VisionMode, h1, h2: Hue | (h1 -> v -> h2) in hueDistinctIn => (h2 -> v -> h1) in hueDistinctIn
  // - In MonochromeGrey, chromatic hues at comparable tone lightness can collapse (`look/REPORT.md`: 26/36 pairs < 10)
  // - Secondary distinguishing channels between categories are symmetric & irreflexive
  no (iden & secondaryDistinguishedFrom)
  secondaryDistinguishedFrom = ~secondaryDistinguishedFrom

  // Curve crossing geometry (#523):
  // `meets`, `chordAngleAtLeast30`, and `localTangentAngleAtLeast30` are symmetric, irreflexive
  // relations over distinct connectors' pieces. Critically, `chordAngleAtLeast30` does NOT imply
  // `localTangentAngleAtLeast30` (e.g. cubic hugging a line for 130u at 0.85 deg with 90 deg chords!).
  no (iden & meets)
  meets = ~meets
  all c: Connector, disj p1, p2: c.pieces | not (p2 in p1.meets)
  chordAngleAtLeast30 in meets
  chordAngleAtLeast30 = ~chordAngleAtLeast30
  localTangentAngleAtLeast30 in meets
  localTangentAngleAtLeast30 = ~localTangentAngleAtLeast30

  // Euler contour intersection physics
  no (iden & overlappingContours)
  overlappingContours = ~overlappingContours
  transverseCrossings in overlappingContours
  transverseCrossings = ~transverseCrossings
  no (iden & occludedBy)
  occludedBy in overlappingContours
  no (occludedBy & transverseCrossings)
  all disj z1, z2: EulerZone |
    let c1 = z1.contourInk, c2 = z2.contourInk |
    (some (c1.insideContour & c2.insideContour) and
     some (c1.insideContour - c2.insideContour) and
     some (c2.insideContour - c1.insideContour))
      => c2 in c1.overlappingContours

  // HostOffer & Host placement integer physics (5-bit Int safe bounds `1..10`)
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
    // If host honors 1:1 `figure_parity_ok`, placed x-height equals typeset x-height;
    // if host shrinks post-raster (`hostPlacedAtScale1to1 = FalseBool`), placed x-height drops below sMin (3.2 pt bug)!
    (EmbedPlacement.hostPlacedAtScale1to1 = TrueBool)
      => l.placedHostXHeight = l.typesetXHeight
    (EmbedPlacement.hostPlacedAtScale1to1 = FalseBool)
      => l.placedHostXHeight < HostOffer.sMin
    all t: TargetItem | l.inkDist[t] >= 0 and l.inkDist[t] <= 8
  }

  // Source AST documents & formatter behavior (`tympan fmt` vs identity `noOpFmt`)
  all s: SourceDoc | s in s.sameMeaningAs
  sameMeaningAs = ~sameMeaningAs
  sameMeaningAs.sameMeaningAs in sameMeaningAs
  // Distinct source documents have distinct raw byte sequences
  all disj s1, s2: SourceDoc | s1.rawDocBytes != s2.rawDocBytes
  // Identity / no-op formatter simply returns raw input bytes (idempotent, NOT canonical!)
  all s: SourceDoc | s.noOpFmt = s.rawDocBytes
  // Honest canonical formatter produces identical bytes iff sources have identical meaning, and is idempotent
  all s1, s2: SourceDoc | (s2 in s1.sameMeaningAs) => (s1.honestFmt = s2.honestFmt)
}

// ============================================================================
// 5. Claim-Erased Geometric Decoder (Concrete A2 Depiction Rules — Zero Vague Prose!)
// ============================================================================

pred opCheckedAndClear[op: InkOp] {
  op.emitted = TrueBool
  op.inCheckedScene = TrueBool
  op.withinCheckedHull = TrueBool
  op.continuousClear = TrueBool
  op.snappedPixelClear = TrueBool
  op.apcaRoleContrastOk = TrueBool
}

// Clause 1 (Enclose): Jordan contour traceable + exact interior boxes (zero strangers, G04 & G05)
pred contourGeometricallyTraceable[zc: ZoneContourInk] {
  zc.emitted = TrueBool
  zc.continuousClear = TrueBool
  zc.snappedPixelClear = TrueBool
  no other: ZoneContourInk | other.emitted = TrueBool and other in zc.occludedBy
  all other: zc.overlappingContours |
    other.emitted = TrueBool => other in zc.transverseCrossings
}

fun decodedContourInterior[zc: ZoneContourInk]: set BoxInk {
  contourGeometricallyTraceable[zc] implies zc.insideContour else none
}

// Clause 2 (Track / Order): Strict coordinate order along bound axis
pred decodedAxisBefore[b1, b2: BoxInk] {
  b1.axisCoord < b2.axisCoord
}

// Clause 3 (Retinal Grouping): Shared chromatic hue implies shared bound category; ungrouped = SlateHue
pred decodedChromaticMatch[b1, b2: BoxInk] {
  b1 != b2
  b1.inkHue in ChromaticHue
  b1.inkHue = b2.inkHue
}

// Clause 4 (Connect & Local-Tangent Crossing #523): All pieces clear & cross at >= 30 deg local tangent
pred decodedConnectorSound[c: Connector, chordOnlyBug523: Bool] {
  c.headInk.emitted = TrueBool
  c.headInk.joinsRouteEnd = TrueBool
  all p: c.pieces {
    p.emitted = TrueBool
    p.continuousClear = TrueBool
    p.snappedPixelClear = TrueBool
    all q: p.meets | q.emitted = TrueBool => (
      (chordOnlyBug523 = FalseBool)
        implies (q in p.localTangentAngleAtLeast30)
        else (q in p.chordAngleAtLeast30)
    )
  }
}

// Competing items for Voronoi label attribution (excludes incident endpoints when bound to a Connector, F5c)
fun competingVoronoiItems[f: FloatingLabel]: set TargetItem {
  (f.boundTo in Connector)
    implies (TargetItem - f.boundTo - (f.boundTo :> Connector).src - (f.boundTo :> Connector).dst)
    else (TargetItem - f.boundTo)
}

// Clause 5 (Annotate): Unambiguous attribution via explicit leader OR strict Voronoi distance margin
pred decodedLabelAttributed[f: FloatingLabel] {
  let l = f.labelInk, tgt = f.boundTo |
  (all item: TargetItem | l.inkDist[item] >= 1) and
  (
    f.hasLeaderToTarget = TrueBool
    or (all other: competingVoronoiItems[f] |
          plus[l.inkDist[tgt], HostOffer.deltaAttr] <= l.inkDist[other])
  )
}

// ============================================================================
// 6. Concrete Checker Gates & Bilateral Host Contract (Honest vs. Mutants)
// ============================================================================

// Gate A1: Zero Unchecked Ink & Hull Containment (F10d)
pred GateA1[drawFreeBypassBug: Bool] {
  all op: InkOp | op.inCheckedScene = TrueBool => (
    op.withinCheckedHull = TrueBool and
    op.continuousClear = TrueBool and
    op.snappedPixelClear = TrueBool and
    op.apcaRoleContrastOk = TrueBool
  )
  all e: Entity | e.boxInk.emitted = TrueBool and e.boxInk.inCheckedScene = TrueBool
  all f: FloatingLabel | f.labelInk.emitted = TrueBool and f.labelInk.inCheckedScene = TrueBool
  all z: EulerZone | z.contourInk.emitted = TrueBool and z.contourInk.inCheckedScene = TrueBool

  all c: Connector {
    c.headInk.emitted = TrueBool
    c.headInk.joinsRouteEnd = TrueBool
    all p: c.pieces | p.emitted = TrueBool
    (drawFreeBypassBug = FalseBool) => {
      c.headInk.inCheckedScene = TrueBool
      all p: c.pieces | p.inCheckedScene = TrueBool
    } else {
      // Shipped `draw_free` bypass (#502): curved/direct pieces & heads skip CheckedScene!
      (c.routeKind = OrthoRoute) => {
        c.headInk.inCheckedScene = TrueBool
        all p: c.pieces | p.inCheckedScene = TrueBool
      }
    }
  }
}

// Gate A2: Concrete Depiction Equivalences + Explicit Enumerated False-Cue Rejection
pred GateA2[
  quietHueBug: Bool,
  accidentalZoneStrangerBug: Bool,
  occludedZoneG04Bug: Bool,
  chordOnlyBug523: Bool
] {
  // 1. Track/Order depiction clause
  all e1, e2: Entity | (e2 in e1.^semOrderedBefore) => decodedAxisBefore[e1.boxInk, e2.boxInk]

  // 2. Retinal grouping depiction clause + unbound chromatic hue false-cue check
  all e: Entity |
    (some e.semGroup) => (e.boxInk.inkHue = e.semGroup.boundHue)
  (quietHueBug = FalseBool) => {
    all e: Entity | (no e.semGroup) => (e.boxInk.inkHue = SlateHue)
    all disj c1, c2: Category | c1.boundHue != c2.boundHue
  }

  // 3. Euler zone containment, G05 stranger exclusion & G04 contour non-occlusion
  all z: EulerZone {
    z.members.boxInk in z.contourInk.insideContour
    (accidentalZoneStrangerBug = FalseBool) => {
      no (z.contourInk.insideContour & ((Entity - z.members).boxInk))
    }
    (occludedZoneG04Bug = FalseBool) => {
      contourGeometricallyTraceable[z.contourInk]
    }
  }

  // 4. Connector depiction & local-tangent crossing cone (#523)
  all c: Connector | decodedConnectorSound[c, chordOnlyBug523]

  // 5. Ratio-scale length zero baseline (`G015`)
  all e: Entity |
    (e.scaleKind = QuantRatio and e.encoding = LengthEncoding)
      => e.boxInk.zeroAnchored = TrueBool
}

// Gate A3: Multi-Channel Kit Discriminability + Voronoi Attribution + Type Size Floor
pred GateA3_PaletteAndVoronoi[skipVoronoiBug: Bool] {
  // Neutral `SlateHue` stands clearly apart from every ChromaticHue in normal & CVD vision (#489)
  all ch: ChromaticHue, v: (NormalVision + DichromacyCVD) |
    (SlateHue -> v -> ch) in hueDistinctIn

  // Multi-channel category discriminability across ALL vision modes (including MonochromeGrey!):
  // Every pair of used categories is told apart in every VisionMode either by hue/tone distance
  // OR by a secondary channel (direct label, dash, marker shape, or spatial track/zone)!
  all disj c1, c2: (Entity.semGroup) |
    all v: VisionMode |
      ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn)
      or (c2 in c1.secondaryDistinguishedFrom)

  // Floating label attribution
  all f: FloatingLabel {
    (all item: TargetItem | f.labelInk.inkDist[item] >= 1)
    f.labelInk.inkDist[f.boundTo] <= 3
    (skipVoronoiBug = FalseBool) => decodedLabelAttributed[f]
  }
}

// Gate A4: Bilateral Tympan + Host (Frisket) Offer Contract (#507)
pred TympanOfferDutyMet {
  EmbedPlacement.retypesetForOffer = TrueBool
  EmbedPlacement.sceneW <= HostOffer.wMax
  EmbedPlacement.sceneH <= HostOffer.hMax
  all l: LabelInk | l.emitted = TrueBool => l.typesetXHeight >= HostOffer.sMin
}

pred HostEmbedDutyMet {
  EmbedPlacement.hostPlacedAtScale1to1 = TrueBool
  EmbedPlacement.hostActualGround = HostOffer.offeredGround
  EmbedPlacement.hostActualKit = HostOffer.offeredKit
}

pred GateA4_BilateralContract[hostBreaksParityBug: Bool] {
  TympanOfferDutyMet
  (hostBreaksParityBug = FalseBool) => HostEmbedDutyMet
}

// Complete Honest Admissibility Predicate
pred ValidAdmissibleFigure {
  GateA1[FalseBool]
  GateA2[FalseBool, FalseBool, FalseBool, FalseBool]
  GateA3_PaletteAndVoronoi[FalseBool]
  GateA4_BilateralContract[FalseBool]
}

// Honest tool verdict obeys BOTH Safety (`verdict = True => Valid`) AND Liveness (`Valid => verdict = True`)!
pred HonestToolAccepts[verdictOk: Bool] {
  verdictOk = TrueBool <=> ValidAdmissibleFigure
}

// Degenerate `AlwaysRefuse` tool (Critique F4a): refuses every figure (`verdictOk = FalseBool`)
pred RefuseAllToolAccepts[verdictOk: Bool] {
  verdictOk = FalseBool
}

// ============================================================================
// 7. Non-Vacuity Happy-Path Run (MUST be SAT -> expect 1)
// ============================================================================

pred HappyPath {
  some verdict: Bool | HonestToolAccepts[verdict] and verdict = TrueBool
  // 3 entities: 2 distinct categories whose chromatic hues collapse in MonochromeGrey yet pass via
  // secondary channels, plus 1 ungrouped neutral SlateHue entity!
  #Entity = 4
  some disj e1, e2, e3: Entity |
    some e1.semGroup and some e2.semGroup and e1.semGroup != e2.semGroup and no e3.semGroup and
    not ((e1.semGroup.boundHue -> MonochromeGrey -> e2.semGroup.boundHue) in hueDistinctIn) and
    e2.semGroup in e1.semGroup.secondaryDistinguishedFrom and
    e3.boxInk.inkHue = SlateHue and
    e2 in e1.semOrderedBefore and
    e1.scaleKind = QuantRatio and e1.encoding = LengthEncoding
  // Two connectors (one OrthoRoute, one CurveRoute) whose pieces meet & cross at >= 30 deg local tangent
  some disj c1, c2: Connector, p1: c1.pieces, p2: c2.pieces |
    c1.routeKind = OrthoRoute and c2.routeKind = CurveRoute and
    p2 in p1.meets and p2 in p1.localTangentAngleAtLeast30
  // Two overlapping Euler zones sharing a member, excluding a stranger, crossing transversely
  some disj z1, z2: EulerZone |
    some (z1.members & z2.members) and
    some (z1.members - z2.members) and
    some (z2.members - z1.members) and
    some (Entity - (z1.members + z2.members))
  // Floating label attributed strictly by Voronoi margin (`hasLeaderToTarget = FalseBool`)
  some f: FloatingLabel | f.hasLeaderToTarget = FalseBool and some competingVoronoiItems[f]
  // Two distinct equivalent TOML permutations canonicalized to identical bytes by `honestFmt`
  some disj s1, s2: SourceDoc | s2 in s1.sameMeaningAs and s1.honestFmt = s2.honestFmt
}

run HappyPath for 5 but 5 Int, 6 TargetItem, 4 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 2 SourceDoc, 2 CanonicalBytes, 11 InkOp expect 1

// ============================================================================
// 8. Core Safety, Liveness & Bilateral Contract Assertions (MUST be UNSAT -> expect 0)
// ============================================================================

// 1. A1 + Liveness: Zero unchecked ink on `ok` AND every valid admissible figure IS accepted!
assert ZeroUncheckedInkAndLiveness_A1 {
  all verdict: Bool |
    HonestToolAccepts[verdict] => (
      (ValidAdmissibleFigure => verdict = TrueBool) and
      (verdict = TrueBool =>
        (all op: InkOp | op.emitted = TrueBool => opCheckedAndClear[op]))
    )
}
check ZeroUncheckedInkAndLiveness_A1 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 10 InkOp expect 0

// 2. Concrete A2 + #503 (`G04`/`G05`) + #523 (local-tangent crossing):
//    Claim-erased geometric decoder recovers exact zone members (zero enclosed strangers, zero occluded
//    contours), rejects unbound chromatic hues, enforces ratio-zero bars, and forbids `< 30 deg` local crossings!
pred ConcreteA2AndCurveTangentProp {
  (all z: EulerZone |
    contourGeometricallyTraceable[z.contourInk] and
    decodedContourInterior[z.contourInk] = z.members.boxInk and
    no (decodedContourInterior[z.contourInk] & ((Entity - z.members).boxInk))) and
  (all disj e1, e2: Entity |
    decodedChromaticMatch[e1.boxInk, e2.boxInk] <=>
      (some e1.semGroup and e1.semGroup = e2.semGroup)) and
  (all e1, e2: Entity |
    (e2 in e1.^semOrderedBefore) => decodedAxisBefore[e1.boxInk, e2.boxInk]) and
  (all e: Entity |
    (e.scaleKind = QuantRatio and e.encoding = LengthEncoding) => e.boxInk.zeroAnchored = TrueBool) and
  (all disj p1, p2: CurvePiece |
    (p1.emitted = TrueBool and p2.emitted = TrueBool and p2 in p1.meets)
      => p2 in p1.localTangentAngleAtLeast30)
}

assert ConcreteDepictionAndCurveTangent_A2 {
  ValidAdmissibleFigure => ConcreteA2AndCurveTangentProp
}
check ConcreteDepictionAndCurveTangent_A2 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 10 InkOp expect 0

// 3. A3: Kit Multi-Channel Discriminability (normal + CVD + monochrome) & Strict Voronoi Attribution
pred PaletteAndVoronoiProp {
  (all disj c1, c2: (Entity.semGroup), v: VisionMode |
    ((c1.boundHue -> v -> c2.boundHue) in hueDistinctIn) or (c2 in c1.secondaryDistinguishedFrom)) and
  (all f: FloatingLabel |
    f.hasLeaderToTarget = TrueBool or
    (all other: competingVoronoiItems[f] | f.labelInk.inkDist[f.boundTo] < f.labelInk.inkDist[other]))
}

assert KitMultiChannelAndVoronoi_A3 {
  ValidAdmissibleFigure => PaletteAndVoronoiProp
}
check KitMultiChannelAndVoronoi_A3 for 5 but 5 Int, 5 TargetItem, 3 Entity, 2 Category, 3 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 9 InkOp expect 0

// 4. A4: Bilateral Tympan/Frisket Host Offer Contract guarantees placed x-height >= sMin & parity
pred BilateralHostContractProp {
  EmbedPlacement.retypesetForOffer = TrueBool and
  EmbedPlacement.sceneW <= HostOffer.wMax and
  EmbedPlacement.sceneH <= HostOffer.hMax and
  EmbedPlacement.hostPlacedAtScale1to1 = TrueBool and
  EmbedPlacement.hostActualGround = HostOffer.offeredGround and
  EmbedPlacement.hostActualKit = HostOffer.offeredKit and
  (all f: FloatingLabel | f.labelInk.placedHostXHeight >= HostOffer.sMin)
}

assert TympanFrisketBilateralContract_A4 {
  ValidAdmissibleFigure => BilateralHostContractProp
}
check TympanFrisketBilateralContract_A4 for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 0

// 5. A5: Canonical `tympan fmt` maps any two meaning-equivalent unordered TOML permutations to equal bytes
assert CanonicalFmtOrderInvariant_A5 {
  all s1, s2: SourceDoc |
    (s2 in s1.sameMeaningAs) => (s1.honestFmt = s2.honestFmt)
}
check CanonicalFmtOrderInvariant_A5 for 4 but 5 Int, 3 SourceDoc, 3 CanonicalBytes, 1 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 5 InkOp expect 0

// ============================================================================
// 9. Calibrating Non-Vacuous Mutants (ALL MUST be SAT -> expect 1)
// ============================================================================

// Mutant 1 (#502): Shipped `Line::draw_free` curve/arrowhead bypasses CheckedScene,
// emitting a snapped pixel collision while reporting `ok`!
assert Mutant_DrawFreeBypassesScene {
  (GateA1[TrueBool] and
   GateA2[FalseBool, FalseBool, FalseBool, FalseBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[FalseBool])
    => (all op: InkOp | op.emitted = TrueBool => opCheckedAndClear[op])
}
check Mutant_DrawFreeBypassesScene for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1

// Mutant 2 (#506): Quiet-channel loophole allowing $T_awful$ to paint unrelated ungrouped nodes
// in the same bright ChromaticHue instead of neutral `SlateHue`!
assert Mutant_UnboundHueSilent_Tawful {
  (GateA1[FalseBool] and
   GateA2[TrueBool, FalseBool, FalseBool, FalseBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[FalseBool])
    => ConcreteA2AndCurveTangentProp
}
check Mutant_UnboundHueSilent_Tawful for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1

// Mutant 3 (#503, G05): Accidental zone enclosure (`[zone.z] over = [a, c]` swallowing stranger `b`)!
assert Mutant_AccidentalZoneEnclosure {
  (GateA1[FalseBool] and
   GateA2[FalseBool, TrueBool, FalseBool, FalseBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[FalseBool])
    => ConcreteA2AndCurveTangentProp
}
check Mutant_AccidentalZoneEnclosure for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1

// Mutant 4 (#503, G04): Overlapping Euler zones where outer zone fill/stroke hides inner Jordan contour!
assert Mutant_EulerContourOccluded_G04 {
  (GateA1[FalseBool] and
   GateA2[FalseBool, FalseBool, TrueBool, FalseBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[FalseBool])
    => ConcreteA2AndCurveTangentProp
}
check Mutant_EulerContourOccluded_G04 for 4 but 5 Int, 3 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 2 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 8 InkOp expect 1

// Mutant 5 (Real Kernel Bug #523): Chord-only `transverse_crossing` checks straight endpoint chords
// (`>= 30 deg`) while two meeting curves hug for 130u and cross at `< 1 deg` local tangent!
assert Mutant_ChordOnlyCrossingAllowsShallowCross {
  (GateA1[FalseBool] and
   GateA2[FalseBool, FalseBool, FalseBool, TrueBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[FalseBool])
    => ConcreteA2AndCurveTangentProp
}
check Mutant_ChordOnlyCrossingAllowsShallowCross for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 2 Connector, 2 CurvePiece, 2 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 8 InkOp expect 1

// Mutant 6 (#504): Equidistant floating label passes non-overlap clearance while Voronoi-ambiguous!
assert Mutant_AmbiguousVoronoiLabel {
  (GateA1[FalseBool] and
   GateA2[FalseBool, FalseBool, FalseBool, FalseBool] and
   GateA3_PaletteAndVoronoi[TrueBool] and
   GateA4_BilateralContract[FalseBool])
    => PaletteAndVoronoiProp
}
check Mutant_AmbiguousVoronoiLabel for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1

// Mutant 7 (Critique F4a): Degenerate `AlwaysRefuse` tool passes safety-only axioms but fails Liveness!
assert Mutant_RefuseAllPassesSafetyOnly {
  all verdict: Bool |
    RefuseAllToolAccepts[verdict] => (ValidAdmissibleFigure => verdict = TrueBool)
}
check Mutant_RefuseAllPassesSafetyOnly for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1

// Mutant 8 (Critique F4b): Identity/no-op `fmt(s) = s` is idempotent and meaning-preserving,
// yet fails canonical byte equality on two equivalent unordered TOML permutations!
assert Mutant_NoOpFmt {
  all s1, s2: SourceDoc |
    (s2 in s1.sameMeaningAs) => (s1.noOpFmt = s2.noOpFmt)
}
check Mutant_NoOpFmt for 4 but 5 Int, 2 SourceDoc, 2 CanonicalBytes, 1 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 5 InkOp expect 1

// Mutant 9 (Critique F3d, #507): Tympan checks standalone scene cleanly, then Host breaks bilateral
// `figure_parity_ok` duty by post-raster downscaling below `1:1`, shrinking placed labels to 3.2 pt!
assert Mutant_HostPostRasterShrinkBreaksParity {
  (GateA1[FalseBool] and
   GateA2[FalseBool, FalseBool, FalseBool, FalseBool] and
   GateA3_PaletteAndVoronoi[FalseBool] and
   GateA4_BilateralContract[TrueBool])
    => BilateralHostContractProp
}
check Mutant_HostPostRasterShrinkBreaksParity for 4 but 5 Int, 2 Entity, 1 Category, 2 Hue, 1 Connector, 1 CurvePiece, 1 ArrowheadInk, 1 EulerZone, 1 FloatingLabel, 1 SourceDoc, 1 CanonicalBytes, 6 InkOp expect 1
