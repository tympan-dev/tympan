/*
 * TympanPercept.als: does a reader of an accepted figure read what the source says?
 *
 * WHAT THIS IS EVIDENCE FOR. That the gates below, taken together and up to the scope of each check,
 * let no figure through that is misread in the ways the laws name, and do not refuse a figure that is
 * laid out with room. That is a statement about a design. It bears on one clause of the charter, the
 * false `ok` of objective 4.1, and on the stronger goal of 4.2, for box diagrams alone.
 *
 * WHAT IT IS NOT EVIDENCE FOR. Nothing here is about the program. Five of the twelve gates are not
 * in the code (zones #503, attribution #504, kit looks #494, the offer #507) or only in part there
 * (`Cross`: #542). No verb is modelled, no file, no `[[allow]]`, no failed run: the rest of 4.1 is
 * open (#539). Nothing is said of ignored keys (4.2), closure (4.3, #538), the class of figures (4.4,
 * #518) or running a verb twice (4.5, #537). There are no charts, sequences, timelines, tables, slots,
 * containers, frames or markers. A formatter was modelled here once (`A5`): it was a definition that
 * agreed with itself, about a command that does not exist (#512), and is gone.
 *
 * Three vocabularies, and the laws cross between them:
 *
 *   1. MEANING  Entity, Category, Zone, Connector, Note: what the source states.
 *   2. SCENE    Item and its kinds, with claims (`from`, `to`, `holds`, `of`, `look`) and rounded
 *      and INK  rectangles: what the kernel is given. Ink and its kinds: what is painted, as
 *               extents, points, hues, signs and paint order. Ink does not say what it means.
 *   3. READER   the `read*` functions. They are of ink alone: none of them mentions the meaning, an
 *               item, a claim or `Layout`, and none uses the geometry of the gates.
 *
 * What is taken of the tool, the source and the host is a member of `Assumption`, so that it can be
 * taken away: a `Limit_*` run shows an accepted figure that is then misread. What is not in that list
 * and not a gate is the adversary's: where things are, what is painted besides the items, which hues a
 * vision cannot part, the paint order, where lines bend into each other, what the host does.
 *
 * Commands. `check A*` are the laws. For each, `Case_*` is a figure at the same scope that meets its
 * condition and has in it what it protects, and `Breach_*` one in which the gate it is about refuses,
 * all others are content, and the conclusion fails. `Accepts*` and `Reads*` are accepted figures of
 * other shapes, `Misread*` and `RefusedNoRoom` figures that a gate refuses, `Limit_*` what is accepted
 * and misread. controls.py puts repaired defects back and asks the check that has to see each.
 *
 * What the reading does not look at, function by function:
 *   readBuried        fills only: what a head or another stroke hides. Hidden in part is hidden.
 *   readOverwritten   the border of a zone over words (`Limit_BorderOnWords`), and contrast
 *   readOverlaid      a line along the border of its own box
 *   readBoxes         the outline's shape, and whether the words fit the type
 *   readBefore        orders that are seen and not stated (`Limit_UnstatedOrder`); rows
 *   readContours      notched contours, and a border that a line or a box crosses
 *   readEdge, goesOn  tails, dashes, colours and gaps of lines; whether a bend is smooth
 *   forks             lines that slant or bend
 *   readLabel*        leaders; anything more than four steps away
 *   readGroups        contrast, and looks that differ by other things than hue and one sign
 *   shownIllegible    type and ground alone, each against one threshold, which the gate shares
 * The hues a vision cannot part and those a ground swallows are one relation for the gates and for the
 * reader: a wrong measurement of either is not seen here.
 *
 * Geometry. `Pos` is a step along either axis. A rectangle is a set of columns and a set of rows.
 * Enclosure, overlap, distance, hidden and coinciding borders are computed from these, and so is
 * whether two flat lines lie on each other. For lines that slant or bend the angle is not in the grid:
 * the picture has it (`merges`), and the kernel's test for it is assumed right (`BendsMeasured`).
 *
 * One raster. The scene is checked on the exact grid and again on every pixel grid, curves included
 * (tympan-export/src/snapdraw/curved.rs). No law and no gate compares two rasters: in a figure with
 * two, leaving one out keeps every gate and every reading of the other. So a counterexample with two
 * rasters gives one with one, and the checks have one; the accepted figures are drawn on two.
 *
 * Run: python3 models/relational/calibrate.py
 */
module TympanPercept

open util/ordering[Pos] as pos

// ================================================================================================
// Grid
// ================================================================================================

sig Pos {}

// The grid a figure is drawn on: the exact one, and one for each pixel size it is snapped to. No
// law and no gate compares two of them, so a check needs only one.
sig Raster {}

// --- The geometry of the gates.

// A run of steps with one more at each end.
fun wide[s: set Pos]: set Pos { s + s.(pos/next) + s.(pos/prev) }

// Without its first and its last step.
fun inner[s: set Pos]: set Pos { s & (pos/next).s & (pos/prev).s }

// The first and the last step: where the sides of a rectangle are.
fun sides[s: set Pos]: set Pos { s - inner[s] }

// All steps from the first to the last of `s`.
fun span[s: set Pos]: set Pos { s.*(pos/next) & s.*(pos/prev) }

// --- The geometry of the reader, and of the figures that have to be accepted. It is said again in
// other words on purpose: a fault in one of the functions above must not move a statement with it.

// `s` and the steps beside it.
fun about[s: set Pos]: set Pos { { p: Pos | some q: s | p = q or p in pos/next[q] or q in pos/next[p] } }

// Strictly between two steps of `s`.
fun within[s: set Pos]: set Pos { { p: Pos | some a, b: s | pos/lt[a, p] and pos/lt[p, b] } }

// The steps of `s` with none of `s` on one side.
fun rim[s: set Pos]: set Pos { s - within[s] }

// Two steps beside each other.
pred stretch[s: set Pos] { some p: s | some pos/next[p] & s }

// ================================================================================================
// What is taken and checked by nothing
// ================================================================================================

// Each has a fate: granted by something cited, a control that runs, or a limit that is stated. The
// table of them is in the world model RFC.
abstract sig Assumption {}
one sig
  OneItemEach,     // every thing of the source has one item, and every item is of one thing
  TrueClaims,      // what the checker is told is what the source says
  OwnLooks,        // each category has a look of its own, and not the neutral one
  AllPainted,      // every box, zone and note has its ink (#543)
  FullSize,        // paint fills its rectangle to within a step, and the words of a box stand on it
  OwnWords,        // the words painted are the source's
  OwnColours,      // hue and sign are those of the look
  LinesOverBoxes,  // a line and its head are painted after every box
  BendsMeasured,   // the angle test misses no meeting of lines that slant or bend
  UniqueWords,     // no two things of the source have the same words (#544)
  FloorIsLegible,  // what the kit calls the least type size can be read
  HostAsOffered    // the host shows the picture at its own size on the ground that it named (#507)
extends Assumption {}

// Those that hold. Most asserts are of figures in which all do; the others name what they need.
sig Taken in Assumption {}

pred Honest { Assumption in Taken }

// ================================================================================================
// 1. Meaning
// ================================================================================================

sig Word {}
sig Category {}

sig Entity {
  name: one Word,
  group: lone Category,
  ahead: set Entity
}

sig Zone { members: some Entity }

// `src = dst` is a self-loop (T06); two connectors may join the same pair, either way round.
sig Connector { src, dst: one Entity }

// A floating label.
sig Note {
  says: one Word,
  about: one (Entity + Connector)
}

fact DistinctWords {
  // A reader knows things by their words. No rule asks it of the source (#544).
  UniqueWords in Taken => all w: Word | lone (name.w + says.w)
}

// ================================================================================================
// 2a. Ink: what is painted. Any of it may be there without an item.
// ================================================================================================

abstract sig Ink {
  x, y: Raster -> some Pos,
  z: one Pos,
  hue: one Hue
}

// What has words on it, and where on it they are.
abstract sig Written extends Ink {
  word: one Word,
  size: one Pos,
  wx, wy: Raster -> some Pos
}
sig BoxInk extends Written { sign: lone Sign }
sig TextInk extends Written {}

fact TextIsItsWords { all t: TextInk | t.wx = t.x and t.wy = t.y }

// The region a zone's contour bounds; its border is on the sides.
sig ZoneInk extends Ink {}

// A point of the paper: one atom for each place, so that ends which coincide have the same one.
sig Spot { col, row: one Pos }
fact OneSpotToAPlace { all disj s, t: Spot | s.col != t.col or s.row != t.row }

// One segment or curve piece. Which end is its start is not visible.
sig Piece extends Ink {
  start, end: Raster -> one Spot,
  // For two lines that slant or bend the grid has no angle. Here they run into each other at less
  // than 30 degrees somewhere (#523): a fact of the picture, which the adversary chooses. Of flat
  // lines this is computed: `alongFlat` for the gate and `liesAlong` for the reader.
  merges: Raster -> Piece,
  // And here the kernel's angle test says so.
  measured: Raster -> Piece
}

sig HeadInk extends Ink { tip: Raster -> one Spot }

// Fills that hide what was painted before them. Strokes and heads are not among them: what a head
// hides is a limit of the model.
sig Opaque in BoxInk + ZoneInk + TextInk {}

fact InkReachesItsEnds {
  all p: Piece, r: Raster | span[p.(start + end)[r].col] in p.x[r]
  all p: Piece, r: Raster | span[p.(start + end)[r].row] in p.y[r]
  all h: HeadInk, r: Raster | h.tip[r].col in h.x[r] and h.tip[r].row in h.y[r]
}

fact AngleTest {
  BendsMeasured in Taken => merges in measured
}

