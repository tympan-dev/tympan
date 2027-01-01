/*
 * TympanPercept.als: does a reader of an accepted figure read what the source says?
 *
 * Three vocabularies, and the laws cross between them:
 *
 *   1. MEANING  Entity, Category, Zone, Connector, Note: what the source states.
 *   2. SCENE    Item and its kinds, with claims (`from`, `to`, `holds`, `of`, `look`) and rounded
 *      and INK  rectangles: what the kernel is given. Ink and its kinds: what is painted, as
 *               extents, points, hues, signs and paint order. Ink does not say what it means.
 *   3. READER   the `read*` functions. They are of ink alone: none of them mentions the meaning,
 *               an item, a claim or `Layout`.
 *
 * `Layout` and the `Tool*` facts are the honest tool: meaning to claims, claims to paint. They do
 * not say that the paint is well placed. The gates judge claims against rectangles and points.
 *
 * What the asserts compare. A2_Boxes, A2_Zones, the edge asserts and A3 say that for an accepted
 * figure a reading equals the meaning: they need the tool, the gates and the geometry together.
 * A2_Order is one way only: a stated order is read, and the reader also sees orders that are not
 * stated. A1 is about ink on ink, A4 about a picture placed as it was offered, and A0 refuses one
 * source in a cramped slot. A5 is not about the checker at all: see there.
 *
 * Taken of the tool and the source, checked by nothing: every box, zone and note is painted (#543);
 * paint fills its claimed rectangle to within a step; the words, hues and signs painted are the
 * source's; the claims are the source's; no two things have the same words (#544). These are facts,
 * each under a member of `Assumption`. A tool that breaks one is not stopped by a gate, and its
 * `Limit_*` run shows an accepted figure that is then misread. A line with no piece or no head
 * is the exception: `GateChain` refuses it.
 *
 * Everything else is the adversary's: where things are, what is painted besides the items, which
 * hues a vision cannot part, the paint order, what the host does.
 *
 * Geometry. `Pos` is a step along either axis. A rectangle is a set of columns and a set of rows.
 * Enclosure, overlap, distance, hidden and coinciding borders are computed from these; only whether
 * two lines run into each other at less than 30 degrees (`shallow`) is a relation of its own,
 * for angles are not in the grid.
 *
 * Kernel vocabulary (tympan_kernel::scene): Item, its `rect`, Curve {from, to, pieces, head, tail}.
 * A route of straight segments is a run of pieces here too. Each gate names the rule it stands for
 * and, where the code has none yet, the issue that asks for it: zones #503, attribution #504, kit
 * looks #494, the offer #507, and a line that starts where a head lands #542. So this is a model of
 * the checker as designed, and not of the code.
 *
 * Laws: see `assert` A0 to A5. Not modelled: of A1 strokes, a zone's border over words
 * (`Limit_BorderOnWords`) and a line on a line; of A2 the metric clause (G015), tree order and nested
 * containers, notched contours, lines with no head or two, a line that ends on the middle of another
 * (`Limit_TouchingLines`) and orders that are seen but not stated (`Limit_UnstatedOrder`); of A3
 * contrast and the em-size floor by role, leaders and series-colour ties; of A4 view closure,
 * polarity, px_ratio and kit_digest; of A5 the command itself and derived layout; A6 (planned, #513)
 * and A7 (planned, #508 to #511).
 *
 * Each check has a scope of its own, and several have one line, one label or two boxes: the scope is
 * part of what a check says.
 *
 * Run: python3 models/relational/calibrate.py
 */
module TympanPercept

open util/ordering[Pos] as pos
open util/ordering[Line] as line
open util/ordering[Entry] as key

// ================================================================================================
// Grid
// ================================================================================================

sig Pos {}

// The grid a figure is drawn on: the exact one, and one for each pixel size it is snapped to. No
// law and no gate compares two of them, so a check needs only one.
sig Raster {}

// A run of steps with one more at each end.
fun wide[s: set Pos]: set Pos { s + s.(pos/next) + s.(pos/prev) }

// Without its first and its last step.
fun inner[s: set Pos]: set Pos { s & (pos/next).s & (pos/prev).s }

// The first and the last step: where the sides of a rectangle are.
fun sides[s: set Pos]: set Pos { s - inner[s] }

// All steps from the first to the last of `s`.
fun span[s: set Pos]: set Pos { s.*(pos/next) & s.*(pos/prev) }

// ================================================================================================
// What is taken and checked by nothing
// ================================================================================================

abstract sig Assumption {}
one sig
  AllPainted,    // every box, zone and note has its ink (#543)
  FullSize,      // paint fills its rectangle to within a step
  OwnWords,      // the words painted are the source's
  OwnColours,    // hue and sign are those of the look
  TrueClaims,    // what the checker is told is what the source says
  UniqueWords    // no two things of the source have the same words (#544)
extends Assumption {}

// Those that hold. The asserts about readings are of figures in which all do.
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

// What has words on it.
abstract sig Written extends Ink {
  word: one Word,
  size: one Pos
}
sig BoxInk extends Written { sign: lone Sign }
sig TextInk extends Written {}