// ================================================================================================
// Medium: colours, eyes, and what the host offers and does
// ================================================================================================

abstract sig Vision {}
one sig NormalVision, Dichromacy, Monochrome extends Vision {}

sig Hue { blends: Vision -> Hue }
one sig Slate extends Hue {}

// A cue that is not a hue: a badge, a dash, a marker.
sig Sign {}

sig Ground { swallows: set Hue }

one sig Offer {
  right, below: one Pos,
  least: one Pos,
  ground: one Ground
}

one sig Host {
  // Where the host's own scaling puts each length. Any map: a distorting host is one too.
  scale: Pos -> one Pos,
  ground: one Ground
}

one sig Eye { least: one Pos }

// ================================================================================================
// 2b. Scene: items, their claims and their rectangles
// ================================================================================================

abstract sig Item { rx, ry: Raster -> some Pos }

sig Look {
  lookHue: one Hue,
  lookSign: lone Sign
}
one sig Plain extends Look {}

sig BoxItem extends Item {
  ink: disj lone BoxInk,
  look: one Look,
  precedes: set BoxItem,
  // The room its words are checked in: an item of its own in the kernel, whose parent is the box.
  tx, ty: Raster -> some Pos
}

sig ZoneItem extends Item {
  ink: disj lone ZoneInk,
  holds: set BoxItem
}

sig TextItem extends Item {
  ink: disj lone TextInk,
  of: one (BoxItem + Curve)
}

fun paint: Item -> Ink { (BoxItem <: ink) + (ZoneItem <: ink) + (TextItem <: ink) }

// tympan_kernel::scene::Curve, and a route of segments. Its pieces are listed from `initial` on.
sig Curve {
  from, to: one BoxItem,
  initial: disj lone Piece,
  head: disj lone HeadInk
}
one sig Pieces { next_piece: Piece lone -> lone Piece }

fun pieces: Curve -> Piece { initial.*(Pieces.next_piece) }
fun final: Curve -> Piece { pieces :> (Piece - Pieces.next_piece.Piece) }

fact RectanglesHaveNoHoles {
  all i: Item, r: Raster | span[i.rx[r]] in i.rx[r] and span[i.ry[r]] in i.ry[r]
}

// ================================================================================================
// The honest tool: meaning to claims, claims to paint. Not that the paint is well placed.
// ================================================================================================

one sig Layout {
  box: Entity -> BoxItem,
  band: Zone -> ZoneItem,
  curve: Connector -> Curve,
  text: Note -> TextItem
}

one sig Kit {
  look: Category -> Look,
  floor: one Pos
}

fact ToolLaysOut {
  OneItemEach in Taken => {
    Layout.box in Entity one -> one BoxItem
    Layout.band in Zone one -> one ZoneItem
    Layout.curve in Connector one -> one Curve
    Layout.text in Note one -> one TextItem
  }
  OwnLooks in Taken => {
    Kit.look in Category lone -> one (Look - Plain)
    Plain.lookHue = Slate and no Plain.lookSign
  }
}

fact ToolClaims {
  TrueClaims in Taken => {
    // Of a thing that has an item: that each has one is another assumption.
    all c: Connector | Layout.curve[c].from in Layout.box[c.src]
    all c: Connector | Layout.curve[c].to in Layout.box[c.dst]
    all n: Zone | some Layout.band[n] => Layout.band[n].holds = Layout.box[n.members]
    all n: Note | Layout.text[n].of in Layout.box[n.about] + Layout.curve[n.about]
    all e: Entity | some Layout.box[e] => Layout.box[e].precedes = Layout.box[e.ahead]
    all e: Entity | some e.group => Layout.box[e].look in Kit.look[e.group]
    all e: Entity | no e.group => Layout.box[e].look in Plain
  }
}

// covered.rs finds paint without an item. Nothing finds an item without paint.
fact ToolPaintsAll {
  AllPainted in Taken => all i: Item | some i.paint
}

fact ToolPaints {
  OwnWords in Taken => {
    all e: Entity | Layout.box[e].ink.word in e.name
    all n: Note | Layout.text[n].ink.word in n.says
  }
  OwnColours in Taken => {
    all i: BoxItem & paint.Ink | i.ink.hue = i.look.lookHue
    all i: BoxItem & paint.Ink | i.ink.sign = i.look.lookSign
  }
}

// Rectangles are rounded outward, and by no more than a step on each side (hard rule 2). covered.rs
// checks that paint is inside its rectangle, and not this.
fact ToolRounds {
  FullSize in Taken => {
    all i: paint.Ink, r: Raster | inner[i.rx[r]] in i.paint.x[r]
    all i: paint.Ink, r: Raster | inner[i.ry[r]] in i.paint.y[r]
    // And where a step is missing there are no words.
    all i: BoxItem & paint.Ink, r: Raster | i.tx[r] in i.ink.x[r]
    all i: BoxItem & paint.Ink, r: Raster | i.ty[r] in i.ink.y[r]
  }
}

// The drawing lists lines after boxes. covered.rs does not look at the order of its entries.
fact ToolOrders {
  LinesOverBoxes in Taken => all b: BoxInk, k: Piece + HeadInk | k.z in b.z.^(pos/next)
}

fact FloorAndHost {
  FloorIsLegible in Taken => Eye.least in Kit.floor.*(pos/prev)
  HostAsOffered in Taken => Host.scale = (Pos <: iden) and Host.ground = Offer.ground
}

// ================================================================================================
// The gates. They compare claims with rectangles and points, on every raster.
// ================================================================================================

// Whether rectangles or strokes meet.
pred meet[ax, ay, bx, by: set Pos] { some ax & bx and some ay & by }

fun page_x: set Pos { Offer.right.*(pos/prev) }
fun page_y: set Pos { Offer.below.*(pos/prev) }

// The points of an outline.
fun outline[i: BoxItem, r: Raster]: set Spot {
  (col.(i.rx[r]) & row.(i.ry[r])) - (col.(inner[i.rx[r]]) & row.(inner[i.ry[r]]))
}

// I001 (covered.rs): nothing is painted outside what was checked for it. Zones from #503.
pred GateCovered {
  BoxInk in BoxItem.ink
  ZoneInk in ZoneItem.ink
  TextInk in TextItem.ink
  Piece in Curve.pieces
  HeadInk in Curve.head
  all i: Item, r: Raster | i.paint.x[r] in i.rx[r]
  all i: Item, r: Raster | i.paint.y[r] in i.ry[r]
  all i: BoxItem, r: Raster | i.ink.wx[r] in i.tx[r] and i.ink.wy[r] in i.ty[r]
}

// G001: nothing leaves the canvas.
pred GateCanvas {
  all i: Item, r: Raster | i.rx[r] in page_x and i.ry[r] in page_y
  all k: Curve.(pieces + head), r: Raster | k.x[r] in page_x and k.y[r] in page_y
}

// G002 of the words of a box, and G008 of a box's own words: they are in it, and no line is on them.
// The kernel holds them within its border, which is thinner than a step here (`FullSize`).
pred GateWords {
  all i: BoxItem, r: Raster | i.tx[r] in i.rx[r] and i.ty[r] in i.ry[r]
  all i: BoxItem, k: Curve.(pieces + head), r: Raster | not meet[i.tx[r], i.ty[r], k.x[r], k.y[r]]
}

// G003, G004, G005, G008: boxes keep a clearance; a label keeps off boxes, lines and labels.
pred GateClear {
  all disj i, j: BoxItem, r: Raster | not meet[wide[i.rx[r]], wide[i.ry[r]], j.rx[r], j.ry[r]]
  all t: TextItem, i: BoxItem, r: Raster | not meet[wide[t.rx[r]], wide[t.ry[r]], i.rx[r], i.ry[r]]
  all disj t, u: TextItem, r: Raster | not meet[wide[t.rx[r]], wide[t.ry[r]], u.rx[r], u.ry[r]]
  all t: TextItem, k: Curve.(pieces + head), r: Raster | not meet[wide[t.rx[r]], wide[t.ry[r]], k.x[r], k.y[r]]
}

// Tracks: what is stated to come before ends before the other begins.
pred GateTracks {
  all i: BoxItem, j: i.precedes, r: Raster | no j.rx[r] & i.rx[r].*(pos/prev)
}

// G009: a line is one chain from the outline of `from` to the outline of `to`, head at the end, and a
// flat part of it does not run back along itself or end on its own middle.
pred GateChain {
  all c: Curve, r: Raster | c.initial.start[r] in outline[c.from, r]
  all c: Curve, r: Raster | some c.final.end[r] & outline[c.to, r]
  all c: Curve, p: c.pieces, q: p.(Pieces.next_piece), r: Raster | p.end[r] = q.start[r]
  all c: Curve, r: Raster | c.head.tip[r] = c.final.end[r]
  all c: Curve, disj p, q: c.pieces, r: Raster | not alongFlat[p, q, r]
  all c: Curve, disj p, q: c.pieces, r: Raster | no s: p.(start + end)[r] | onFlat[s, q, r]
}

// G006: a line keeps off foreign boxes, does not enter its own, and does not come back to them.
pred GateThrough {
  all c: Curve, i: BoxItem - c.(from + to), k: c.(pieces + head), r: Raster |
    not meet[wide[i.rx[r]], wide[i.ry[r]], k.x[r], k.y[r]]
  all c: Curve, i: c.(from + to), k: c.(pieces + head), r: Raster |
    not meet[inner[i.rx[r]], inner[i.ry[r]], k.x[r], k.y[r]]
  all c: Curve, i: c.(from + to), p: c.pieces - c.final, r: Raster |
    not (p.end[r].col in wide[i.rx[r]] and p.end[r].row in wide[i.ry[r]])
}

// Two flat lines in one row or one column, with more than one step in common.
pred alongFlat[p, q: Piece, r: Raster] {
  (one p.y[r] and p.y[r] = q.y[r] and not lone p.x[r] & q.x[r]) or
  (one p.x[r] and p.x[r] = q.x[r] and not lone p.y[r] & q.y[r])
}

// A point on a flat line and at neither of its ends.
pred onFlat[s: Spot, q: Piece, r: Raster] {
  one q.x[r] or one q.y[r]
  s.col in q.x[r] and s.row in q.y[r] and s not in q.(start + end)[r]
}

// G007: lines cross at 30 degrees or more (#523), go on past each other, and have no joint there.
pred GateCross {
  all disj c, d: Curve, r: Raster | no c.pieces.measured[r] & d.pieces
  all disj c, d: Curve, p: c.pieces, q: d.pieces, r: Raster | not alongFlat[p, q, r]
  all disj c, d: Curve, p: c.pieces, q: d.pieces, r: Raster | no s: p.(start + end)[r] | onFlat[s, q, r]
  all disj c, d: Curve, p: c.pieces - c.final, q: d.pieces, r: Raster |
    no p.end[r] & (q.start[r] + q.end[r])
  // Lines may share one contact, not both: one could hide the other all the way.
  all disj c, d: Curve, r: Raster | c.initial.start[r] != d.initial.start[r] or c.final.end[r] != d.final.end[r]
  // No line starts where a head lands (#542). The kernel has no such rule.
  all c, d: Curve, r: Raster | c.initial.start[r] != d.final.end[r]
}

// G004 and G005 of zones (#503): not in the code yet.
pred GateZones {
  all n: ZoneItem, i: n.holds, r: Raster | i.rx[r] in inner[inner[n.rx[r]]] and i.ry[r] in inner[inner[n.ry[r]]]
  all n: ZoneItem, i: BoxItem - n.holds, r: Raster | not meet[wide[n.rx[r]], wide[n.ry[r]], i.rx[r], i.ry[r]]
  // Borders do not run along each other: crossing ones cross.
  all disj n, m: ZoneItem, r: Raster |
    not meet[wide[wide[sides[n.rx[r]]]], n.ry[r], sides[m.rx[r]], m.ry[r]] and
    not meet[n.rx[r], wide[wide[sides[n.ry[r]]]], m.rx[r], sides[m.ry[r]]]
  // A zone is painted before everything that is not one, and hides no border of another.
  all n: ZoneItem, k: Ink - ZoneInk | n.ink.z in k.z.^(pos/prev)
  all disj n, m: ZoneItem, r: Raster |
    (n.ink in Opaque and m.ink.z in n.ink.z.*(pos/prev) and meet[n.rx[r], n.ry[r], m.rx[r], m.ry[r]])
      => (n.rx[r] in inner[inner[m.rx[r]]] and n.ry[r] in inner[inner[m.ry[r]]])
}

fun near2[t: TextItem, r: Raster]: set BoxItem + Piece {
  { i: BoxItem | meet[wide[wide[t.rx[r]]], wide[wide[t.ry[r]]], i.rx[r], i.ry[r]] } +
  { p: Piece | meet[wide[wide[t.rx[r]]], wide[wide[t.ry[r]]], p.x[r], p.y[r]] }
}

fun near4[t: TextItem, r: Raster]: set BoxItem + Piece {
  { i: BoxItem | meet[wide[wide[wide[wide[t.rx[r]]]]], wide[wide[wide[wide[t.ry[r]]]]], i.rx[r], i.ry[r]] } +
  { p: Piece | meet[wide[wide[wide[wide[t.rx[r]]]]], wide[wide[wide[wide[t.ry[r]]]]], p.x[r], p.y[r]] }
}

// Attribution (#504), not in the code yet: the target is within 2 steps and everything else more than 2 further off.
pred GateAttribution {
  all t: TextItem, r: Raster | some (t.of + t.of.pieces) & near2[t, r]
  all t: TextItem, r: Raster | near4[t, r] in t.of + t.of.pieces + t.of.(from + to)
  // The boxes at the ends of the line it is of are not rivals, but they are not nearer either. #504
  // asks for a relative rule, weaker than this one.
  all t: TextItem, r: Raster | no t.of.(from + to) & near2[t, r]
}

fun apart[v: Vision]: Hue -> Hue { { g, h: Hue | g != h and h not in g.blends[v] and g not in h.blends[v] } }

// Kit checks (#494), not in the code yet: of the looks a figure uses and of the neutral one.
pred GateKit {
  all disj l, m: BoxItem.look + Plain | l.lookHue -> m.lookHue in apart[NormalVision]
  all disj l, m: BoxItem.look + Plain, v: Dichromacy + Monochrome |
    l.lookHue -> m.lookHue in apart[v] or l.lookSign != m.lookSign
}

// Type and ground, against what the host offers (#507). The code has G011 for a declared print size
// and measures contrast against the kit's own paper; it takes no offer from a host.
pred GateOffer {
  // An offer below the kit's own floor is refused.
  Kit.floor in Offer.least.*(pos/prev)
  all k: Written | Offer.least in k.size.*(pos/prev)
  no Ink.hue & Offer.ground.swallows
}

// The gates by name, and those that refuse the figure. The report says ok when there is none. Nothing
// here looks at whether an item has its ink, its size or its words.
abstract sig Gate {}
one sig Covered, Canvas, Words, Clear, Tracks, Chain, Through, Cross, Zones, Attribution, Looks, Offers extends Gate {}

fun refusing: set Gate {
  { g: Covered | not GateCovered } + { g: Canvas | not GateCanvas } + { g: Words | not GateWords } +
  { g: Clear | not GateClear } + { g: Tracks | not GateTracks } + { g: Chain | not GateChain } +
  { g: Through | not GateThrough } + { g: Cross | not GateCross } + { g: Zones | not GateZones } +
  { g: Attribution | not GateAttribution } + { g: Looks | not GateKit } + { g: Offers | not GateOffer }
}

lone sig Ok {}
fact Report { some Ok <=> no refusing }

// ================================================================================================
// 3. The reader: functions of ink
// ================================================================================================

// --- what shows

fun overlap[r: Raster]: Ink -> Ink {
  { i, j: Ink | some i.x[r] & j.x[r] and some i.y[r] & j.y[r] }
}

// Ink with a later fill on some of it. Painted at the same place in the order, it is in doubt.
fun readBuried[r: Raster]: set Ink {
  { k: Ink | some f: Opaque - k | f in k.(overlap[r]) and not pos/lt[f.z, k.z] }
}

// Words with other ink on them, a zone's ground apart.
fun readOverwritten[r: Raster]: set Written {
  { t: Written | some k: Ink - ZoneInk - t | some t.wx[r] & k.x[r] and some t.wy[r] & k.y[r] }
}

// Boxes on boxes, and lines through the inside of a box.
fun readOverlaid[r: Raster]: set Ink {
  { i: BoxInk | some i.(overlap[r]) & BoxInk - i } +
  { k: Piece + HeadInk | some i: BoxInk | some within[i.x[r]] & k.x[r] and some within[i.y[r]] & k.y[r] }
}

// --- boxes and order

// Boxes whose words are on them, and can be made out.
fun readBoxes[r: Raster]: set BoxInk {
  { i: BoxInk - readBuried[r] - readOverwritten[r] - readOverlaid[r] | i.wx[r] in i.x[r] and i.wy[r] in i.y[r] }
}

fun readBefore[r: Raster]: Word -> Word {
  { u, w: Word | some i, j: readBoxes[r] | i.word = u and j.word = w and all p: i.x[r], q: j.x[r] | pos/lt[p, q] }
}

// --- zones

// Contours with no stretch of border under a later fill.
fun readContours[r: Raster]: set ZoneInk {
  { k: ZoneInk | no m: (BoxInk + ZoneInk) & Opaque - k |
      not pos/lt[m.z, k.z] and m in k.(overlap[r]) and
      not (m.x[r] in within[k.x[r]] and m.y[r] in within[k.y[r]]) }
}

// Two borders that share a stretch are one line to the eye.
fun blurred[r: Raster]: ZoneInk -> ZoneInk {
  { j, k: ZoneInk |
      (some rim[j.x[r]] & rim[k.x[r]] and some j.y[r] & k.y[r]) or
      (some rim[j.y[r]] & rim[k.y[r]] and some j.x[r] & k.x[r]) }
}

// What is surely in a contour, and what may be: the same, when there is no doubt.
fun readSurelyIn[k: ZoneInk, r: Raster]: set Word {
  { b: BoxInk | all j: k.*(blurred[r]) | b.x[r] in j.x[r] and b.y[r] in j.y[r] }.word
}
fun readMaybeIn[k: ZoneInk, r: Raster]: set Word {
  { b: BoxInk | some k.*(blurred[r]) & b.(overlap[r]) }.word
}

// --- lines

// Lines and heads of which no step is under a fill, where lines end, where heads point, and where a
// line has arrived: within a step of a box.
fun lines[r: Raster]: set Piece { Piece - readBuried[r] }
fun ends[ps: set Piece, r: Raster]: set Spot { ps.(start + end)[r] }
fun tips[r: Raster]: set Spot { (HeadInk - readBuried[r]).tip[r] }
fun at[i: BoxInk, r: Raster]: set Spot { col.(about[i.x[r]]) & row.(about[i.y[r]]) }
fun atBoxes[r: Raster]: set Spot { { s: Spot | some i: BoxInk | s in at[i, r] } }