// The region a zone's contour bounds; its border is on the sides.
sig ZoneInk extends Ink {}

// A point of the paper. Ends that coincide have the same one.
sig Spot { col, row: one Pos }

// One segment or curve piece. Which end is its start is not visible.
sig Piece extends Ink {
  start, end: Raster -> one Spot,
  // Lines it meets at less than 30 degrees somewhere along both (#523).
  shallow: Raster -> Piece
}

sig HeadInk extends Ink { tip: Raster -> one Spot }

// Fills that hide what was painted before them.
sig Opaque in Ink {}

fact PieceReachesItsEnds {
  all p: Piece, r: Raster | span[p.(start + end)[r].col] in p.x[r]
  all p: Piece, r: Raster | span[p.(start + end)[r].row] in p.y[r]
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

fact HonestOffer {
  Eye.least in Offer.least.*(pos/prev)
}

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
  precedes: set BoxItem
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

// Every thing of the source has one item, and every item is of one thing of the source.
one sig Layout {
  box: Entity one -> one BoxItem,
  band: Zone one -> one ZoneItem,
  curve: Connector one -> one Curve,
  text: Note one -> one TextItem
}

one sig Kit { look: Category lone -> one (Look - Plain) }

fact ToolClaims {
  TrueClaims in Taken => {
    all c: Connector | Layout.curve[c].from = Layout.box[c.src]
    all c: Connector | Layout.curve[c].to = Layout.box[c.dst]
    all n: Zone | Layout.band[n].holds = Layout.box[n.members]
    all n: Note | Layout.text[n].of = Layout.box[n.about] + Layout.curve[n.about]
    all e: Entity | Layout.box[e].precedes = Layout.box[e.ahead]
    all e: Entity | some e.group => Layout.box[e].look = Kit.look[e.group]
    all e: Entity | no e.group => Layout.box[e].look = Plain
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
  Plain.lookHue = Slate
  no Plain.lookSign
}

// Rectangles are rounded outward, and by no more than a step on each side (hard rule 2). covered.rs
// checks that paint is inside its rectangle, and not this.
fact ToolRounds {
  FullSize in Taken => {
    all i: paint.Ink, r: Raster | inner[i.rx[r]] in i.paint.x[r]
    all i: paint.Ink, r: Raster | inner[i.ry[r]] in i.paint.y[r]
  }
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
}

// G001: nothing leaves the canvas.
pred GateCanvas {
  all i: Item, r: Raster | i.rx[r] in page_x and i.ry[r] in page_y
  all k: Curve.(pieces + head), r: Raster | k.x[r] in page_x and k.y[r] in page_y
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

// G009: a line is one chain from the outline of `from` to the outline of `to`, head at the end.
pred GateChain {
  all c: Curve, r: Raster | c.initial.start[r] in outline[c.from, r]
  all c: Curve, r: Raster | some c.final.end[r] & outline[c.to, r]
  all c: Curve, p: c.pieces, q: p.(Pieces.next_piece), r: Raster | p.end[r] = q.start[r]
  all c: Curve, r: Raster | c.head.tip[r] = c.final.end[r]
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

// G007: lines cross at 30 degrees or more (#523), and never where one of them has a joint.
pred GateCross {
  all disj c, d: Curve, r: Raster | no c.pieces.shallow[r] & d.pieces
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

// G011 and contrast, against what the host offers (#507): not in the code yet.
pred GateOffer {
  all k: Written | Offer.least in k.size.*(pos/prev)
  no Ink.hue & Offer.ground.swallows
}

// The report says ok. Nothing here looks at whether an item has its ink, its size or its words.
lone sig Ok {}

fact Report {
  // Both ways: a refusal has a gate that failed.
  some Ok <=> (GateCovered and GateCanvas and GateClear and GateTracks and
    GateChain and GateThrough and GateCross and GateZones and GateAttribution and GateKit and GateOffer)
}

// The host placed the picture as it was offered: at its own size on the ground that was named. What a
// host does otherwise is not called a placement, here by definition (#507).
lone sig Placed {}

fact HostDuty {
  some Placed <=> (some Ok and Host.scale = (Pos <: iden) and Host.ground = Offer.ground)
}

// ================================================================================================
// 3. The reader: functions of ink
// ================================================================================================

// --- boxes and order

fun readBefore[r: Raster]: Word -> Word {
  { u, w: Word | some i, j: BoxInk | i.word = u and j.word = w and all p: i.x[r], q: j.x[r] | pos/lt[p, q] }
}

// --- zones

fun overlap[r: Raster]: Ink -> Ink {
  { i, j: Ink | some i.x[r] & j.x[r] and some i.y[r] & j.y[r] }
}

// Contours with no stretch of border under a later fill.
fun readContours[r: Raster]: set ZoneInk {
  { k: ZoneInk | no m: (BoxInk + ZoneInk) & Opaque - k |
      k.z in m.z.*(pos/prev) and m in k.(overlap[r]) and
      not (m.x[r] in inner[k.x[r]] and m.y[r] in inner[k.y[r]]) }
}

// Two borders that share a stretch are one line to the eye.
fun blurred[r: Raster]: ZoneInk -> ZoneInk {
  { j, k: ZoneInk |
      (some sides[j.x[r]] & sides[k.x[r]] and some j.y[r] & k.y[r]) or
      (some sides[j.y[r]] & sides[k.y[r]] and some j.x[r] & k.x[r]) }
}

// What is surely in a contour, and what may be: the same, when there is no doubt.
fun readSurelyIn[k: ZoneInk, r: Raster]: set Word {
  { b: BoxInk | all j: k.*(blurred[r]) | b.x[r] in j.x[r] and b.y[r] in j.y[r] }.word
}
fun readMaybeIn[k: ZoneInk, r: Raster]: set Word {
  { b: BoxInk | some k.*(blurred[r]) & b.(overlap[r]) }.word
}

// --- lines

// Where lines end, where heads point, and where a line has arrived: within a step of a box.
fun ends[ps: set Piece, r: Raster]: set Spot { ps.(start + end)[r] }
fun tips[r: Raster]: set Spot { HeadInk.tip[r] }
fun at[i: BoxInk, r: Raster]: set Spot { col.(wide[i.x[r]]) & row.(wide[i.y[r]]) }
fun atBoxes[r: Raster]: set Spot { { s: Spot | some i: BoxInk | s in at[i, r] } }

// The eye goes on where a line ends and another begins, away from a box, and slides over to a
// line that is met at a shallow angle.
fun goesOn[r: Raster]: Piece -> Piece {
  { p, q: Piece | some (ends[p, r] & ends[q, r]) - atBoxes[r] or q in p.shallow[r] or p in q.shallow[r] }
}

// The pieces that end in a head at a box: one for each edge that is read.
fun arrivals[r: Raster]: set Piece { { q: Piece | some ends[q, r] & tips[r] & atBoxes[r] } }

// The boxes at the ends of some pieces: those with a head, and those without.
fun headedAt[ps: set Piece, r: Raster]: set BoxInk { { i: BoxInk | some ends[ps, r] & tips[r] & at[i, r] } }
fun bareAt[ps: set Piece, r: Raster]: set BoxInk { { i: BoxInk | some (ends[ps, r] - tips[r]) & at[i, r] } }

fun readEdge[q: Piece, r: Raster]: Word -> Word {
  bareAt[q.*(goesOn[r]), r].word -> headedAt[q, r].word
}

// Lines and heads that are not of exactly one edge, or lie on another one from end to end.
fun readLoose[r: Raster]: set Ink {
  { p: Piece | not one p.*(goesOn[r]) & arrivals[r] } +
  { p: Piece | some ends[p, r] - atBoxes[r] - ends[Piece - p, r] } +
  { p: Piece | some q: Piece - p.*(goesOn[r]) | ends[p, r] = ends[q, r] } +
  { h: HeadInk | h.tip[r] not in ends[arrivals[r], r] }
}

// --- labels: the nearest thing, and a line rather than the boxes at its own ends

fun ring1[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some wide[t.x[r]] & k.x[r] and some wide[t.y[r]] & k.y[r] }
}
fun ring2[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some wide[wide[t.x[r]]] & k.x[r] and some wide[wide[t.y[r]]] & k.y[r] }
}
fun ring3[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some wide[wide[wide[t.x[r]]]] & k.x[r] and some wide[wide[wide[t.y[r]]]] & k.y[r] }
}
fun ring4[t: TextInk, r: Raster]: set Ink {
  { k: BoxInk + Piece | some wide[wide[wide[wide[t.x[r]]]]] & k.x[r] and some wide[wide[wide[wide[t.y[r]]]]] & k.y[r] }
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

// --- ink on ink

// Words with other ink on them, boxes on boxes, lines through boxes, and ink under a zone's fill.
fun readSmudged[r: Raster]: set Ink {
  { t: TextInk | some (t.(overlap[r]) - t - ZoneInk) } +
  { i: BoxInk | some i.(overlap[r]) & BoxInk - i } +
  { k: Piece + HeadInk | some i: BoxInk | some inner[i.x[r]] & k.x[r] and some inner[i.y[r]] & k.y[r] } +
  { k: Ink - ZoneInk | some n: ZoneInk & Opaque & k.(overlap[r]) | k.z in n.z.*(pos/prev) }
}

// --- as the host shows it

fun shownCut[r: Raster]: set Ink {
  { k: Ink | some k.x[r].(Host.scale) - Offer.right.*(pos/prev) or some k.y[r].(Host.scale) - Offer.below.*(pos/prev) }
}
fun shownIllegible: set Ink {
  { k: Written | Eye.least not in k.size.(Host.scale).*(pos/prev) } + { k: Ink | k.hue in Host.ground.swallows }
}

// ================================================================================================
// A5: a formatter that is planned (#512) and not written
// ================================================================================================

// A source file as its bytes say it: entries on lines, in any order, with blank lines. Two files
// with the same `text` are the same bytes.
sig Line {}
sig Entry {}
sig Doc {
  text: Line -> lone Entry,
  fmt: one Doc
}

// What a file means: its entries, without their order and blank lines.
fun parse[d: Doc]: set Entry { Line.(d.text) }

// The writer goes down the lines: on the first the least entry by key, on the next the least of
// those after it. It does not look at where the entries stood.
fact CanonicalWriter {
  all d: Doc | line/first.(d.fmt.text) = key/min[parse[d]]
  all d: Doc, l: Line | l.(line/next).(d.fmt.text) = key/min[parse[d] & key/nexts[l.(d.fmt.text)]]
}

// ================================================================================================
// The laws
// ================================================================================================

// What a law of readings is about.
pred Accepted { some Ok and Honest }

// A0, the refusing half. In a slot with room for one row, three boxes in a stated order and a zone
// of the outer two: every contour round those two has the middle one in it (T07). No arrangement
// is accepted. The accepting half is the `Accepts*` runs: with more height, the same source passes.
// Five steps: a box, the room a zone keeps round it, and the zone's border.
pred OneRow { Offer.below = pos/first.(pos/next).(pos/next).(pos/next).(pos/next) }
pred ZoneRoundStranger {
  some disj e, f, g: Entity, n: Zone | f in e.ahead and g in f.ahead and e + g in n.members and f not in n.members
}
assert A0_NoRoomIsRefused { OneRow and ZoneRoundStranger => not Accepted }
check A0_NoRoomIsRefused for 3 but exactly 1 Raster, 10 Pos, 1 Line, 1 Entry, 0 Doc, 1 Zone, 0 Connector, 0 Note, 6 Ink, 4 Item, 0 Curve, 4 Word, 0 Spot expect 0

// A1: no words, box or line lies on a box or on words, whoever painted it, and nothing but zones is
// under a zone's fill. This holds of a dishonest tool too. It does not speak of a zone's border over
// words, nor of lines on lines, and there is one line in the scope.
assert A1_NothingSmudged {
  some Ok => all r: Raster | no readSmudged[r]
}
check A1_NothingSmudged for 3 but exactly 1 Raster, 7 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 1 Zone, 1 Connector, 2 Note, 7 Ink, 5 Item, 1 Curve, 4 Word, 3 Spot expect 0

// A2: the boxes that are read are the entities, each once and by its name.
assert A2_Boxes {
  Accepted => all w: Word | #((BoxInk <: word).w) = #(name.w)
}
check A2_Boxes for 4 but exactly 1 Raster, 4 Pos, 1 Line, 1 Entry, 0 Doc, 1 Zone, 1 Connector, 1 Note, 7 Ink, 5 Item, 1 Curve, 5 Word, 2 Spot expect 0

// A2: each order that is stated, all the way along, is read from left to right. The other way round
// does not hold: of boxes beside each other an order is seen that nobody stated.
assert A2_Order {
  Accepted => all r: Raster | ~name.(^ahead).name in readBefore[r]
}
check A2_Order for 4 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 0

// A2: the contours that are read are the zones: for every set of names as many of one as of the
// other, and no box of which it is in doubt whether it is in. In the scope are
// zones inside each other and zones that overlap with a member of their own each: `Reads*Zones`.
assert A2_Zones {
  Accepted => all r: Raster {
    readContours[r] = ZoneInk
    all k: ZoneInk | readSurelyIn[k, r] = readMaybeIn[k, r]
    all n: Zone | #{ k: readContours[r] | readMaybeIn[k, r] = n.members.name } = #{ m: Zone | m.members = n.members }
    all k: readContours[r] | some n: Zone | readMaybeIn[k, r] = n.members.name
  }
}
check A2_Zones for 3 but exactly 1 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 0

// A2: the edges that are read are the connectors, self-loops and parallel ones included. Each
// head that lands on a box is the end of one edge, that edge is a connector, every connector is
// read, there are as many of the one as of the other, and no line or head is of none. With two
// connectors, which is the scope, that settles how often each pair is read.
assert A2_EdgesAreConnectors {
  Accepted => all r: Raster {
    all q: arrivals[r] | some c: Connector | readEdge[q, r] = c.src.name -> c.dst.name
    no readLoose[r]
  }
}
check A2_EdgesAreConnectors for 1 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 2 Connector, 0 Note, 7 Ink, 3 Piece, 2 HeadInk, 2 Item, 2 Curve, 2 Word, 5 Spot expect 0

assert A2_ConnectorsAreEdges {
  Accepted => all r: Raster {
    all c: Connector | some q: arrivals[r] | readEdge[q, r] = c.src.name -> c.dst.name
    #arrivals[r] = #Connector
  }
}
check A2_ConnectorsAreEdges for 1 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 2 Connector, 0 Note, 6 Ink, 2 Piece, 2 HeadInk, 2 Item, 2 Curve, 2 Word, 4 Spot expect 0

// A2, with a joint in each of two lines, both self-loops on one box: every piece leads to one head, so the eye does not change
// lines where they bend.
assert A2_OneHeadToALine {
  Accepted => all r: Raster, p: Piece | one p.*(goesOn[r]) & arrivals[r]
}
check A2_OneHeadToALine for 1 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 1 Entity, 0 Zone, 2 Connector, 0 Note, 7 Ink, 4 Piece, 2 HeadInk, 1 Item, 2 Curve, 1 Word, 5 Spot expect 0

// A2, among strangers: a third box is at no end of a line that is not its own.
assert A2_LinesKeepOffStrangers {
  Accepted => all r: Raster, c: Connector, e: Entity - c.(src + dst), q: arrivals[r] |
    e.name not in readEdge[q, r].Word + Word.(readEdge[q, r])
}
check A2_LinesKeepOffStrangers for 1 but exactly 1 Raster, 6 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 1 Connector, 0 Note, 6 Ink, 2 Piece, 3 Item, 1 Curve, 3 Word, 3 Spot expect 0

// A3: in every vision the boxes that look alike are those of one group, and those that look like
// none are those without.
assert A3_Groups {
  Accepted => all v: Vision {
    readGroups[v] = { u, w: Word | some e, f: Entity | e.name = u and f.name = w and e.group = f.group }
    readUngrouped[v] = { e: Entity | no e.group }.name
  }
}
check A3_Groups for 4 but exactly 1 Raster, 4 Pos, 1 Line, 1 Entry, 0 Doc, 0 Zone, 0 Connector, 0 Note, 5 Ink, 4 Item, 0 Curve, 5 Word, 0 Spot expect 0

// A3: every floating label is read once, and is taken to be of its target and of nothing else.
assert A3_LabelsOfBoxes {
  Accepted => all r: Raster, n: Note | n.about in Entity => {
    one (TextInk <: word).(n.says)
    no readLabelEdges[(TextInk <: word).(n.says), r]
    readLabelBoxes[(TextInk <: word).(n.says), r] = n.about.name
  }
}
check A3_LabelsOfBoxes for 1 but exactly 1 Raster, 7 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 1 Connector, 1 Note, 7 Ink, 2 Piece, 2 TextInk, 4 Item, 1 Curve, 4 Word, 3 Spot expect 0

assert A3_LabelsOfLines {
  Accepted => all r: Raster, n: Note | n.about in Connector => {
    one (TextInk <: word).(n.says)
    no readLabelBoxes[(TextInk <: word).(n.says), r]
    one readLabelEdges[(TextInk <: word).(n.says), r]
    readEdge[readLabelEdges[(TextInk <: word).(n.says), r], r] = n.about.src.name -> n.about.dst.name
  }
}
check A3_LabelsOfLines for 1 but exactly 1 Raster, 7 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 2 Connector, 1 Note, 7 Ink, 2 Piece, 2 TextInk, 3 Item, 2 Curve, 3 Word, 4 Spot expect 0

// A4: a picture placed as it was offered is shown whole, and every word and colour of it can be made
// out. This is thin: `Placed` is defined as that.
assert A4_PlacedIsLegible {
  some Placed => no shownIllegible and all r: Raster | no shownCut[r]
}
check A4_PlacedIsLegible for 3 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 1 Zone, 1 Connector, 1 Note, 7 Ink, 4 Item, 1 Curve, 4 Word, 2 Spot expect 0

// A5, of a planned command: there is no `tympan fmt` (#512). This is a statement about a definition
// and not about the tool or the checker: for a writer that emits the entries in the order of their
// keys (`CanonicalWriter`, which is all it uses), formatting keeps the meaning, a second time changes
// nothing, and two files have the same formatted bytes exactly when they mean the same.
assert A5_PlannedWriter {
  all d: Doc | parse[d.fmt] = parse[d]
  all d: Doc | d.fmt.fmt.text = d.fmt.text
  all c, d: Doc | c.fmt.text = d.fmt.text <=> parse[c] = parse[d]
}
check A5_PlannedWriter for 1 but exactly 1 Raster, 1 Pos, 4 Line, 4 Entry, 5 Doc, 1 Hue, 1 Look, 3 Vision, 0 Item, 0 Ink, 0 Entity, 0 Spot expect 0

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
  // One spot for each place.
  all disj s, t: Spot | s.col != t.col or s.row != t.row
  // A piece is straight along an axis or bends within the box of its ends and one step round it.
  all p: Piece, r: Raster | p.x[r] in wide[span[p.(start + end)[r].col]] and p.y[r] in wide[span[p.(start + end)[r].row]]
  all p: Piece, r: Raster | p.start[r] != p.end[r]
  all p, q: Piece, r: Raster | q in p.shallow[r] => p in q.shallow[r] and p != q and q in p.(overlap[r])
  all h: HeadInk, r: Raster | h.tip[r].col in h.x[r] and h.tip[r].row in h.y[r]
  // A host's scale keeps the order of lengths.
  all p: Pos, q: p.^(pos/next) | q.(Host.scale) in p.(Host.scale).*(pos/next)
}

// T08: two zones with a common member, each with one of its own, and a stranger.
pred AcceptsOverlappingZones {
  Drawable and Accepted
  some disj m, n: Zone, disj e, f, g, h: Entity | m.members = e + f and n.members = f + g and h not in (m + n).members
}
run AcceptsOverlappingZones for 2 but exactly 2 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

// The same two shapes in the scope of the check A2_Zones, as the reader has them.
pred ReadsOverlappingZones {
  Drawable and Accepted
  some r: Raster, disj j, k: readContours[r] | some readSurelyIn[j, r] & readSurelyIn[k, r] and
    some readSurelyIn[j, r] - readMaybeIn[k, r] and some readSurelyIn[k, r] - readMaybeIn[j, r]
}
run ReadsOverlappingZones for 3 but exactly 1 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

pred ReadsNestedZones {
  Drawable and Accepted
  some r: Raster, disj j, k: readContours[r] | readMaybeIn[j, r] in readSurelyIn[k, r] and
    some readSurelyIn[j, r] and some readSurelyIn[k, r] - readMaybeIn[j, r]
}
run ReadsNestedZones for 3 but exactly 1 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 2 Zone, 0 Connector, 0 Note, 6 Ink, 6 Item, 0 Curve, 4 Word, 0 Spot expect 1

// T07: the source that one row cannot hold, with more height.
pred AcceptsZoneRoundStranger { Drawable and Accepted and ZoneRoundStranger }
run AcceptsZoneRoundStranger for 2 but exactly 2 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 1 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 3 Word, 0 Spot expect 1

pred AcceptsNestedZones {
  Drawable and Accepted
  some disj m, n: Zone | m.members in n.members and m.members != n.members
  ZoneInk in Opaque
}
run AcceptsNestedZones for 2 but exactly 2 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 2 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 2 Word, 0 Spot expect 1

// T06: a self-loop, a pair both ways, and two edges from one box to the same other one.
pred AcceptsSelfLoopAndReciprocal {
  Drawable and Accepted
  some disj e, f: Entity, disj c, d, k: Connector |
    c.src = e and c.dst = e and d.src = e and d.dst = f and k.src = f and k.dst = e and
    // The loop stands out from its box.
    all r: Raster | some (Layout.curve[c]).pieces.x[r] - wide[wide[Layout.box[e].rx[r]]]
}
run AcceptsSelfLoopAndReciprocal for 2 but exactly 2 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 3 Connector, 0 Note, 10 Ink, 5 Piece, 3 HeadInk, 2 Item, 3 Curve, 2 Word, 8 Spot expect 1

pred AcceptsParallelEdges {
  Drawable and Accepted
  some disj c, d: Connector | c.src = d.src and c.dst = d.dst and c.src != c.dst
}
run AcceptsParallelEdges for 2 but exactly 2 Raster, 8 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 2 Connector, 0 Note, 6 Ink, 2 Item, 2 Curve, 2 Word, 6 Spot expect 1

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
run AcceptsCrossing for 2 but exactly 2 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 0 Zone, 2 Connector, 0 Note, 9 Ink, 3 Piece, 4 Item, 2 Curve, 4 Word, 8 Spot expect 1

// A label of a line and a label of a box.
pred AcceptsLabels {
  Drawable and Accepted
  some n: Note | n.about in Connector and n.about.src != n.about.dst
  some n: Note | n.about in Entity
}
run AcceptsLabels for 2 but exactly 2 Raster, 14 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 1 Connector, 2 Note, 6 Ink, 4 Item, 1 Curve, 4 Word, 4 Spot expect 1

// Two groups whose hues blend without colour vision but not with it, told apart by a sign, and a
// box of no group.
pred AcceptsMonochromeGroups {
  Drawable and Accepted
  some disj e, f, g: Entity | no g.group and some e.group and some f.group and
    Kit.look[f.group].lookHue in Kit.look[e.group].lookHue.blends[Monochrome]
}
run AcceptsMonochromeGroups for 3 but exactly 2 Raster, 8 Pos, 1 Line, 1 Entry, 0 Doc, 0 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

pred AcceptsPlacement {
  Drawable and Honest and some Placed
  some Connector and some Zone and some Note
  some Ground.swallows
}
run AcceptsPlacement for 2 but exactly 2 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 1 Zone, 1 Connector, 1 Note, 6 Ink, 4 Item, 1 Curve, 3 Word, 4 Spot expect 1

// Two orders of the same entries, one with blank lines, and a third file that means less.
pred AcceptsReorderedSource {
  some disj c, d, e: Doc | parse[c] = parse[d] and c.text != d.text and some c.fmt.text - c.text and
    some d.fmt.text - d.text and parse[e] in parse[c] and parse[e] != parse[c] and #parse[e] > 1
}
run AcceptsReorderedSource for 1 but exactly 2 Raster, 1 Pos, 4 Line, 3 Entry, 5 Doc, 1 Hue, 1 Look, 3 Vision, 0 Item, 0 Ink, 0 Entity, 0 Spot expect 1

// ================================================================================================
// Figures that mislead, from an honest tool. Each is refused, and all gates but the one or two left
// out of its list hold. The last two are of a host: the figure is accepted, and not placed.
// ================================================================================================

// T07 in one row: drawn, and refused for the stranger.
pred RefusedNoRoom {
  Drawable and Honest and no Ok and OneRow and ZoneRoundStranger
  GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
  GateThrough and GateCross and GateAttribution and GateKit and GateOffer
}
run RefusedNoRoom for 2 but exactly 1 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 1 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 3 Word, 0 Spot expect 1

// A contour that is of no zone, with a box in it.
pred MisreadPhantomContour {
  some r: Raster {
    Drawable and Honest and no Ok and no Zone
    some readMaybeIn[readContours[r], r]
    GateCanvas and GateClear and GateTracks and GateChain and GateThrough and
    GateCross and GateZones and GateAttribution and GateKit and GateOffer
  }
}
run MisreadPhantomContour for 2 but exactly 1 Raster, 8 Pos, 1 Line, 1 Entry, 0 Doc, 0 Connector, 0 Note, 3 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A piece with a head that is of no connector and ends nowhere.
pred MisreadDanglingArrow {
  some r: Raster {
    Drawable and Honest and no Ok and no Connector
    some BoxInk and some h: HeadInk & readLoose[r] | no h.tip[r] & atBoxes[r]
    GateCanvas and GateClear and GateTracks and GateChain and GateThrough and
    GateCross and GateZones and GateAttribution and GateKit and GateOffer
  }
}
run MisreadDanglingArrow for 2 but exactly 1 Raster, 8 Pos, 1 Line, 1 Entry, 0 Doc, 0 Zone, 0 Note, 4 Ink, 2 Item, 0 Curve, 2 Word, 2 Spot expect 1

// A connector drawn into another box than it goes to.
pred MisreadWrongBox {
  some r: Raster {
    Drawable and Honest and no Ok
    some c: Connector, e: Entity - c.(src + dst) | some q: arrivals[r] | readEdge[q, r] = c.src.name -> e.name
    GateCovered and GateCanvas and GateClear and GateTracks and
    GateCross and GateZones and GateAttribution and GateKit and GateOffer
  }
}
run MisreadWrongBox for 2 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// #523: a curve that runs along another line for a stretch and leaves again, and the eye changes from one to the other.
pred MisreadShallowCrossing {
  some r: Raster {
    Drawable and Honest and no Ok
    some disj e, f: Entity | some q: arrivals[r] | e.name -> f.name in readEdge[q, r] and no c: Connector | c.src = e and c.dst = f
    GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
    GateThrough and GateZones and GateAttribution and GateKit and GateOffer
    all disj c, d: Connector | no c.(src + dst) & d.(src + dst)
    // The chords stand at a right angle: looking at them does not find it. One goes right across
    // and the boxes are small, which only helps the search.
    some p, q: Piece | p.start[r].row = p.end[r].row and q.start[r].col = q.end[r].col and
      p.x[r] = Pos and one p.y[r] and one q.x[r]
    all i: BoxItem | one i.rx[r] and one i.ry[r]
  }
}
run MisreadShallowCrossing for 1 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1

// #542: a line that leaves where the head of another lands: two heads on one line, or none.
pred MisreadSharedPort {
  some r: Raster {
    Drawable and Honest and no Ok
    no Piece.shallow
    some c, d: Connector | c.dst = d.src and c.src != d.dst
    some readLoose[r]
    GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
    GateThrough and GateZones and GateAttribution and GateKit and GateOffer
  }
}
run MisreadSharedPort for 2 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 2 Connector, 0 Note, 7 Ink, 3 Item, 2 Curve, 3 Word, 4 Spot expect 1

// Nested zones, the outer one filled and painted last: the inner one is not seen.
pred MisreadHiddenZone {
  some r: Raster {
    Drawable and Honest and no Ok
    some n: Zone | no k: readContours[r] | readMaybeIn[k, r] = n.members.name
    some disj m, n: Zone | m.members in n.members
    no BoxInk & Opaque
    GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
    GateThrough and GateCross and GateAttribution and GateKit and GateOffer
  }
}
run MisreadHiddenZone for 2 but exactly 1 Raster, 13 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 2 Zone, 0 Connector, 0 Note, 4 Ink, 4 Item, 0 Curve, 2 Word, 0 Spot expect 1

// Two groups and the neutral hue that are one grey, with nothing else to tell them apart.
pred MisreadInMonochrome {
  Drawable and Honest and no Ok
  some disj e, f: Entity | e.group != f.group and
    e.name -> f.name in readGroups[Monochrome] and e.name -> f.name not in readGroups[NormalVision]
  GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
  GateThrough and GateCross and GateZones and GateAttribution and GateOffer
}
run MisreadInMonochrome for 3 but exactly 1 Raster, 8 Pos, 1 Line, 1 Entry, 0 Doc, 0 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

// A label clear of everything, and nearer to another box than to its own.
pred MisreadLabel {
  some r: Raster {
    Drawable and Honest and no Ok
    some n: Note, e: Entity - n.about | readLabelBoxes[(TextInk <: word).(n.says), r] = e.name
    GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
    GateThrough and GateCross and GateZones and GateKit and GateOffer
  }
}
run MisreadLabel for 2 but exactly 1 Raster, 10 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 0 Connector, 1 Note, 3 Ink, 3 Item, 0 Curve, 3 Word, 0 Spot expect 1

// #504: a label of a line that is nearer to the box at the line's end than to the line: read as the
// box's.
pred MisreadLabelAtOwnEnd {
  some r: Raster {
    Drawable and Honest and no Ok
    some n: Note | n.about in Connector and readLabelBoxes[(TextInk <: word).(n.says), r] = n.about.src.name
    all t: TextItem, r: Raster | some t.of.pieces & near2[t, r]
    GateCovered and GateCanvas and GateClear and GateTracks and GateChain and
    GateThrough and GateCross and GateZones and GateKit and GateOffer
  }
}
run MisreadLabelAtOwnEnd for 2 but exactly 1 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 1 Connector, 1 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// #507: a host that shrinks an accepted picture until the words are too small, and one that
// shrinks it by less and does not mislead. Neither is a placement.
pred MisreadShrunkByHost {
  Drawable and Accepted and no Placed
  some Written & shownIllegible and Host.ground = Offer.ground
}
run MisreadShrunkByHost for 2 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

pred RefusedShrunkButLegible {
  some r: Raster {
    Drawable and Accepted and no Placed
    some Written and no shownIllegible and no shownCut[r] and Host.ground = Offer.ground
  }
}
run RefusedShrunkButLegible for 2 but exactly 1 Raster, 5 Pos, 1 Line, 1 Entry, 0 Doc, 1 Entity, 0 Zone, 0 Connector, 0 Note, 1 Ink, 1 Item, 0 Curve, 1 Word, 0 Spot expect 1

// ================================================================================================
// Limits: accepted figures that are misread, which no gate stops
// ================================================================================================

pred Without[a: Assumption] { Drawable and some Ok and Taken = Assumption - a }

// #543: a box that was not painted, and one that is not missed.
pred Limit_NotPainted {
  Without[AllPainted]
  some e: Entity | e.name not in BoxInk.word
  some BoxInk
}
run Limit_NotPainted for 2 but exactly 1 Raster, 6 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A contour painted too small to hold one of its members.
pred Limit_PaintedSmall {
  Without[FullSize]
  some r: Raster, n: Zone | no k: readContours[r] | readMaybeIn[k, r] = n.members.name
}
run Limit_PaintedSmall for 2 but exactly 1 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 1 Zone, 0 Connector, 0 Note, 3 Ink, 3 Item, 0 Curve, 2 Word, 0 Spot expect 1

// Two boxes with each other's words: the stated order is read the other way round.
pred Limit_WrongWords {
  Without[OwnWords]
  some r: Raster, e: Entity, f: e.ahead | f.name -> e.name in readBefore[r]
}
run Limit_WrongWords for 2 but exactly 1 Raster, 6 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A box of one group in the hue of another.
pred Limit_WrongColours {
  Without[OwnColours]
  some e, f: Entity | some e.group and some f.group and e.group != f.group and e.name -> f.name in readGroups[NormalVision]
}
run Limit_WrongColours for 3 but exactly 1 Raster, 6 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// The checker is told of a line to another box than the source says.
pred Limit_WrongClaims {
  Without[TrueClaims]
  some r: Raster, q: arrivals[r], c: Connector, e: Entity - c.(src + dst) | readEdge[q, r] = c.src.name -> e.name
}
run Limit_WrongClaims for 2 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// #544: two boxes with the same words. The line that is read could be of either.
pred Limit_SameWords {
  Without[UniqueWords]
  some r: Raster, q: arrivals[r], c: Connector, e: Entity - c.(src + dst) |
    e.name = c.src.name and c.dst.name != e.name and readEdge[q, r] = e.name -> c.dst.name
}
run Limit_SameWords for 2 but exactly 1 Raster, 9 Pos, 1 Line, 1 Entry, 0 Doc, 3 Entity, 0 Zone, 1 Connector, 0 Note, 5 Ink, 3 Item, 1 Curve, 3 Word, 2 Spot expect 1

// An order that is seen and not stated.
pred Limit_UnstatedOrder {
  Drawable and Accepted
  no ahead
  some r: Raster | some readBefore[r]
}
run Limit_UnstatedOrder for 2 but exactly 1 Raster, 6 Pos, 1 Line, 1 Entry, 0 Doc, 2 Entity, 0 Zone, 0 Connector, 0 Note, 2 Ink, 2 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A label with the border of a zone through it.
pred Limit_BorderOnWords {
  Drawable and Accepted
  some r: Raster, t: TextInk, k: ZoneInk | some inner[t.x[r]] & sides[k.x[r]] and t.y[r] in inner[k.y[r]]
}
run Limit_BorderOnWords for 2 but exactly 1 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 1 Entity, 1 Zone, 0 Connector, 1 Note, 3 Ink, 3 Item, 0 Curve, 2 Word, 0 Spot expect 1

// A line that ends on the middle of another. An eye sees a fork; `goesOn` joins lines at their ends.
pred Limit_TouchingLines {
  Drawable and Accepted
  some r: Raster, disj p, q: Piece, s: ends[p, r] - ends[q, r] |
    q not in p.*(goesOn[r]) and one q.y[r] and s.row in q.y[r] and s.col in inner[inner[q.x[r]]]
}
run Limit_TouchingLines for 2 but exactly 1 Raster, 11 Pos, 1 Line, 1 Entry, 0 Doc, 4 Entity, 0 Zone, 2 Connector, 0 Note, 8 Ink, 2 Piece, 2 HeadInk, 4 Item, 2 Curve, 4 Word, 4 Spot expect 1