// Two lines that are one stroke to the eye for a stretch.
fun liesAlong[r: Raster]: Piece -> Piece {
  { p, q: Piece |
      q in p.merges[r] or p in q.merges[r] or
      (lone p.y[r] + q.y[r] and stretch[p.x[r] & q.x[r]]) or
      (lone p.x[r] + q.x[r] and stretch[p.y[r] & q.y[r]]) }
}

// The eye goes on where a line ends and another begins, away from a box, and slides over to a
// line that it lies along.
fun goesOn[r: Raster]: Piece -> Piece {
  { p, q: lines[r] | some (ends[p, r] & ends[q, r]) - atBoxes[r] or q in p.(liesAlong[r]) }
}

// The pieces that end in a head at a box: one for each edge that is read.
fun arrivals[r: Raster]: set Piece { { q: lines[r] | some ends[q, r] & tips[r] & atBoxes[r] } }

// The boxes at the ends of some pieces: those with a head, and those without.
fun headedAt[ps: set Piece, r: Raster]: set BoxInk { { i: readBoxes[r] | some ends[ps, r] & tips[r] & at[i, r] } }
fun bareAt[ps: set Piece, r: Raster]: set BoxInk { { i: readBoxes[r] | some (ends[ps, r] - tips[r]) & at[i, r] } }

fun readEdge[q: Piece, r: Raster]: Word -> Word {
  bareAt[q.*(goesOn[r]), r].word -> headedAt[q, r].word
}

// Ends of lines on the middle of another, where an eye sees a fork.
fun forks[r: Raster]: set Piece {
  { p: Piece | some q: Piece - p, s: ends[p, r] - ends[q, r] |
      (lone q.y[r] and s.row in q.y[r] and s.col in q.x[r] & within[q.x[r]]) or
      (lone q.x[r] and s.col in q.x[r] and s.row in q.y[r] & within[q.y[r]]) }
}

// Lines and heads that are not of exactly one edge, or lie on another one from end to end.
fun readLoose[r: Raster]: set Ink {
  forks[r] + { p: Piece | not one p.*(goesOn[r]) & arrivals[r] } +
  { p: Piece | some ends[p, r] - atBoxes[r] - ends[Piece - p, r] } +
  { p: Piece | some q: Piece - p.*(goesOn[r]) | ends[p, r] = ends[q, r] } +
  { h: HeadInk | h.tip[r] not in ends[arrivals[r], r] }
}

// --- labels: the nearest thing, and a line rather than the boxes at its own ends

fun ring1[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some about[t.x[r]] & k.x[r] and some about[t.y[r]] & k.y[r] }
}
fun ring2[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some about[about[t.x[r]]] & k.x[r] and some about[about[t.y[r]]] & k.y[r] }
}
fun ring3[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some about[about[about[t.x[r]]]] & k.x[r] and some about[about[about[t.y[r]]]] & k.y[r] }
}
fun ring4[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some about[about[about[about[t.x[r]]]]] & k.x[r] and some about[about[about[about[t.y[r]]]]] & k.y[r] }
}
fun nearest[t: TextInk, r: Raster]: set Ink {
  some ring1[t, r] => ring1[t, r] else some ring2[t, r] => ring2[t, r] else
  some ring3[t, r] => ring3[t, r] else ring4[t, r]
}

// The edges, by their last pieces, and the boxes a label is taken to be of.
fun readLabelEdges[t: TextInk, r: Raster]: set Piece {
  (nearest[t, r] & Piece).*(goesOn[r]) & arrivals[r]
}
fun readLabelBoxes[t: TextInk, r: Raster]: set Word {
  (nearest[t, r] & BoxInk - bareAt[(nearest[t, r] & Piece).*(goesOn[r]), r] - headedAt[(nearest[t, r] & Piece).*(goesOn[r]), r]).word
}

// --- groups: by hue alone with normal vision, by hue and sign without

fun sameHue[v: Vision]: Hue -> Hue { { g, h: Hue | g = h or h in g.blends[v] or g in h.blends[v] } }

fun sameLook[v: Vision]: BoxInk -> BoxInk {
  { i, j: BoxInk | i.hue -> j.hue in sameHue[v] and (v = NormalVision or i.sign = j.sign) }
}
fun readGroups[v: Vision]: Word -> Word { ~(BoxInk <: word).(sameLook[v]).word }
fun readUngrouped[v: Vision]: set Word {
  { i: BoxInk | i.hue -> Slate in sameHue[v] and (v = NormalVision or no i.sign) }.word
}

// --- as the host shows it

fun shownCut[r: Raster]: set Ink {
  { k: Ink | some k.x[r].(Host.scale) - Offer.right.*(pos/prev) or some k.y[r].(Host.scale) - Offer.below.*(pos/prev) }
}
fun shownIllegible: set Ink {
  { k: Written | Eye.least not in k.size.(Host.scale).*(pos/prev) } + { k: Ink | k.hue in Host.ground.swallows }
}

// ================================================================================================
// The laws
// ================================================================================================

// What a law of readings is about.
pred Accepted { some Ok and Honest }

// A0, the accepting half. A figure that is laid out with room is accepted: nothing but what the source
// says is painted, where it was claimed; boxes, lines and labels stand clear; lines are straight and
// one piece each, and cross in the open or not at all. It is said with the reader's geometry and not
// with the gates'. Without this a checker that refuses everything passes every other assert.
pred beside[ax, ay, bx, by: set Pos] { no about[ax] & bx or no about[ay] & by }
pred farFrom[ax, ay, bx, by: set Pos] { no about[about[ax]] & bx or no about[about[ay]] & by }
pred nearTo[ax, ay, bx, by: set Pos] { some about[about[ax]] & bx and some about[about[ay]] & by }
pred clearOf[ax, ay, bx, by: set Pos] { no about[about[about[about[ax]]]] & bx or no about[about[about[about[ay]]]] & by }

pred PaintedAsClaimed {
  Ink = Item.paint + Curve.(pieces + head)
  all i: Item, r: Raster | i.paint.x[r] = i.rx[r] and i.paint.y[r] = i.ry[r]
  all i: BoxItem, r: Raster | i.ink.wx[r] = i.tx[r] and i.ink.wy[r] = i.ty[r]
  all i: BoxItem, r: Raster | i.tx[r] in i.rx[r] and i.ty[r] in i.ry[r]
  // Zones first, then boxes, then lines, then labels.
  all k: ZoneInk, l: Ink - ZoneInk | pos/lt[k.z, l.z]
  all k: BoxInk, l: Ink - ZoneInk - BoxInk | pos/lt[k.z, l.z]
}
pred RoomyBoxes {
  all disj i, j: BoxInk, r: Raster | beside[i.x[r], i.y[r], j.x[r], j.y[r]]
  all i: BoxItem, j: i.precedes, r: Raster, p: i.ink.x[r], q: j.ink.x[r] | pos/lt[p, q]
}
pred RoomyZones {
  all n: ZoneItem, i: BoxItem, r: Raster | i in n.holds
    => i.ink.x[r] in within[within[n.ink.x[r]]] and i.ink.y[r] in within[within[n.ink.y[r]]]
    else beside[n.ink.x[r], n.ink.y[r], i.ink.x[r], i.ink.y[r]]
  // Zones stand apart, or the later one is well inside the other.
  all disj n, m: ZoneInk, r: Raster | farFrom[n.x[r], n.y[r], m.x[r], m.y[r]] or
    (pos/lt[n.z, m.z] and m.x[r] in within[within[within[n.x[r]]]] and m.y[r] in within[within[within[n.y[r]]]]) or
    (pos/lt[m.z, n.z] and n.x[r] in within[within[within[m.x[r]]]] and n.y[r] in within[within[within[m.y[r]]]])
}
pred RoomyLines {
  no merges and no measured and no Pieces.next_piece
  all c: Curve | one c.pieces and some c.head and c.from != c.to
  all c: Curve, r: Raster | let p = c.pieces, a = c.from.ink, b = c.to.ink {
    // From one box straight to the next, touching each where it ends and nowhere else.
    (one p.y[r] and p.x[r] & a.x[r] = p.start[r].col and p.x[r] & b.x[r] = p.end[r].col and p.y[r] in a.y[r] & b.y[r]) or
    (one p.x[r] and p.y[r] & a.y[r] = p.start[r].row and p.y[r] & b.y[r] = p.end[r].row and p.x[r] in a.x[r] & b.x[r])
    c.head.x[r] = p.end[r].col and c.head.y[r] = p.end[r].row and c.head.tip[r] = p.end[r]
    all i: BoxInk | no i.wx[r] & p.x[r] or no i.wy[r] & p.y[r]
    all i: BoxInk - a - b | beside[i.x[r], i.y[r], p.x[r], p.y[r]]
  }
  all disj p, q: Piece, r: Raster | no p.x[r] & q.x[r] or no p.y[r] & q.y[r] or
    (one p.y[r] and one q.x[r] and p.y[r] in within[q.y[r]] and q.x[r] in within[p.x[r]]) or
    (one p.x[r] and one q.y[r] and p.x[r] in within[q.x[r]] and q.y[r] in within[p.y[r]])
}
pred RoomyLabels {
  all t: TextItem, r: Raster | let k = t.ink, own = t.of & BoxItem, line = t.of.pieces {
    some own => nearTo[k.x[r], k.y[r], own.ink.x[r], own.ink.y[r]]
    some line => nearTo[k.x[r], k.y[r], line.x[r], line.y[r]]
    all i: BoxInk + Piece | beside[k.x[r], k.y[r], i.x[r], i.y[r]]
    all i: BoxInk + Piece - own.ink - line |
      clearOf[k.x[r], k.y[r], i.x[r], i.y[r]] or
      (i in t.of.(from + to).ink and farFrom[k.x[r], k.y[r], i.x[r], i.y[r]])
    all u: TextInk - k + HeadInk | beside[k.x[r], k.y[r], u.x[r], u.y[r]]
  }
}
// No eye with normal vision takes two hues for one, and every look has a sign of its own or no eye at
// all takes two hues for one. The type is as large as it gets and the ground hides nothing.
pred RoomyLooks {
  all disj l, m: Look, v: Vision |
    l.lookHue != m.lookHue and ((v = NormalVision or l.lookSign = m.lookSign) => l.lookHue -> m.lookHue not in blurs[v])
  no Offer.ground.swallows & Ink.hue
  all k: Written | k.size = pos/last
  Kit.floor = pos/first
}
fun blurs[v: Vision]: Hue -> Hue { { g, h: Hue | h in g.blends[v] or g in h.blends[v] } }

pred Roomy {
  Drawable and Honest
  Offer.right = pos/last and Offer.below = pos/last
  PaintedAsClaimed and RoomyBoxes and RoomyZones and RoomyLines and RoomyLabels and RoomyLooks
}

assert A0_RoomyBoxesAreAccepted { Roomy => some Ok }
check A0_RoomyBoxesAreAccepted for 3 but exactly 1 Raster, 7 Pos, 4 Entity, 0 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 4 Word, 0 Spot, 4 Look, 4 Hue expect 0
assert A0_RoomyZonesAreAccepted { Roomy => some Ok }
check A0_RoomyZonesAreAccepted for 3 but exactly 1 Raster, 13 Pos, 3 Entity, 2 Zone, 0 Connector, 0 Note, 5 Ink, 5 Item, 0 Curve, 3 Word, 0 Spot expect 0
assert A0_RoomyLinesAreAccepted { Roomy => some Ok }
check A0_RoomyLinesAreAccepted for 1 but exactly 1 Raster, 6 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 0
assert A0_RoomyLabelsAreAccepted { Roomy => some Ok }
check A0_RoomyLabelsAreAccepted for 1 but exactly 1 Raster, 11 Pos, 2 Entity, 0 Zone, 1 Connector, 2 Note, 6 Ink, 1 Piece, 1 HeadInk, 4 Item, 1 Curve, 4 Word, 2 Spot expect 0

// A0, the refusing half. In a slot with room for one row, three boxes in a stated order and a zone
// of the outer two: every contour round those two has the middle one in it (T07). No arrangement is
// accepted. With more height the same source passes: `AcceptsZoneRoundStranger`.
// Five steps: a box, the room a zone keeps round it, and the zone's border.
pred OneRow { Offer.below = pos/first.(pos/next).(pos/next).(pos/next).(pos/next) }
pred ZoneRoundStranger {
  some disj e, f, g: Entity, n: Zone | f in e.ahead and g in f.ahead and e + g in n.members and f not in n.members
}
assert A0_NoRoomIsRefused { OneRow and ZoneRoundStranger => not Accepted }
check A0_NoRoomIsRefused for 3 but exactly 1 Raster, 12 Pos, 1 Zone, 0 Connector, 0 Note, 6 Ink, 4 Item, 0 Curve, 4 Word, 0 Spot expect 0

// A1: no words, box or line lies on a box or on words, whoever painted it. With lines painted over boxes, nothing that is not a zone is under a fill. It does not speak of
// a zone's border over words.
pred NoneOverlaid {
  all r: Raster | no readOverwritten[r] and no readOverlaid[r]
}
assert A1_NothingOverlaid { some Ok => NoneOverlaid }
check A1_NothingOverlaid for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 2 Connector, 2 Note, 9 Ink, 5 Item, 2 Curve, 4 Word, 4 Spot expect 0

pred NoneBuried {
  all r: Raster | readBuried[r] in ZoneInk
}
assert A1_NothingBuried { some Ok and LinesOverBoxes in Taken => NoneBuried }
check A1_NothingBuried for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 2 Zone, 1 Connector, 2 Note, 9 Ink, 6 Item, 1 Curve, 4 Word, 4 Spot expect 0

// A1, lines on lines: no line lies along another, and none ends on the middle of another. For lines
// that slant or bend it rests on the angle test.
pred LinesPart {
  all r: Raster, disj c, d: Curve |
    no c.pieces.(liesAlong[r]) & d.pieces and no q: d.pieces, s: ends[c.pieces, r] - ends[q, r] |
      (lone q.y[r] and s.row in q.y[r] and s.col in q.x[r] & within[q.x[r]]) or
      (lone q.x[r] and s.col in q.x[r] and s.row in q.y[r] & within[q.y[r]])
}
assert A1_LinesPart { some Ok and BendsMeasured in Taken => LinesPart }
check A1_LinesPart for 3 but exactly 1 Raster, 8 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 9 Ink, 4 Piece, 4 Item, 2 Curve, 4 Word, 6 Spot expect 0

// A2: the boxes that are read, which are those whose words are on them and can be made out, are the
// entities, each once and by its name; and no box is painted besides.
pred BoxesAreRead {
  all r: Raster {
    all w: Word | #((readBoxes[r] <: word).w) = #(name.w)
    BoxInk in readBoxes[r]
  }
}
assert A2_Boxes { Accepted => BoxesAreRead }
check A2_Boxes for 3 but exactly 1 Raster, 8 Pos, 3 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 0

// A2: each order that is stated, all the way along, is read from left to right. The other way round
// does not hold: of boxes beside each other an order is seen that nobody stated.
pred OrderIsRead {
  all r: Raster | ~name.(^ahead).name in readBefore[r]
}
assert A2_Order { Accepted => OrderIsRead }
check A2_Order for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 0

// A2: the contours that are read are the zones: for every set of names as many of one as of the
// other, and no box of which it is in doubt whether it is in.
pred ZonesAreRead {
  all r: Raster {
    readContours[r] = ZoneInk
    all k: ZoneInk | readSurelyIn[k, r] = readMaybeIn[k, r]
    all n: Zone | #{ k: readContours[r] | readMaybeIn[k, r] = n.members.name } = #{ m: Zone | m.members = n.members }
    all k: readContours[r] | some n: Zone | readMaybeIn[k, r] = n.members.name
  }
}
assert A2_Zones { Accepted => ZonesAreRead }
check A2_Zones for 3 but exactly 1 Raster, 14 Pos, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 0

// A2: the edges that are read are the connectors, self-loops and parallel ones included: each pair is
// read as often as it is stated, each head that lands on a box ends exactly one edge, and no line or
// head is of none.
pred EdgesAreRead {
  all r: Raster {
    all u, w: Word | #{ q: arrivals[r] | readEdge[q, r] = u -> w } = #{ c: Connector | c.src.name = u and c.dst.name = w }
    all q: arrivals[r] | one readEdge[q, r]
    no readLoose[r]
  }
}
assert A2_ThreeEdges { Accepted => EdgesAreRead }
check A2_ThreeEdges for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 3 Connector, 0 Note, 9 Ink, 4 Piece, 3 HeadInk, 2 Item, 3 Curve, 2 Word, 7 Spot expect 0
// Two lines of one piece each among four boxes, which may cross. Seven steps and a joint gave no answer
// in ten minutes.
assert A2_EdgesAmongFour { Accepted => EdgesAreRead }
check A2_EdgesAmongFour for 1 but exactly 1 Raster, 6 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 0

// A2, with joints: every piece leads to one head, so the eye does not change lines where they bend.
pred OneHeadEach {
  all r: Raster, p: Piece | one p.*(goesOn[r]) & arrivals[r]
}
assert A2_OneHeadToALine { Accepted => OneHeadEach }
check A2_OneHeadToALine for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 5 Piece, 2 HeadInk, 2 Item, 2 Curve, 2 Word, 6 Spot expect 0

// A2, among strangers: a third box is at no end of a line that is not its own.
pred StrangersKeptOff {
  all r: Raster, c: Connector, e: Entity - c.(src + dst), q: arrivals[r] |
    e.name not in readEdge[q, r].Word + Word.(readEdge[q, r])
}
assert A2_LinesKeepOffStrangers { Accepted => StrangersKeptOff }
check A2_LinesKeepOffStrangers for 1 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 1 Connector, 0 Note, 8 Ink, 3 Piece, 4 Item, 1 Curve, 4 Word, 4 Spot expect 0

// A3: in every vision the boxes that look alike are those of one group, and those that look like
// none are those without.
pred GroupsAreRead {
  all v: Vision {
    readGroups[v] = { u, w: Word | some e, f: Entity | e.name = u and f.name = w and e.group = f.group }
    readUngrouped[v] = { e: Entity | no e.group }.name
  }
}
assert A3_Groups { Accepted => GroupsAreRead }
check A3_Groups for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 0

// A3: every floating label is read once, can be made out, and is taken to be of its target and of
// nothing else.
fun readLabel[w: Word, r: Raster]: set TextInk { (TextInk <: word).w - readOverwritten[r] - readBuried[r] }
pred BoxLabelsAreRead {
  all r: Raster, n: Note | n.about in Entity => {
    one readLabel[n.says, r] and one (TextInk <: word).(n.says)
    no readLabelEdges[readLabel[n.says, r], r]
    readLabelBoxes[readLabel[n.says, r], r] = n.about.name
  }
}
assert A3_LabelsOfBoxes { Accepted => BoxLabelsAreRead }
check A3_LabelsOfBoxes for 1 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 5 Item, 1 Curve, 5 Word, 3 Spot expect 0

pred LineLabelsAreRead {
  all r: Raster, n: Note | n.about in Connector => {
    one readLabel[n.says, r] and one (TextInk <: word).(n.says)
    no readLabelBoxes[readLabel[n.says, r], r]
    one readLabelEdges[readLabel[n.says, r], r]
    readEdge[readLabelEdges[readLabel[n.says, r], r], r] = n.about.src.name -> n.about.dst.name
  }
}
assert A3_LabelsOfLines { Accepted => LineLabelsAreRead }
check A3_LabelsOfLines for 1 but exactly 1 Raster, 9 Pos, 2 Entity, 0 Zone, 2 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 0

// A4: a picture that the host shows as it was offered is whole, and every word and colour of it can
// be made out. What the host does is outside what the charter asks for now (Q1); the offer itself is
// not trusted: one below the kit's floor is refused.
pred ShownWell {
  no shownIllegible and all r: Raster | no shownCut[r]
}
assert A4_ShownIsLegible { some Ok and FloorIsLegible + HostAsOffered in Taken => ShownWell }
check A4_ShownIsLegible for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 0

// ================================================================================================
// Accepted figures (A0, the accepting half): each shape the laws speak of passes all gates
// ================================================================================================

// The asserts hold of any extents at all. A witness has to be a picture that can be drawn.
pred Drawable {
  all k: Ink, r: Raster | span[k.x[r]] in k.x[r] and span[k.y[r]] in k.y[r]
  // Snapping moves things by a step at most.
  all k: Ink, disj r, s: Raster | k.x[r] in wide[k.x[s]] and k.y[r] in wide[k.y[s]]
  all k: Piece + HeadInk, disj r, s: Raster | k.(start + tip)[r].col in wide[k.(start + tip)[s].col] and k.(start + tip)[r].row in wide[k.(start + tip)[s].row]
  all p: Piece, disj r, s: Raster | p.end[r].col in wide[p.end[s].col] and p.end[r].row in wide[p.end[s].row]
  // A piece is straight along an axis or bends within the box of its ends and one step round it.
  all p: Piece, r: Raster | p.x[r] in wide[span[p.(start + end)[r].col]] and p.y[r] in wide[span[p.(start + end)[r].row]]
  all p: Piece, r: Raster | p.start[r] != p.end[r]
  all p, q: Piece, r: Raster | q in p.merges[r] => p in q.merges[r] and p != q and q in p.(overlap[r])
  // A flat line has its angle in the grid.
  all p, q: Piece, r: Raster | q in p.(merges + measured)[r] => some p.x[r] - p.start[r].col and some p.y[r] - p.start[r].row or some q.x[r] - q.start[r].col and some q.y[r] - q.start[r].row
  // Words are in one place.
  all k: Written, r: Raster | span[k.wx[r]] in k.wx[r] and span[k.wy[r]] in k.wy[r]
  // A host's scale keeps the order of lengths.
  all p: Pos, q: p.^(pos/next) | q.(Host.scale) in p.(Host.scale).*(pos/next)
}

// T08: two zones with a common member, each with one of its own, and a stranger.
pred AcceptsOverlappingZones {
  Drawable and Accepted
  some disj m, n: Zone, disj e, f, g, h: Entity | m.members = e + f and n.members = f + g and h not in (m + n).members
}
run AcceptsOverlappingZones for 2 but exactly 2 Raster, 13 Pos, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

// The same two shapes in the scope of the check A2_Zones, as the reader has them.
pred ReadsOverlappingZones {
  Drawable and Accepted
  some r: Raster, disj j, k: readContours[r] | some readSurelyIn[j, r] & readSurelyIn[k, r] and
    some readSurelyIn[j, r] - readMaybeIn[k, r] and some readSurelyIn[k, r] - readMaybeIn[j, r]
}
run ReadsOverlappingZones for 3 but exactly 1 Raster, 14 Pos, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

pred ReadsNestedZones {
  Drawable and Accepted
  some r: Raster, disj j, k: readContours[r] | readMaybeIn[j, r] in readSurelyIn[k, r] and
    some readSurelyIn[j, r] and some readSurelyIn[k, r] - readMaybeIn[j, r]
}
run ReadsNestedZones for 3 but exactly 1 Raster, 14 Pos, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

// T07: the source that one row cannot hold, with more height.
pred AcceptsZoneRoundStranger { Drawable and Accepted and ZoneRoundStranger }
run AcceptsZoneRoundStranger for 2 but exactly 2 Raster, 11 Pos, 3 Entity, 1 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 3 Word, 0 Spot expect 1

pred AcceptsNestedZones {
  Drawable and Accepted
  some disj m, n: Zone | m.members in n.members and m.members != n.members
  ZoneInk in Opaque
}
run AcceptsNestedZones for 2 but exactly 2 Raster, 13 Pos, 2 Entity, 2 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 2 Word, 0 Spot expect 1

// T06: a self-loop, a pair both ways, and two edges from one box to the same other one.
pred AcceptsSelfLoopAndReciprocal {
  Drawable and Accepted
  some disj e, f: Entity, disj c, d, k: Connector |
    c.src = e and c.dst = e and d.src = e and d.dst = f and k.src = f and k.dst = e and
    // The loop stands out from its box.
    all r: Raster | some (Layout.curve[c]).pieces.x[r] - wide[wide[Layout.box[e].rx[r]]]
}
run AcceptsSelfLoopAndReciprocal for 2 but exactly 2 Raster, 9 Pos, 2 Entity, 0 Zone, 3 Connector, 0 Note, 10 Ink, 5 Piece, 3 HeadInk, 2 Item, 3 Curve, 2 Word, 8 Spot expect 1

pred AcceptsParallelEdges {
  Drawable and Accepted
  some disj c, d: Connector | c.src = d.src and c.dst = d.dst and c.src != c.dst
}
run AcceptsParallelEdges for 2 but exactly 2 Raster, 8 Pos, 2 Entity, 0 Zone, 2 Connector, 0 Note, 6 Ink, 2 Item, 2 Curve, 2 Word, 6 Spot expect 1

// Two lines that cross, one of them of two pieces.
pred AcceptsCrossing {
  some r: Raster {
    Drawable and Accepted
    some disj c, d: Connector | no c.(src + dst) & d.(src + dst) and c.src != c.dst and d.src != d.dst and
      some p: (Layout.curve[c]).pieces, q: (Layout.curve[d]).pieces |
        p.start[r].col = p.end[r].col and q.start[r].row = q.end[r].row and p.start[r].col in inner[inner[q.x[r]]] and q.start[r].row in inner[inner[p.y[r]]]
    #Piece = 3
  }
}
run AcceptsCrossing for 2 but exactly 2 Raster, 11 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 9 Ink, 3 Piece, 4 Item, 2 Curve, 4 Word, 8 Spot expect 1

// A label of a line and a label of a box.
pred AcceptsLabels {
  Drawable and Accepted
  some n: Note | n.about in Connector and n.about.src != n.about.dst
  some n: Note | n.about in Entity
}
run AcceptsLabels for 2 but exactly 2 Raster, 14 Pos, 2 Entity, 0 Zone, 1 Connector, 2 Note, 6 Ink, 4 Item, 1 Curve, 4 Word, 4 Spot expect 1

// Two groups whose hues blend without colour vision but not with it, told apart by a sign, and a
// box of no group.
pred AcceptsMonochromeGroups {
  Drawable and Accepted
  some disj e, f, g: Entity | no g.group and some e.group and some f.group and
    Kit.look[f.group].lookHue in Kit.look[e.group].lookHue.blends[Monochrome]
}
run AcceptsMonochromeGroups for 3 but exactly 2 Raster, 8 Pos, 0 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

pred AcceptsPlacement {
  Drawable and Accepted
  some Connector and some Zone and some Note
  some Ground.swallows
}
run AcceptsPlacement for 2 but exactly 2 Raster, 13 Pos, 2 Entity, 1 Zone, 1 Connector, 1 Note, 6 Ink, 4 Item, 1 Curve, 3 Word, 4 Spot expect 1

// ================================================================================================
// Figures that mislead, from an honest tool. Each is refused, and all gates but the one or two left
// out of its list hold.
// ================================================================================================

// T07 in one row: drawn, and refused for the stranger.
pred RefusedNoRoom {
  Drawable and Honest and some refusing and OneRow and ZoneRoundStranger
  refusing in Zones
}
run RefusedNoRoom for 2 but exactly 1 Raster, 11 Pos, 3 Entity, 1 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 3 Word, 0 Spot expect 1

// A contour that is of no zone, with a box in it.
pred MisreadPhantomContour {
  some r: Raster {
    Drawable and Honest and some refusing and no Zone
    some readMaybeIn[readContours[r], r]
    refusing in Covered
  }
}
run MisreadPhantomContour for 2 but exactly 1 Raster, 8 Pos, 0 Connector, 0 Note, 3 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A piece with a head that is of no connector and ends nowhere.
pred MisreadDanglingArrow {
  some r: Raster {
    Drawable and Honest and some refusing and no Connector
    some BoxInk and some h: HeadInk & readLoose[r] | no h.tip[r] & atBoxes[r]
    refusing in Covered
  }
}
run MisreadDanglingArrow for 2 but exactly 1 Raster, 8 Pos, 0 Zone, 0 Note, 4 Ink, 2 Item, 0 Curve, 2 Word, 2 Spot expect 1

// A connector drawn into another box than it goes to.
pred MisreadWrongBox {
  some r: Raster {
    Drawable and Honest and some refusing
    some c: Connector, e: Entity - c.(src + dst) | some q: arrivals[r] | readEdge[q, r] = c.src.name -> e.name
    refusing in Chain + Through
  }
}
run MisreadWrongBox for 2 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// #523: a curve that runs along another line for a stretch and leaves again, and the eye changes from one to the other.
pred MisreadShallowCrossing {
  some r: Raster {
    Drawable and Honest and some refusing
    some disj e, f: Entity | some q: arrivals[r] | e.name -> f.name in readEdge[q, r] and no c: Connector | c.src = e and c.dst = f
    refusing in Cross
    all disj c, d: Connector | no c.(src + dst) & d.(src + dst)
    // The chords stand at a right angle: looking at them does not find it. The boxes are small,
    // which only helps the search.
    some p, q: Piece | p.start[r].row = p.end[r].row and q.start[r].col = q.end[r].col and q in p.merges[r]
    all i: BoxItem | one i.ry[r]
  }
}
run MisreadShallowCrossing for 1 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1

// #542: a line that leaves where the head of another lands: two heads on one line, or none.
pred MisreadSharedPort {
  some r: Raster {
    Drawable and Honest and some refusing
    no merges
    some c, d: Connector | c.dst = d.src and c.src != d.dst
    some readLoose[r]
    refusing in Cross
  }
}
run MisreadSharedPort for 2 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 2 Connector, 0 Note, 7 Ink, 3 Item, 2 Curve, 3 Word, 4 Spot expect 1

// Nested zones, the outer one filled and painted last: the inner one is not seen.
pred MisreadHiddenZone {
  some r: Raster {
    Drawable and Honest and some refusing
    some n: Zone | no k: readContours[r] | readMaybeIn[k, r] = n.members.name
    some disj m, n: Zone | m.members in n.members
    no BoxInk & Opaque
    refusing in Zones
  }
}
run MisreadHiddenZone for 2 but exactly 1 Raster, 13 Pos, 2 Entity, 2 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 2 Word, 0 Spot expect 1

// Two groups and the neutral hue that are one grey, with nothing else to tell them apart.
pred MisreadInMonochrome {
  Drawable and Honest and some refusing
  some disj e, f: Entity | e.group != f.group and
    e.name -> f.name in readGroups[Monochrome] and e.name -> f.name not in readGroups[NormalVision]
  refusing in Looks
}
run MisreadInMonochrome for 3 but exactly 1 Raster, 8 Pos, 0 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

// A label clear of everything, and nearer to another box than to its own.
pred MisreadLabel {
  some r: Raster {
    Drawable and Honest and some refusing
    some n: Note, e: Entity - n.about | readLabelBoxes[(TextInk <: word).(n.says), r] = e.name
    refusing in Attribution
  }
}
run MisreadLabel for 2 but exactly 1 Raster, 10 Pos, 2 Entity, 0 Zone, 0 Connector, 1 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

// #504: a label of a line that is nearer to the box at the line's end than to the line: read as the
// box's.
pred MisreadLabelAtOwnEnd {
  some r: Raster {
    Drawable and Honest and some refusing
    some n: Note | n.about in Connector and readLabelBoxes[(TextInk <: word).(n.says), r] = n.about.src.name
    all t: TextItem, r: Raster | some t.of.pieces & near2[t, r]
    refusing in Attribution
  }
}
run MisreadLabelAtOwnEnd for 2 but exactly 1 Raster, 11 Pos, 2 Entity, 0 Zone, 1 Connector, 1 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// Two lines on top of each other for a stretch, and a line that ends on the middle of another: the
// eye changes lines, or sees a fork.
pred MisreadLinesOnLines {
  some r: Raster {
    Drawable and Honest and some refusing
    no merges
    some disj c, d: Curve, p: c.pieces, q: d.pieces | one p.y[r] and p.y[r] = q.y[r] and #(p.x[r] & q.x[r]) > 2
    some readLoose[r]
    refusing in Cross
  }
}
run MisreadLinesOnLines for 2 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1

pred MisreadFork {
  some r: Raster {
    Drawable and Honest and some refusing
    no merges
    some forks[r]
    no disj p, q: Piece | alongFlat[p, q, r]
    refusing in Cross
  }
}
run MisreadFork for 2 but exactly 1 Raster, 8 Pos, 3 Entity, 0 Zone, 2 Connector, 0 Note, 7 Ink, 2 Piece, 2 HeadInk, 3 Item, 2 Curve, 3 Word, 4 Spot expect 1

// A line across the words of its own box.
pred MisreadStruckWords {
  some r: Raster {
    Drawable and Honest and some refusing
    some BoxInk & readOverwritten[r]
    refusing in Words
  }
}
run MisreadStruckWords for 2 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 1 Connector, 0 Note, 4 Ink, 2 Item, 1 Curve, 2 Word, 2 Spot expect 1

// An offer whose least type is below what can be read.
pred MisreadSmallOffer {
  Drawable and Honest and some refusing
  some Written & shownIllegible and no Ink.hue & Offer.ground.swallows
  refusing in Offers
}
run MisreadSmallOffer for 2 but exactly 1 Raster, 5 Pos, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

// ================================================================================================
// Limits: accepted figures that are misread, which no gate stops
// ================================================================================================

pred Without[a: Assumption] { Drawable and some Ok and Taken = Assumption - a }

// A thing of the source that was given no item: nothing is missed, for there is nothing to check.
pred Limit_LeftOut {
  Without[OneItemEach]
  some e: Entity | no Layout.box[e] and all r: Raster | e.name not in readBoxes[r].word
  some BoxInk
}
run Limit_LeftOut for 2 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// Two groups that were given one look.
pred Limit_SharedLook {
  Without[OwnLooks]
  some e, f: Entity | some e.group and some f.group and e.group != f.group and e.name -> f.name in readGroups[NormalVision]
}
run Limit_SharedLook for 3 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A head under a filled box that was painted after it: the line is there and its end is not seen.
pred Limit_BuriedLine {
  Without[LinesOverBoxes]
  some r: Raster, c: Connector | some Layout.curve[c].head & readBuried[r] and no arrivals[r]
}
run Limit_BuriedLine for 2 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 1 Connector, 0 Note, 4 Ink, 2 Item, 1 Curve, 2 Word, 2 Spot expect 1

// Two lines that bend into each other, which the angle test did not see.
pred Limit_BentTogether {
  Without[BendsMeasured]
  some r: Raster | some Piece.merges[r] and some readLoose[r] and not EdgesAreRead
}
run Limit_BentTogether for 2 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1

// The kit's floor is lower than what can be read.
pred Limit_LowFloor {
  Without[FloorIsLegible]
  some Written & shownIllegible
}
run Limit_LowFloor for 2 but exactly 1 Raster, 5 Pos, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

// #507: a host that shrinks an accepted picture until the words are too small. One that shrinks it
// by less does no harm, so the assumption asks for more than is needed.
pred Limit_ShrunkByHost {
  Without[HostAsOffered]
  some Written & shownIllegible and Host.ground = Offer.ground
}
run Limit_ShrunkByHost for 2 but exactly 1 Raster, 5 Pos, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

pred Limit_HarmlessShrink {
  Without[HostAsOffered]
  some Written and no shownIllegible and Host.ground = Offer.ground and some r: Raster | no shownCut[r]
}
run Limit_HarmlessShrink for 2 but exactly 1 Raster, 5 Pos, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

// #543: a box that was not painted, and one that is not missed.
pred Limit_NotPainted {
  Without[AllPainted]
  some e: Entity | e.name not in BoxInk.word
  some BoxInk
}
run Limit_NotPainted for 2 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A contour painted too small to hold one of its members.
pred Limit_PaintedSmall {
  Without[FullSize]
  some r: Raster, n: Zone | no k: readContours[r] | readMaybeIn[k, r] = n.members.name
}
run Limit_PaintedSmall for 2 but exactly 1 Raster, 11 Pos, 2 Entity, 1 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 2 Word, 0 Spot expect 1

// Two boxes with each other's words: the stated order is read the other way round.
pred Limit_WrongWords {
  Without[OwnWords]
  some r: Raster, e: Entity, f: e.ahead | f.name -> e.name in readBefore[r]
}
run Limit_WrongWords for 2 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A box of one group in the hue of another.
pred Limit_WrongColours {
  Without[OwnColours]
  some e, f: Entity | some e.group and some f.group and e.group != f.group and e.name -> f.name in readGroups[NormalVision]
}
run Limit_WrongColours for 3 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// The checker is told of a line to another box than the source says.
pred Limit_WrongClaims {
  Without[TrueClaims]
  some r: Raster, q: arrivals[r], c: Connector, e: Entity - c.(src + dst) | readEdge[q, r] = c.src.name -> e.name
}
run Limit_WrongClaims for 2 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// #544: two boxes with the same words. The line that is read could be of either.
pred Limit_SameWords {
  Without[UniqueWords]
  some r: Raster, q: arrivals[r], c: Connector, e: Entity - c.(src + dst) |
    e.name = c.src.name and c.dst.name != e.name and readEdge[q, r] = e.name -> c.dst.name
}
run Limit_SameWords for 2 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// An order that is seen and not stated.
pred Limit_UnstatedOrder {
  Drawable and Accepted
  no ahead
  some r: Raster | some readBefore[r]
}
run Limit_UnstatedOrder for 2 but exactly 1 Raster, 6 Pos, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A label with the border of a zone through it.
pred Limit_BorderOnWords {
  Drawable and Accepted
  some r: Raster, t: TextInk, k: ZoneInk | some inner[t.x[r]] & sides[k.x[r]] and t.y[r] in inner[k.y[r]]
}
run Limit_BorderOnWords for 2 but exactly 1 Raster, 11 Pos, 1 Entity, 1 Zone, 0 Connector, 1 Note, 3 Ink, 3 Item, 0 Curve, 2 Word, 0 Spot expect 1

// ================================================================================================
// Cases: for each check with a condition, a figure at the check's own scope that meets it and has in it
// what the statement protects. Overlapping and nested zones are `ReadsOverlappingZones` and
// `ReadsNestedZones`.
// ================================================================================================

pred Case_A0_RoomyBoxesAreAccepted { Roomy and #BoxInk = 4 and some ahead and some group and some Entity - group.Category }
run Case_A0_RoomyBoxesAreAccepted for 3 but exactly 1 Raster, 7 Pos, 4 Entity, 0 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 4 Word, 0 Spot, 4 Look, 4 Hue expect 1
pred Case_A0_RoomyZonesAreAccepted { Roomy and #ZoneInk = 2 and some Entity - Zone.members }
run Case_A0_RoomyZonesAreAccepted for 3 but exactly 1 Raster, 13 Pos, 3 Entity, 2 Zone, 0 Connector, 0 Note, 5 Ink, 5 Item, 0 Curve, 3 Word, 0 Spot expect 1
pred Case_A0_RoomyLinesAreAccepted { Roomy and #Piece = 2 and some r: Raster | let p = Piece | some disj a, b: p | b in a.(overlap[r]) }
run Case_A0_RoomyLinesAreAccepted for 1 but exactly 1 Raster, 6 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Case_A0_RoomyLabelsAreAccepted { Roomy and some Note.about & Connector and some Note.about & Entity }
run Case_A0_RoomyLabelsAreAccepted for 1 but exactly 1 Raster, 11 Pos, 2 Entity, 0 Zone, 1 Connector, 2 Note, 6 Ink, 1 Piece, 1 HeadInk, 4 Item, 1 Curve, 4 Word, 2 Spot expect 1
pred Case_A1_NothingOverlaid { Drawable and some Ok and some ZoneInk and some HeadInk and some TextInk and some BoxInk }
run Case_A1_NothingOverlaid for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 2 Connector, 2 Note, 9 Ink, 5 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Case_A1_NothingBuried { Drawable and some Ok and LinesOverBoxes in Taken and some ZoneInk & Opaque and some BoxInk & Opaque and some HeadInk and some TextInk }
run Case_A1_NothingBuried for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 2 Zone, 1 Connector, 2 Note, 9 Ink, 6 Item, 1 Curve, 4 Word, 4 Spot expect 1
pred Case_A1_LinesPart { Drawable and some Ok and BendsMeasured in Taken and some disj c, d: Curve, r: Raster | some c.pieces.(overlap[r]) & d.pieces and (some merges or some Piece - c.initial - d.initial) }
run Case_A1_LinesPart for 3 but exactly 1 Raster, 8 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 9 Ink, 4 Piece, 4 Item, 2 Curve, 4 Word, 6 Spot expect 1
pred Case_A2_Boxes { Drawable and Accepted and some ZoneInk and some HeadInk and #BoxInk > 1 }
run Case_A2_Boxes for 3 but exactly 1 Raster, 8 Pos, 3 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 1
pred Case_A2_Order { Drawable and Accepted and some ahead.ahead }
run Case_A2_Order for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 1
pred Case_A2_ThreeEdges { Drawable and Accepted and #Connector = 3 and some c: Connector | c.src = c.dst }
run Case_A2_ThreeEdges for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 3 Connector, 0 Note, 9 Ink, 4 Piece, 3 HeadInk, 2 Item, 3 Curve, 2 Word, 7 Spot expect 1
pred Case_A2_EdgesAmongFour { Drawable and Accepted and some disj c, d: Connector, r: Raster | no c.(src + dst) & d.(src + dst) and some Layout.curve[c].pieces.(overlap[r]) & Layout.curve[d].pieces }
run Case_A2_EdgesAmongFour for 1 but exactly 1 Raster, 6 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Case_A2_OneHeadToALine { Drawable and Accepted and #Connector = 2 and #Piece = 5 }
run Case_A2_OneHeadToALine for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 5 Piece, 2 HeadInk, 2 Item, 2 Curve, 2 Word, 6 Spot expect 1
pred Case_A2_LinesKeepOffStrangers { Drawable and Accepted and some Connector and #BoxInk > 2 }
run Case_A2_LinesKeepOffStrangers for 1 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 1 Connector, 0 Note, 8 Ink, 3 Piece, 4 Item, 1 Curve, 4 Word, 4 Spot expect 1
pred Case_A3_Groups { Drawable and Accepted and some disj e, f: Entity | e.group != f.group and some e.group and some f.group }
run Case_A3_Groups for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 1
pred Case_A3_LabelsOfBoxes { Drawable and Accepted and some Note.about & Entity and some Connector }
run Case_A3_LabelsOfBoxes for 1 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 5 Item, 1 Curve, 5 Word, 3 Spot expect 1
pred Case_A3_LabelsOfLines { Drawable and Accepted and some Note.about & Connector and #Connector = 2 }
run Case_A3_LabelsOfLines for 1 but exactly 1 Raster, 9 Pos, 2 Entity, 0 Zone, 2 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Case_A4_ShownIsLegible { Drawable and some Ok and FloorIsLegible + HostAsOffered in Taken and some ZoneInk and some HeadInk and some TextInk and some Ground.swallows }
run Case_A4_ShownIsLegible for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 1

// ================================================================================================
// Breaches: the same scope and the same framing, with the one gate that the check is about refusing and
// all others content. The conclusion fails, so it is the gate that carries it and not the framing. For
// the accepting half of A0 the breach is a gate that refuses too much, and that is a generated fault:
// `mutants.py`.
// ================================================================================================

pred Breach_A1_NothingOverlaid { Drawable and refusing = Words and not NoneOverlaid }
run Breach_A1_NothingOverlaid for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 2 Connector, 2 Note, 9 Ink, 5 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Breach_A1_NothingBuried { Drawable and LinesOverBoxes in Taken and refusing = Zones and not NoneBuried }
run Breach_A1_NothingBuried for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 2 Zone, 1 Connector, 2 Note, 9 Ink, 6 Item, 1 Curve, 4 Word, 4 Spot expect 1
pred Breach_A1_LinesPart { Drawable and BendsMeasured in Taken and refusing = Cross and not LinesPart }
run Breach_A1_LinesPart for 3 but exactly 1 Raster, 8 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 9 Ink, 4 Piece, 4 Item, 2 Curve, 4 Word, 6 Spot expect 1
pred Breach_A2_Boxes { Drawable and Honest and refusing = Words and not BoxesAreRead }
run Breach_A2_Boxes for 3 but exactly 1 Raster, 8 Pos, 3 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 1
pred Breach_A2_Order { Drawable and Honest and refusing = Tracks and not OrderIsRead }
run Breach_A2_Order for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 1
pred Breach_A2_Zones { Drawable and Honest and refusing = Zones and not ZonesAreRead }
run Breach_A2_Zones for 3 but exactly 1 Raster, 14 Pos, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1
pred Breach_A2_ThreeEdges { Drawable and Honest and refusing = Cross and not EdgesAreRead }
run Breach_A2_ThreeEdges for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 3 Connector, 0 Note, 9 Ink, 4 Piece, 3 HeadInk, 2 Item, 3 Curve, 2 Word, 7 Spot expect 1
pred Breach_A2_EdgesAmongFour { Drawable and Honest and refusing = Cross and not EdgesAreRead }
run Breach_A2_EdgesAmongFour for 1 but exactly 1 Raster, 6 Pos, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Breach_A2_OneHeadToALine { Drawable and Honest and refusing = Cross and not OneHeadEach }
run Breach_A2_OneHeadToALine for 1 but exactly 1 Raster, 7 Pos, 2 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 5 Piece, 2 HeadInk, 2 Item, 2 Curve, 2 Word, 6 Spot expect 1
pred Breach_A2_LinesKeepOffStrangers { Drawable and Honest and refusing = Through and not StrangersKeptOff }
run Breach_A2_LinesKeepOffStrangers for 1 but exactly 1 Raster, 9 Pos, 4 Entity, 0 Zone, 1 Connector, 0 Note, 8 Ink, 3 Piece, 4 Item, 1 Curve, 4 Word, 4 Spot expect 1
pred Breach_A3_Groups { Drawable and Honest and refusing = Looks and not GroupsAreRead }
run Breach_A3_Groups for 4 but exactly 1 Raster, 9 Pos, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 1
pred Breach_A3_LabelsOfBoxes { Drawable and Honest and refusing = Attribution and not BoxLabelsAreRead }
run Breach_A3_LabelsOfBoxes for 1 but exactly 1 Raster, 9 Pos, 3 Entity, 0 Zone, 1 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 5 Item, 1 Curve, 5 Word, 3 Spot expect 1
pred Breach_A3_LabelsOfLines { Drawable and Honest and refusing = Attribution and not LineLabelsAreRead }
run Breach_A3_LabelsOfLines for 1 but exactly 1 Raster, 9 Pos, 2 Entity, 0 Zone, 2 Connector, 2 Note, 8 Ink, 2 Piece, 2 TextInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
pred Breach_A4_ShownIsLegible { Drawable and FloorIsLegible + HostAsOffered in Taken and refusing = Offers and not ShownWell }
run Breach_A4_ShownIsLegible for 3 but exactly 1 Raster, 8 Pos, 2 Entity, 1 Zone, 1 Connector, 1 Note, 8 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 1
pred Breach_A0_NoRoomIsRefused { Drawable and Honest and refusing = Zones and OneRow and ZoneRoundStranger }
run Breach_A0_NoRoomIsRefused for 3 but exactly 1 Raster, 12 Pos, 1 Zone, 0 Connector, 0 Note, 6 Ink, 4 Item, 0 Curve, 4 Word, 0 Spot expect 1
