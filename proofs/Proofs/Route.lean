import Proofs.Check

/-!
# The rules about routes

What G006 to G009 forbid, stated over items and edges without reference to the code, and that
each rule reports all of it. The sections follow one pattern: the predicates the rule asks
(each exactly), the pair, the inner pass, the outer pass.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## What the rules talk about -/

def HasArea (r : geom.Rect) : Prop := r.x0.val < r.x1.val ∧ r.y0.val < r.y1.val

/-- Both have area and less than `least` lies between them on both axes. -/
def Nearer (least : Int) (a b : geom.Rect) : Prop := HasArea a ∧ HasArea b ∧ Close least a b

/-- Wider than it is high, with some height: a segment that runs across. -/
def Across (r : geom.Rect) : Prop :=
  0 < r.y1.val - r.y0.val ∧ r.y1.val - r.y0.val < r.x1.val - r.x0.val

/-- Higher than it is wide, with some width: a segment that runs down. -/
def Down (r : geom.Rect) : Prop :=
  0 < r.x1.val - r.x0.val ∧ r.x1.val - r.x0.val < r.y1.val - r.y0.val

/-- An across segment and a down segment of one width meet in the square of that width, at an
end of each. -/
def Cornered (a d : geom.Rect) : Prop :=
  Across a ∧ Down d ∧ d.x1.val - d.x0.val = a.y1.val - a.y0.val ∧
  max a.x0.val d.x0.val < min a.x1.val d.x1.val ∧
  max a.y0.val d.y0.val < min a.y1.val d.y1.val ∧
  min a.x1.val d.x1.val - max a.x0.val d.x0.val = a.y1.val - a.y0.val ∧
  min a.y1.val d.y1.val - max a.y0.val d.y0.val = a.y1.val - a.y0.val ∧
  (max a.x0.val d.x0.val = a.x0.val ∨ min a.x1.val d.x1.val = a.x1.val) ∧
  (max a.y0.val d.y0.val = d.y0.val ∨ min a.y1.val d.y1.val = d.y1.val)

/-- Two segments join at a corner. -/
def Joins (a b : geom.Rect) : Prop := Cornered a b ∨ Cornered b a

/-- The line from `low` to `high` goes at least `by'` past both `lo` and `hi`. -/
def GoesPast (low high lo hi by' : Int) : Prop := by' ≤ lo - low ∧ by' ≤ high - hi

def CrossesOver (a d : geom.Rect) : Prop :=
  Across a ∧ Down d ∧ GoesPast a.x0.val a.x1.val d.x0.val d.x1.val (a.y1.val - a.y0.val) ∧
  GoesPast d.y0.val d.y1.val a.y0.val a.y1.val (d.x1.val - d.x0.val)

/-- Two segments that cross, each going a stroke past the other on both sides. -/
def Crossing (a b : scene.Item) : Prop :=
  a.role = .Segment ∧ b.role = .Segment ∧ (CrossesOver a.rect b.rect ∨ CrossesOver b.rect a.rect)

def Painted (it : scene.Item) : Prop := it.role = .Segment ∨ it.role = .Mark

/-- The edge an item belongs to. -/
def edgeOf (s : scene.Scene) (it : scene.Item) : Option scene.Edge :=
  it.edge.bind (fun e => s.edges.val[e.val]?)

/-! ### One trunk (G007)

A leg of an edge is one of its segments, counted from the end two edges share: from `from`
(`fromStart`) or from `to`. -/

/-- A count from that end as a count from `from`, and back. -/
def Place (edge : scene.Edge) (fromStart : Bool) (n : Nat) : Nat :=
  if fromStart then n else edge.count.val - 1 - n

/-- The rectangle of leg `n`, if the edge has one. -/
def legAt (s : scene.Scene) (edge : scene.Edge) (fromStart : Bool) (n : Nat) :
    Option geom.Rect :=
  if n < edge.count.val then
    (s.items.val[edge.first.val + Place edge fromStart n]?).map (·.rect)
  else none

/-- Both legs are there, and are one rectangle. -/
def SameLeg (a b : Option geom.Rect) : Prop := ∃ x, a = some x ∧ b = some x

/-- Both legs are there, and the second is all on the first. -/
def Holds (a b : Option geom.Rect) : Prop := ∃ x y, a = some x ∧ b = some y ∧ Within x y

/-- The two edges use one port at that end: one of their first legs is all on the other. -/
def OnePort (s : scene.Scene) (a b : scene.Edge) (fromStart : Bool) : Prop :=
  Holds (legAt s a fromStart 0) (legAt s b fromStart 0) ∨
  Holds (legAt s b fromStart 0) (legAt s a fromStart 0)

/-- The first `p` legs of the two are the same, one for one, and the next ones are not. -/
def CommonLegs (s : scene.Scene) (a b : scene.Edge) (fromStart : Bool) (p : Nat) : Prop :=
  (∀ n < p, SameLeg (legAt s a fromStart n) (legAt s b fromStart n)) ∧
  ¬SameLeg (legAt s a fromStart p) (legAt s b fromStart p)

/-- Segment `i` of one edge and segment `j` of another are on the run from that end: legs up to
the parting ones, or the next leg of the one that turns off against the one that goes on. -/
def RunPair (s : scene.Scene) (i : Nat) (first : scene.Edge) (j : Nat) (second : scene.Edge)
    (fromStart : Bool) : Prop :=
  ∃ p, CommonLegs s first second fromStart p ∧ (p = 0 → OnePort s first second fromStart) ∧
    ((Place first fromStart (i - first.first.val) ≤ p ∧
        Place second fromStart (j - second.first.val) ≤ p) ∨
      (Place second fromStart (j - second.first.val) = p ∧
        Place first fromStart (i - first.first.val) = p + 1 ∧
        Holds (legAt s second fromStart p) (legAt s first fromStart p)) ∨
      (Place first fromStart (i - first.first.val) = p ∧
        Place second fromStart (j - second.first.val) = p + 1 ∧
        Holds (legAt s first fromStart p) (legAt s second fromStart p)))

/-- Two segments on a run from an end their edges share. -/
def SharedLegs (s : scene.Scene) (i : Nat) (first : scene.Edge) (j : Nat)
    (second : scene.Edge) : Prop :=
  (first.«from» = second.«from» ∧ RunPair s i first j second true) ∨
  (first.to = second.to ∧ RunPair s i first j second false)

/-- The mark is on the last leg of the edge, at the box it goes to. -/
def Arrives (s : scene.Scene) (mark : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ last box, legAt s edge false 0 = some last ∧ s.items.val[edge.to.val]? = some box ∧
    Meet mark last ∧ Nearer 1024 mark box.rect

/-- The mark is on the first leg of the edge, at the box it comes from. -/
def Leaves (s : scene.Scene) (mark : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ first box, legAt s edge true 0 = some first ∧ s.items.val[edge.«from».val]? = some box ∧
    Meet mark first ∧ Nearer 1024 mark box.rect

/-- A head: a mark at one of the boxes of its edge. Any other mark is a corner. -/
def IsHead (s : scene.Scene) (it : scene.Item) (edge : scene.Edge) : Prop :=
  it.role = .Mark ∧ (Arrives s it.rect edge ∨ Leaves s it.rect edge)

/-- Two heads that are one, at a shared port, or that both arrive by one port. -/
def SharedHeads (s : scene.Scene) (x : geom.Rect) (first : scene.Edge) (y : geom.Rect)
    (second : scene.Edge) : Prop :=
  (x = y ∧ ((first.«from» = second.«from» ∧ OnePort s first second true) ∨
      (first.to = second.to ∧ OnePort s first second false))) ∨
  ((first.to = second.to ∧ OnePort s first second false) ∧ Arrives s x first ∧
    Arrives s y second)

/-- Segment `j` of `edge` is on the run it has in common with `mate` from that end. -/
def OnRun (s : scene.Scene) (j : Nat) (edge mate : scene.Edge) (fromStart : Bool) : Prop :=
  ∃ p, CommonLegs s edge mate fromStart p ∧ OnePort s edge mate fromStart ∧
    Place edge fromStart (j - edge.first.val) ≤ p

/-- The edge has a mark in this place. -/
def HasMark (s : scene.Scene) (edge : Option Usize) (mark : geom.Rect) : Prop :=
  ∃ it ∈ s.items.val, it.role = .Mark ∧ it.edge = edge ∧ it.rect = mark

/-- A head of `first` may lie on what stands on segments `low` to `high` of `second`. -/
def SharedHead (s : scene.Scene) (mark : geom.Rect) (first : scene.Edge) (low high : Nat)
    (second : scene.Edge) (other : Option Usize) : Prop :=
  (first.to = second.to ∧ Arrives s mark first ∧ OnRun s low second first false ∧
    OnRun s high second first false) ∨
  (first.«from» = second.«from» ∧ HasMark s other mark ∧ OnRun s low second first true ∧
    OnRun s high second first true)

/-- Segment `k` of the edge meets the rectangle. -/
def Touches (s : scene.Scene) (r : geom.Rect) (edge : scene.Edge) (k : Nat) : Prop :=
  edge.first.val ≤ k ∧ k < edge.first.val + edge.count.val ∧
  ∃ segment, s.items.val[k]? = some segment ∧ Meet r segment.rect

/-- The first and last segment item `i` stands on: a segment stands on itself, a mark on the
segments of its edge that it meets. -/
def StandsOn (s : scene.Scene) (i : Nat) (it : scene.Item) (edge : scene.Edge)
    (low high : Nat) : Prop :=
  (it.role = .Segment ∧ low = i ∧ high = i) ∨
  (it.role ≠ .Segment ∧ Touches s it.rect edge low ∧ Touches s it.rect edge high ∧
    ∀ k, Touches s it.rect edge k → low ≤ k ∧ k ≤ high)

/-- What two edges of one trunk may have in one place. -/
def SharedInk (s : scene.Scene) (i : Nat) (a : scene.Item) (first : scene.Edge) (j : Nat)
    (b : scene.Item) (second : scene.Edge) : Prop :=
  (IsHead s a first ∧ IsHead s b second ∧ SharedHeads s a.rect first b.rect second) ∨
  (IsHead s a first ∧ ¬IsHead s b second ∧
    ∃ low high, StandsOn s j b second low high ∧
      SharedHead s a.rect first low high second b.edge) ∨
  (¬IsHead s a first ∧ IsHead s b second ∧
    ∃ low high, StandsOn s i a first low high ∧
      SharedHead s b.rect second low high first a.edge) ∨
  (¬IsHead s a first ∧ ¬IsHead s b second ∧
    ∃ n o m q, StandsOn s i a first n o ∧ StandsOn s j b second m q ∧
      SharedLegs s n first m second ∧ SharedLegs s n first q second ∧
      SharedLegs s o first m second ∧ SharedLegs s o first q second)

/-- Items `i` and `j` are where two edges of one trunk run as one line. -/
def SharedTrunk (s : scene.Scene) (i : Nat) (a : scene.Item) (j : Nat) (b : scene.Item) :
    Prop :=
  ∃ first second, edgeOf s a = some first ∧ edgeOf s b = some second ∧
    (∃ t, first.trunk = some t ∧ second.trunk = some t) ∧
    SharedInk s i a first j b second

/-- Box `j` holds an end of the edge. -/
def HoldsEnd (s : scene.Scene) (j : Nat) (edge : scene.Edge) : Prop :=
  Anc s j edge.«from».val ∨ Anc s j edge.to.val

def lastOf (edge : scene.Edge) : Nat := edge.first.val + edge.count.val - 1

/-- The box a segment or mark is joined to, and so may touch. -/
def JoinedTo (i : Nat) (role : scene.Role) (edge : scene.Edge) (j : Nat) : Prop :=
  (role = .Segment ∧ ((i = edge.first.val ∧ j = edge.«from».val) ∨
    (i = lastOf edge ∧ j = edge.to.val))) ∨
  (role = .Mark ∧ (j = edge.«from».val ∨ j = edge.to.val))

/-- The four sides of a box's border: what is outside its slot, side by side. -/
def topOf (outer inner : geom.Rect) : geom.Rect := { outer with y1 := inner.y0 }
def bottomOf (outer inner : geom.Rect) : geom.Rect := { outer with y0 := inner.y1 }
def leftOf (outer inner : geom.Rect) : geom.Rect := { outer with x1 := inner.x0 }
def rightOf (outer inner : geom.Rect) : geom.Rect := { outer with x0 := inner.x1 }

/-- `side` is a side of the border that runs the way the segment does. -/
def RunningSide (segment outer inner side : geom.Rect) : Prop :=
  (segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val ∧
    (side = topOf outer inner ∨ side = bottomOf outer inner)) ∨
  (segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val ∧
    (side = leftOf outer inner ∨ side = rightOf outer inner))

def transposedRect (r : geom.Rect) : geom.Rect := { x0 := r.y0, y0 := r.x0, x1 := r.y1, y1 := r.x1 }

/-- The low (or high) end of an across segment is on a side of the box, within its height: on
the outer side, or, where the box holds the other end too, on the inner side. -/
def AcrossEndOn (seg : geom.Rect) (low : Bool) (box : geom.Rect) (inside : Prop) : Prop :=
  box.x0.val < box.x1.val ∧ box.y0.val ≤ seg.y0.val ∧ seg.y1.val ≤ box.y1.val ∧
  ((if low then seg.x0.val else seg.x1.val) = (if low then box.x1.val else box.x0.val) ∨
    (inside ∧ (if low then seg.x0.val else seg.x1.val) =
      (if low then box.x0.val else box.x1.val)))

def EndOn (seg : geom.Rect) (low : Bool) (box : geom.Rect) (inside : Prop) : Prop :=
  (Across seg ∧ AcrossEndOn seg low box inside) ∨
  (Down seg ∧ AcrossEndOn (transposedRect seg) low (transposedRect box) inside)

/-- The end of `seg` is where `other` turns off it. -/
def ContinuedAt (seg : geom.Rect) (low : Bool) (other : geom.Rect) : Prop :=
  Joins seg other ∧
  ((Across seg ∧ (if low then other.x0.val = seg.x0.val else other.x1.val = seg.x1.val)) ∨
   (Down seg ∧ (if low then other.y0.val = seg.y0.val else other.y1.val = seg.y1.val)))

/-- Some end of `seg` is on the box and is not where the neighbouring segment turns off. -/
def FreeEndOn (seg : geom.Rect) (neighbour : Option geom.Rect) (box : geom.Rect)
    (inside : Prop) : Prop :=
  ∃ low, EndOn seg low box inside ∧ ∀ other, neighbour = some other → ¬ContinuedAt seg low other

def rectAt (s : scene.Scene) (i : Nat) : Option geom.Rect := (s.items.val[i]?).map (·.rect)

/-- The segment reaches the box its edge comes from. -/
def StartsAt (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ box, rectAt s edge.«from».val = some box ∧
    FreeEndOn seg (if 1 < edge.count.val then rectAt s (edge.first.val + 1) else none) box
      (Anc s edge.«from».val edge.to.val)

/-- One segment with one end on each of the two boxes. -/
def SpansBoth (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) (target : geom.Rect) : Prop :=
  ∃ box, rectAt s edge.«from».val = some box ∧ ∃ low,
    EndOn seg low box (Anc s edge.«from».val edge.to.val) ∧
    EndOn seg (!low) target (Anc s edge.to.val edge.«from».val)

/-- The segment reaches the box its edge goes to; a single segment that starts on the first box
must do so at its other end. -/
def EndsAt (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ target, rectAt s edge.to.val = some target ∧
    (1 < edge.count.val →
      FreeEndOn seg (rectAt s (lastOf edge - 1)) target (Anc s edge.to.val edge.«from».val)) ∧
    (¬1 < edge.count.val →
      (StartsAt s seg edge → SpansBoth s seg edge target) ∧
      (¬StartsAt s seg edge → FreeEndOn seg none target (Anc s edge.to.val edge.«from».val)))

/-! ### The violations -/

/-- G006: a segment or mark is too near a box that holds neither end of its edge, or a segment
runs along the border of one that does. -/
def ThroughBox (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it edge other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    edgeOf s it = some edge ∧ other.role = .Box ∧ v = (.EdgeThroughBox, i, some j) ∧
    ((¬HoldsEnd s j edge ∧
        ∀ least : Int, (JoinedTo i it.role edge j → least = 0) →
          (¬JoinedTo i it.role edge j → least = 1024) → Nearer least it.rect other.rect) ∨
      (HoldsEnd s j edge ∧ it.role = .Segment ∧
        ∃ side, RunningSide it.rect other.rect other.slot side ∧ Nearer 1024 it.rect side))

/-- G007: segments or marks of two edges are too near, and are neither a crossing nor a shared
trunk. -/
def Overlapping (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, i < j ∧ s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    Painted other ∧ other.edge ≠ it.edge ∧ ¬SharedTrunk s i it j other ∧ ¬Crossing it other ∧
    v = (.EdgeOverlap, i, some j) ∧ Nearer 1024 it.rect other.rect

/-- G008: a segment or mark is too near a label's room. -/
def OverLabel (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    other.role = .Label ∧ v = (.EdgeOverLabel, i, some j) ∧ Nearer 1024 it.rect (roomOf other)

/-- G009, about segment `i` and item `j`. -/
def BrokenAt (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it edge other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧
    it.role = .Segment ∧ edgeOf s it = some edge ∧ v = (.RouteBroken, i, some j) ∧
    ((other.role = .Segment ∧ other.edge = it.edge ∧
        ((j = i + 1 ∧ ¬Joins it.rect other.rect) ∨ (i + 1 < j ∧ Meet it.rect other.rect))) ∨
      (other.role = .Box ∧
        ((i = edge.first.val ∧ j = edge.«from».val ∧ ¬StartsAt s it.rect edge) ∨
          (i = lastOf edge ∧ j = edge.to.val ∧ ¬EndsAt s it.rect edge))))

/-- Two rectangles touch or overlap: their gaps are at most zero on both axes. -/
def Contact (a b : geom.Rect) : Prop :=
  b.x0.val ≤ a.x1.val ∧ a.x0.val ≤ b.x1.val ∧ b.y0.val ≤ a.y1.val ∧ a.y0.val ≤ b.y1.val

/-- G009, about mark `i` meeting a non-incident segment or another mark of its own edge. -/
def MarkBrokenAt (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it edge other lo hi, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧
    it.role = .Mark ∧ edgeOf s it = some edge ∧ other.edge = it.edge ∧
    StandsOn s i it edge lo hi ∧ v = (.RouteBroken, i, some j) ∧
    Contact it.rect other.rect ∧
    ((other.role = .Segment ∧ (j < hi - 1 ∨ lo + 1 < j)) ∨
      (other.role = .Mark ∧ i < j ∧ ∃ lo2 hi2, StandsOn s j other edge lo2 hi2 ∧
        ((hi < lo2 ∨ hi2 < lo) ∨ IsHead s it edge ∨ IsHead s other edge)))

/-- G009: a mark that meets no segment of its edge. -/
def Hanging (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ it edge, s.items.val[i]? = some it ∧ it.role = .Mark ∧ edgeOf s it = some edge ∧
    v = (.RouteBroken, i, none) ∧
    ∀ k segment, edge.first.val ≤ k → k < edge.first.val + edge.count.val →
      s.items.val[k]? = some segment → ¬Meet it.rect segment.rect

/-- Everything the rules about routes forbid. -/
def ViolatesRoute (s : scene.Scene) (v : Subject) : Prop :=
  (∃ i j, ThroughBox s i j v) ∨ (∃ i j, Overlapping s i j v) ∨ (∃ i j, OverLabel s i j v) ∨
  (∃ i j, BrokenAt s i j v) ∨ (∃ i, Hanging s i v) ∨ (∃ i j, MarkBrokenAt s i j v)

/-! ## Shared predicates -/

/-! The shapes `&&` and `||` translate into. -/

theorem decide_spec (c : Prop) [Decidable c] :
    (ok (decide c) : Result Bool) ⦃ b => (b = true ↔ c) ⦄ := by
  simp [WP.spec_ok]

theorem and_spec (c : Prop) [Decidable c] (m : Result Bool) (q : Prop)
    (h : c → m ⦃ b => (b = true ↔ q) ⦄) :
    (if c then m else ok false) ⦃ b => (b = true ↔ c ∧ q) ⦄ := by
  split
  · rename_i t
    exact WP.spec_mono (h t) (fun b hb => by simp [hb, t])
  · rename_i t
    simp [WP.spec_ok, t]

theorem or_spec (c : Prop) [Decidable c] (m : Result Bool) (q : Prop)
    (h : ¬c → m ⦃ b => (b = true ↔ q) ⦄) :
    (if c then ok true else m) ⦃ b => (b = true ↔ c ∨ q) ⦄ := by
  split
  · rename_i t
    simp [WP.spec_ok, t]
  · rename_i t
    exact WP.spec_mono (h t) (fun b hb => by simp [hb, t])

theorem has_area_spec (r : geom.Rect) :
    route.has_area r ⦃ b => (b = true ↔ HasArea r) ⦄ := by
  unfold route.has_area HasArea
  apply WP.spec_bind (width_spec r)
  intro w hw
  split
  · apply WP.spec_bind (height_spec r)
    intro h hh
    simp only [WP.spec_ok, decide_eq_true_eq]
    unfold clamp at hw hh
    have : 0 < w.val := by scalar_tac
    constructor
    · intro t
      have : 0 < h.val := by scalar_tac
      omega
    · intro t
      have : 0 < h.val := by omega
      scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    unfold clamp at hw
    have : w.val ≤ 0 := by scalar_tac
    omega

theorem ink_gap_val : INK_GAP.val = 1024 := by
  simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]

theorem require_clear_spec (rule : scene.Rule) (least : I32) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_clear rule least i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (rule, i.val, some j.val) ∧ Nearer least.val a b) ⦄ := by
  unfold route.require_clear Nearer Close
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  obtain ⟨m, hm, hm'⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, hn'⟩ := returns (has_area_spec b)
  have not_needed : (m = false ∨ n = false ∨ ¬gx < least ∨ ¬gy < least) →
      Appends out.val out.val 1 (fun v => v = (rule, i.val, some j.val) ∧ HasArea a ∧ HasArea b ∧
        max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val) < least.val ∧
        max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val) < least.val) := by
    intro h
    refine Appends.refl (fun v ⟨_, p, q, x, y⟩ => ?_)
    rcases h with h | h | h | h
    · rw [hm'.mpr p] at h; cases h
    · rw [hn'.mpr q] at h; cases h
    · exact h (by scalar_tac)
    · exact h (by scalar_tac)
  simp only [hm, hn, Std.bind_ok, lift]
  cases m with
  | false => exact (WP.spec_ok _).mpr (not_needed (Or.inl rfl))
  | true =>
    cases n with
    | false => exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inl rfl)))
    | true =>
      simp only [ite_true]
      split
      swap
      · exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inr (Or.inl (by assumption)))))
      split
      swap
      · exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inr (Or.inr (by assumption)))))
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      rw [hr]
      refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
      rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

theorem intersection_value (a b : geom.Rect) :
    geom.intersection a b ⦃ o =>
      (o = none ↔ ¬(max a.x0.val b.x0.val < min a.x1.val b.x1.val ∧
        max a.y0.val b.y0.val < min a.y1.val b.y1.val)) ∧
      ∀ c, o = some c → c.x0.val = max a.x0.val b.x0.val ∧ c.y0.val = max a.y0.val b.y0.val ∧
        c.x1.val = min a.x1.val b.x1.val ∧ c.y1.val = min a.y1.val b.y1.val ⦄ := by
  unfold geom.intersection
  have hg := greater_spec
  have hl := lesser_spec
  step*
  all_goals simp_all <;> scalar_tac

theorem require_disjoint_spec (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_disjoint rule i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (rule, i.val, some j.val) ∧ Meet a b) ⦄ := by
  unfold route.require_disjoint
  apply WP.spec_bind (intersection_spec a b)
  intro o ho
  cases o with
  | none => exact (WP.spec_ok _).mpr (Appends.refl (fun _ h => ho h.2))
  | some c =>
    apply WP.spec_bind (width_spec c)
    intro dx _
    apply WP.spec_bind (height_spec c)
    intro dy _
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    rw [hr]
    refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
    rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

theorem require_separated_spec (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_separated rule i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (rule, i.val, some j.val) ∧ Contact a b) ⦄ := by
  unfold route.require_separated
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  split
  swap
  · refine (WP.spec_ok _).mpr (Appends.refl (fun _ h => ?_))
    have : 0 < gx.val := by scalar_tac
    unfold Contact at h; omega
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  split
  swap
  · refine (WP.spec_ok _).mpr (Appends.refl (fun _ h => ?_))
    have : 0 < gy.val := by scalar_tac
    unfold Contact at h; omega
  apply WP.spec_bind (intersection_spec a b)
  intro o _
  apply WP.spec_bind (Pₘ := fun _ : I32 × I32 => True)
  · cases o with
    | none => simp [WP.spec_ok]
    | some c =>
      apply WP.spec_bind (width_spec c)
      intro _ _
      apply WP.spec_bind (height_spec c)
      intro _ _
      simp [WP.spec_ok]
  rintro ⟨dx, dy⟩ _
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  rw [hr]
  refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
  rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

theorem axis_spec (r : geom.Rect) (h : InRange r) :
    route.convention.axis r ⦃ o => (o = some .Across ↔ Across r) ∧ (o = some .Down ↔ Down r) ⦄ := by
  unfold route.convention.axis Across Down
  apply WP.spec_bind (width_exact r h)
  intro w hw
  apply WP.spec_bind (height_exact r h)
  intro ht hh
  repeat' split
  all_goals simp only [WP.spec_ok, reduceCtorEq, Option.some.injEq, false_iff, true_iff,
    iff_true, iff_false]
  all_goals constructor
  all_goals scalar_tac

theorem painted_spec (role : scene.Role) :
    route.is_painted_route role ⦃ b => (b = true ↔ role = .Segment ∨ role = .Mark) ⦄ := by
  unfold route.is_painted_route
  cases role <;> simp [WP.spec_ok]

theorem edge_of_spec (s : scene.Scene) (it : scene.Item) :
    route.edge_of s it ⦃ o => o = edgeOf s it ⦄ := by
  unfold route.edge_of edgeOf
  cases it.edge with
  | none => simp [WP.spec_ok]
  | some e =>
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, Option.bind_some]
    cases s.edges.val[e.val]? <;> simp [WP.spec_ok]

theorem same_index_iff (a b : Option Usize) :
    scene.same_index a b ⦃ r => (r = true ↔ a = b) ⦄ := same_index_spec a b

theorem last_of_spec (s : scene.Scene) (edge : scene.Edge)
    (h : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.last_of edge ⦃ r => r.val = lastOf edge ⦄ := by
  unfold route.last_of lastOf
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  simp only [lift, Std.bind_ok, WP.spec_ok]
  rw [sat_sub_val, sat_add_val]
  have : (1#usize).val = 1 := by simp
  omega

/-! ## G006 -/

theorem near_spec (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    route.near a b ⦃ r => (r = true ↔ Nearer 1024 a b) ⦄ := by
  unfold route.near Nearer Close
  obtain ⟨m, hm, hm'⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, hn'⟩ := returns (has_area_spec b)
  simp only [hm, hn, Std.bind_ok, ← hm', ← hn']
  cases m with
  | false => simp [WP.spec_ok]
  | true =>
    cases n with
    | false => simp [WP.spec_ok]
    | true =>
      simp only [ite_true, true_and]
      apply WP.spec_bind (gap_x_exact a b ha hb)
      intro gx hgx
      split
      · apply WP.spec_bind (gap_y_exact a b ha hb)
        intro gy hgy
        have g := ink_gap_val
        simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · have g := ink_gap_val
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac

/-- What `run_along` answers: nothing only if no side that runs the segment's way is near, and
otherwise a side that is. -/
def RunsAlong (segment outer inner : geom.Rect) (o : Option geom.Rect) : Prop :=
  match o with
  | none => ∀ side, RunningSide segment outer inner side → ¬Nearer 1024 segment side
  | some side => Nearer 1024 segment side ∧ InRange side ∧ RunningSide segment outer inner side

theorem run_along_spec (segment outer inner : geom.Rect) (hs : InRange segment)
    (ho : InRange outer) (hi : InRange inner) :
    route.run_along segment outer inner ⦃ o => RunsAlong segment outer inner o ⦄ := by
  have top : InRange (topOf outer inner) := ⟨ho.1, ho.2.1, ho.2.2.1, hi.2.1⟩
  have bottom : InRange (bottomOf outer inner) := ⟨ho.1, hi.2.2.2, ho.2.2.1, ho.2.2.2⟩
  have left : InRange (leftOf outer inner) := ⟨ho.1, ho.2.1, hi.1, ho.2.2.2⟩
  have right : InRange (rightOf outer inner) := ⟨hi.2.2.1, ho.2.1, ho.2.2.1, ho.2.2.2⟩
  obtain ⟨b1, h1, k1⟩ := returns (near_spec segment _ hs top)
  obtain ⟨b2, h2, k2⟩ := returns (near_spec segment _ hs bottom)
  obtain ⟨b3, h3, k3⟩ := returns (near_spec segment _ hs left)
  obtain ⟨b4, h4, k4⟩ := returns (near_spec segment _ hs right)
  unfold route.run_along
  apply WP.spec_bind (width_exact segment hs)
  intro w hw
  apply WP.spec_bind (height_exact segment hs)
  intro h hh
  unfold topOf at h1 k1 top
  unfold bottomOf at h2 k2 bottom
  unfold leftOf at h3 k3 left
  unfold rightOf at h4 k4 right
  have across : (w ≥ h) ↔
      segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val := by
    constructor <;> intro t <;> scalar_tac
  have upright : (h ≥ w) ↔
      segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [h1, h2, h3, h4, Std.bind_ok, across, upright]
  repeat' split
  all_goals simp only [WP.spec_ok, RunsAlong, RunningSide, topOf, bottomOf, leftOf, rightOf]
  all_goals first
    | (refine ⟨?_, ?_, ?_⟩
       · simp_all
       · assumption
       · simp_all)
    | (rintro side (⟨a, rfl | rfl⟩ | ⟨a, rfl | rfl⟩) <;> simp_all)

theorem holds_an_end_spec (s : scene.Scene) (hs : ParentsEarlier s) (j : Usize)
    (edge : scene.Edge) :
    route.holds_an_end s j edge ⦃ r => (r = true ↔ HoldsEnd s j.val edge) ⦄ := by
  unfold route.holds_an_end HoldsEnd
  obtain ⟨x, hx, hx'⟩ := returns (is_ancestor_spec s hs j edge.«from»)
  obtain ⟨y, hy, hy'⟩ := returns (is_ancestor_spec s hs j edge.to)
  simp only [hx, hy, Std.bind_ok, ← hx', ← hy']
  cases x <;> simp [WP.spec_ok]

/-- Whether segment `i` is the end of the edge that `j` is at. -/
theorem either_end_spec (s : scene.Scene) (i : Usize) (edge : scene.Edge) (j : Usize)
    (h : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.either_end i edge j ⦃ b => (b = true ↔ JoinedTo i.val .Segment edge j.val) ⦄ := by
  unfold route.either_end JoinedTo
  obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge h)
  have a : (i = edge.first) ↔ i.val = edge.first.val := by
    constructor <;> intro t <;> scalar_tac
  have b : (j = edge.«from») ↔ j.val = edge.«from».val := by
    constructor <;> intro t <;> scalar_tac
  have c : (i = l) ↔ i.val = lastOf edge := by
    rw [← hl']; constructor <;> intro t <;> scalar_tac
  have d : (j = edge.to) ↔ j.val = edge.to.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [hl, Std.bind_ok, a, c]
  repeat' split
  all_goals simp_all [WP.spec_ok]
  all_goals split <;> simp_all [WP.spec_ok]

theorem least_from_box_spec (s : scene.Scene) (i : Usize) (role : scene.Role)
    (edge : scene.Edge) (j : Usize) (h : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.least_from_box i role edge j ⦃ r =>
      (JoinedTo i.val role edge j.val → r.val = 0) ∧
      (¬JoinedTo i.val role edge j.val → r.val = 1024) ⦄ := by
  have g := ink_gap_val
  have finish : ∀ (joined : Bool), (joined = true ↔ JoinedTo i.val role edge j.val) →
      (if joined then ok 0#i32 else ok INK_GAP : Result I32) ⦃ r =>
        (JoinedTo i.val role edge j.val → r.val = 0) ∧
        (¬JoinedTo i.val role edge j.val → r.val = 1024) ⦄ := by
    intro joined hj
    cases joined with
    | true =>
      simp only [ite_true, WP.spec_ok]
      exact ⟨fun _ => rfl, fun n => absurd (hj.mp rfl) n⟩
    | false =>
      simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
      exact ⟨fun t => absurd (hj.mpr t) (by simp), fun _ => g⟩
  unfold route.least_from_box
  cases role <;> dsimp only <;> (try simp only [Std.bind_ok])
  case Box => exact finish false (by simp [JoinedTo])
  case Label => exact finish false (by simp [JoinedTo])
  case Curve => exact finish false (by simp [JoinedTo])
  case Segment =>
    apply WP.spec_bind (either_end_spec s i edge j h)
    exact finish
  case Mark =>
    have : route.either_index j edge.«from» j edge.to ⦃ b => (b = true ↔
        JoinedTo i.val .Mark edge j.val) ⦄ := by
      unfold route.either_index JoinedTo
      have b : (j = edge.«from») ↔ j.val = edge.«from».val := by
        constructor <;> intro t <;> scalar_tac
      have d : (j = edge.to) ↔ j.val = edge.to.val := by
        constructor <;> intro t <;> scalar_tac
      split <;> simp_all [WP.spec_ok]
    apply WP.spec_bind this
    exact finish

theorem box_met_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (j : Usize) (other : scene.Item)
    (hother : s.items.val[j.val]? = some other) (hbox : other.role = .Box)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.box_met s (i, item) edge (j, other) out
      ⦃ r => Appends out.val r.val 1 (ThroughBox s i.val j.val) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have rr := (w.items _ _ hother).rectInRange
  have rs := (w.items _ _ hother).slotInRange
  have inRun : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  have open_ : ∀ v, ThroughBox s i.val j.val v → v = (.EdgeThroughBox, i.val, some j.val) ∧
      ((¬HoldsEnd s j.val edge ∧
          ∀ least : Int, (JoinedTo i.val item.role edge j.val → least = 0) →
            (¬JoinedTo i.val item.role edge j.val → least = 1024) →
            Nearer least item.rect other.rect) ∨
        (HoldsEnd s j.val edge ∧ item.role = .Segment ∧
          ∃ side, RunningSide item.rect other.rect other.slot side ∧
            Nearer 1024 item.rect side)) := by
    rintro v ⟨it', edge', other', h1, h2, _, h4, _, hv, h⟩
    cases hit.symm.trans h1
    cases hother.symm.trans h2
    cases hedge.symm.trans h4
    exact ⟨hv, h⟩
  unfold route.box_met
  obtain ⟨x, hx, hx'⟩ := returns (holds_an_end_spec s hs j edge)
  obtain ⟨y, hy, hy'⟩ := returns (role_eq_spec item.role .Segment)
  change (do
    let b ← route.holds_an_end s j edge
    if b = true then do
        let b1 ← scene.Role.Insts.CoreCmpPartialEqRole.eq item.role scene.Role.Segment
        if b1 = true then do
            let o ← route.run_along item.rect other.rect other.slot
            match o with
              | none => ok out
              | some side =>
                route.require_clear scene.Rule.EdgeThroughBox INK_GAP i j item.rect side out
          else ok out
      else do
        let least ← route.least_from_box i item.role edge j
        route.require_clear scene.Rule.EdgeThroughBox least i j item.rect other.rect out)
    ⦃ r => Appends out.val r.val 1 (ThroughBox s i.val j.val) ⦄
  simp only [hx, Std.bind_ok]
  split
  · have holds : HoldsEnd s j.val edge := hx'.mp (by assumption)
    simp only [hy, Std.bind_ok]
    split
    · have seg : item.role = .Segment := hy'.mp (by assumption)
      apply WP.spec_bind (run_along_spec item.rect other.rect other.slot ri rr rs)
      intro o ho
      cases o with
      | none =>
        refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
        rcases (open_ v hv).2 with ⟨h, _⟩ | ⟨_, _, side, hside, near⟩
        · exact h holds
        · exact ho side hside near
      | some side =>
        obtain ⟨near, inrange, _⟩ := ho
        refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri inrange out room)
          (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
        exact ⟨(open_ v hv).1, by rw [ink_gap_val]; exact near⟩
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
      rcases (open_ v hv).2 with ⟨h, _⟩ | ⟨_, seg, _⟩
      · exact h holds
      · exact absurd (hy'.mpr seg) (by assumption)
  · have none : ¬HoldsEnd s j.val edge := fun h => absurd (hx'.mpr h) (by assumption)
    apply WP.spec_bind (least_from_box_spec s i item.role edge j inRun)
    intro least hl
    refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri rr out room)
      (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
    obtain ⟨e, h⟩ := open_ v hv
    rcases h with ⟨_, h⟩ | ⟨h, _⟩
    · exact ⟨e, h least.val hl.1 hl.2⟩
    · exact absurd h none

theorem boxes_met_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.boxes_met s i item edge out
      ⦃ r => Appends out.val r.val s.items.val.length
        (fun v => ∃ j, ThroughBox s i.val j v) ⦄ := by
  unfold route.boxes_met route.boxes_met_loop
  refine WP.spec_mono (scan_spec (route.boxes_met_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (ThroughBox s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.boxes_met_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Box)
    simp only [hb, Std.bind_ok]
    split
    · exact box_met_spec s w hs i item hit painted edge hedge j other hother
        (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, _, y, _, hy, _, _, hr, _⟩ => ?_))
      cases hother.symm.trans hy
      exact absurd (hb'.mpr hr) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem edge_through_box_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_through_box s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, ThroughBox s i j v) ⦄ := by
  unfold route.edge_through_box route.edge_through_box_loop
  refine WP.spec_mono (scan_spec (route.edge_through_box_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, ThroughBox s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.edge_through_box_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    have none : (¬Painted it ∨ edgeOf s it = none) →
        Appends o.val o.val s.items.val.length (fun v => ∃ j, ThroughBox s i.val j v) := by
      intro h
      refine Appends.refl (fun v ⟨_, x, e, _, hx, _, hp, he, _⟩ => ?_)
      cases hit.symm.trans hx
      rcases h with h | h
      · exact h hp
      · rw [h] at he; cases he
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
    simp only [hb, he, Std.bind_ok]
    split
    · have painted : Painted it := hb'.mp (by assumption)
      cases e with
      | none => exact (WP.spec_ok _).mpr (none (Or.inr he'.symm))
      | some edge => exact boxes_met_spec s w hs i it hit painted edge he'.symm o (ho hlt)
    · exact (WP.spec_ok _).mpr (none (Or.inl (fun h => absurd (hb'.mpr h) (by assumption))))
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G007 -/

theorem goes_past_spec (low high lo hi by' : I32)
    (h1 : -268435456 ≤ lo.val - low.val ∧ lo.val - low.val ≤ 268435456)
    (h2 : -268435456 ≤ high.val - hi.val ∧ high.val - hi.val ≤ 268435456) :
    route.convention.goes_past low high lo hi by' ⦃ r => (r = true ↔
      GoesPast low.val high.val lo.val hi.val by'.val) ⦄ := by
  unfold route.convention.goes_past GoesPast
  have a : (core.num.I32.saturating_sub lo low).val = lo.val - low.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have b : (core.num.I32.saturating_sub high hi).val = high.val - hi.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  simp only [lift, Std.bind_ok]
  split
  · simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    exfalso
    scalar_tac

/-- Whether `axis` answered "across", as `crosses` and `corner` ask it. -/
theorem is_across (r : geom.Rect) (h : InRange r) :
    (do
      let o ← route.convention.axis r
      match o with
      | none => ok false
      | some a => match a with
        | route.convention.Axis.Across => ok true
        | route.convention.Axis.Down => ok false) ⦃ b => (b = true ↔ Across r) ⦄ := by
  apply WP.spec_bind (axis_spec r h)
  rintro o ⟨ha, _⟩
  rcases o with _ | ⟨_ | _⟩ <;> simp_all [WP.spec_ok]

theorem is_down (r : geom.Rect) (h : InRange r) :
    (do
      let o ← route.convention.axis r
      match o with
      | none => ok false
      | some a => match a with
        | route.convention.Axis.Across => ok false
        | route.convention.Axis.Down => ok true) ⦃ b => (b = true ↔ Down r) ⦄ := by
  apply WP.spec_bind (axis_spec r h)
  rintro o ⟨_, hd⟩
  rcases o with _ | ⟨_ | _⟩ <;> simp_all [WP.spec_ok]

theorem crosses_spec (a d : geom.Rect) (ha : InRange a) (hd : InRange d) :
    route.convention.crosses a d ⦃ r => (r = true ↔ CrossesOver a d) ⦄ := by
  have ha' := ha
  have hd' := hd
  unfold InRange Admissible limit at ha' hd'
  unfold route.convention.crosses CrossesOver
  obtain ⟨o, ho, ho'⟩ := returns (axis_spec a ha)
  obtain ⟨p, hp, hp'⟩ := returns (axis_spec d hd)
  obtain ⟨h, hh, hh'⟩ := returns (height_exact a ha)
  obtain ⟨wd, hw, hw'⟩ := returns (width_exact d hd)
  obtain ⟨x, hx, hx'⟩ := returns (goes_past_spec a.x0 a.x1 d.x0 d.x1 h (by omega) (by omega))
  obtain ⟨y, hy, hy'⟩ := returns (goes_past_spec d.y0 d.y1 a.y0 a.y1 wd (by omega) (by omega))
  rw [hh'] at hx'
  rw [hw'] at hy'
  simp only [ho, hp, hh, hw, Std.bind_ok, ← ho'.1, ← hp'.2, ← hx', ← hy']
  rcases o with _ | ⟨_ | _⟩ <;> rcases p with _ | ⟨_ | _⟩ <;> simp [WP.spec_ok, hx, hy] <;>
    cases x <;> simp [WP.spec_ok, hy]

theorem is_crossing_spec (a b : scene.Item) (ha : InRange a.rect) (hb : InRange b.rect) :
    route.overlap.is_crossing a b ⦃ r => (r = true ↔ Crossing a b) ⦄ := by
  unfold route.overlap.is_crossing route.convention.cross Crossing
  obtain ⟨x, hx, hx'⟩ := returns (role_eq_spec a.role .Segment)
  obtain ⟨y, hy, hy'⟩ := returns (role_eq_spec b.role .Segment)
  obtain ⟨c, hc, hc'⟩ := returns (crosses_spec a.rect b.rect ha hb)
  obtain ⟨d, hd, hd'⟩ := returns (crosses_spec b.rect a.rect hb ha)
  simp only [hx, hy, hc, hd, Std.bind_ok, ← hx', ← hy', ← hc', ← hd']
  cases x <;> cases y <;> cases c <;> simp [WP.spec_ok]

/-! ### The trunk exemption, proved -/

/-- Whether the run is counted from `from`. -/
def fromStartOf : route.legs.Run → Bool
  | .From => true
  | .To => false

theorem place_spec (edge : scene.Edge) (n : Usize) (run : route.legs.Run) :
    route.legs.place edge n run ⦃ r => r.val = Place edge (fromStartOf run) n.val ⦄ := by
  unfold route.legs.place Place fromStartOf
  cases run with
  | From => simp [WP.spec_ok]
  | To =>
    simp only [lift, Std.bind_ok, WP.spec_ok, Bool.false_eq_true, ite_false]
    rw [sat_sub_val, sat_sub_val]
    have : (1#usize).val = 1 := by simp
    omega

theorem leg_spec (s : scene.Scene) (edge : scene.Edge)
    (inItems : edge.first.val + edge.count.val ≤ s.items.val.length) (n : Usize)
    (run : route.legs.Run) :
    route.legs.leg s edge n run ⦃ o => o = legAt s edge (fromStartOf run) n.val ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.legs.leg legAt
  apply WP.spec_bind (place_spec edge n run)
  intro p hp
  simp only [lift, Std.bind_ok, slice_get_eq, vec_deref_val]
  by_cases below : n.val < edge.count.val
  swap
  · have : ¬n < edge.count := by scalar_tac
    simp [WP.spec_ok, this, below]
  have below' : n < edge.count := by scalar_tac
  have small : p.val < edge.count.val := by
    rw [hp]; unfold Place; split <;> omega
  have index : (core.num.Usize.saturating_add edge.first p).val = edge.first.val + p.val := by
    rw [sat_add_val]; omega
  rw [index, hp, if_pos below']
  rw [if_pos below]
  have at_ : edge.first.val + Place edge (fromStartOf run) n.val < s.items.val.length := by
    rw [← hp]; omega
  simp [List.getElem?_eq_getElem at_, WP.spec_ok]

theorem within_antisymm {x y : geom.Rect} (h : Within x y) (k : Within y x) : x = y := by
  obtain ⟨x0, y0, x1, y1⟩ := x
  obtain ⟨u0, v0, u1, v1⟩ := y
  unfold Within at h k
  dsimp only at h k
  have a : x0 = u0 := by scalar_tac
  have b : y0 = v0 := by scalar_tac
  have c : x1 = u1 := by scalar_tac
  have d : y1 = v1 := by scalar_tac
  rw [a, b, c, d]

theorem within_refl (x : geom.Rect) : Within x x := by unfold Within; omega

theorem same_leg_spec (a b : Option geom.Rect) :
    route.overlap.same_leg a b ⦃ r => (r = true ↔ SameLeg a b) ⦄ := by
  unfold route.overlap.same_leg SameLeg
  cases a with
  | none => simp [WP.spec_ok]
  | some x =>
    cases b with
    | none => simp [WP.spec_ok]
    | some y =>
      apply WP.spec_bind (contains_spec x y)
      intro c hc
      split
      · have h : Within x y := hc.mp (by assumption)
        refine WP.spec_mono (contains_spec y x) (fun r hr => ?_)
        rw [hr]
        constructor
        · intro k
          exact ⟨x, rfl, by rw [within_antisymm h k]⟩
        · rintro ⟨z, p, q⟩
          cases p; cases q
          exact within_refl _
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨z, p, q⟩
        cases p; cases q
        exact absurd (hc.mpr (within_refl _)) (by assumption)

theorem holds_spec (a b : Option geom.Rect) :
    route.overlap.holds a b ⦃ r => (r = true ↔ Holds a b) ⦄ := by
  unfold route.overlap.holds Holds
  cases a with
  | none => simp [WP.spec_ok]
  | some x =>
    cases b with
    | none => simp [WP.spec_ok]
    | some y =>
      refine WP.spec_mono (contains_spec x y) (fun r hr => ?_)
      rw [hr]
      simp

theorem one_port_spec (s : scene.Scene) (a b : scene.Edge)
    (ha : a.first.val + a.count.val ≤ s.items.val.length)
    (hb : b.first.val + b.count.val ≤ s.items.val.length) (run : route.legs.Run) :
    route.overlap.one_port s a b run ⦃ r => (r = true ↔ OnePort s a b (fromStartOf run)) ⦄ := by
  unfold route.overlap.one_port OnePort
  have zero : (0#usize).val = 0 := by simp
  apply WP.spec_bind (leg_spec s a ha 0#usize run)
  intro x hx
  apply WP.spec_bind (leg_spec s b hb 0#usize run)
  intro y hy
  rw [zero] at hx hy
  rw [← hx, ← hy]
  apply WP.spec_bind (holds_spec x y)
  intro c hc
  split
  · simp only [WP.spec_ok, true_iff]
    exact Or.inl (hc.mp (by assumption))
  · refine WP.spec_mono (holds_spec y x) (fun r hr => ?_)
    rw [hr]
    exact ⟨Or.inr, fun h => h.resolve_left (fun k => absurd (hc.mpr k) (by assumption))⟩

theorem CommonLegs.unique {s : scene.Scene} {a b : scene.Edge} {f : Bool} {p q : Nat}
    (h : CommonLegs s a b f p) (k : CommonLegs s a b f q) : p = q := by
  rcases Nat.lt_trichotomy p q with x | x | x
  · exact absurd (k.1 p x) h.2
  · exact x
  · exact absurd (h.1 q x) k.2

theorem common_legs_spec (s : scene.Scene) (a b : scene.Edge)
    (ha : a.first.val + a.count.val ≤ s.items.val.length)
    (hb : b.first.val + b.count.val ≤ s.items.val.length) (run : route.legs.Run) :
    route.overlap.common_legs s a b run ⦃ p =>
      CommonLegs s a b (fromStartOf run) p.val ∧ p.val ≤ a.count.val ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.overlap.common_legs route.overlap.common_legs_loop
  apply loop.spec_decr_nat (measure := fun (n : Usize) => a.count.val - n.val)
    (inv := fun (n : Usize) => n.val ≤ a.count.val ∧ ∀ m < n.val,
      SameLeg (legAt s a (fromStartOf run) m) (legAt s b (fromStartOf run) m))
  · rintro n ⟨le, seen⟩
    unfold route.overlap.common_legs_loop.body
    split
    swap
    · have e : n.val = a.count.val := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨seen, ?_⟩, le⟩
      rintro ⟨x, p, _⟩
      unfold legAt at p
      rw [if_neg (by omega)] at p
      simp at p
    have below : n.val < a.count.val := by scalar_tac
    apply WP.spec_bind (leg_spec s a ha n run)
    intro x hx
    apply WP.spec_bind (leg_spec s b hb n run)
    intro y hy
    apply WP.spec_bind (same_leg_spec x y)
    intro c hc
    split
    · apply WP.spec_bind (sat_add_spec n 1#usize)
      intro n' hn'
      have e : n'.val = n.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, fun m hm => ?_⟩, by omega⟩
      by_cases h : m = n.val
      · rw [h, ← hx, ← hy]
        exact hc.mp (by assumption)
      · exact seen m (by omega)
    · simp only [WP.spec_ok]
      refine ⟨⟨seen, fun h => ?_⟩, le⟩
      rw [← hx, ← hy] at h
      exact absurd (hc.mpr h) (by assumption)
  · exact ⟨by simp, fun m hm => by simp at hm⟩

set_option maxHeartbeats 3200000 in
theorem legs_on_run_spec (s : scene.Scene) (i j : Usize) (first second : scene.Edge)
    (ha : first.first.val + first.count.val ≤ s.items.val.length)
    (hb : second.first.val + second.count.val ≤ s.items.val.length)
    (small : first.count.val ≤ 4096) (run : route.legs.Run) :
    route.overlap.legs_on_run s (i, first) (j, second) run
      ⦃ r => (r = true ↔ RunPair s i.val first j.val second (fromStartOf run)) ⦄ := by
  unfold route.overlap.legs_on_run
  apply WP.spec_bind (common_legs_spec s first second ha hb run)
  rintro p ⟨common, ple⟩
  have next : (core.num.Usize.saturating_add p 1#usize).val = p.val + 1 := by
    rw [sat_add_val]
    have : (1#usize).val = 1 := by simp
    have : (4097 : Nat) ≤ Usize.max := by scalar_tac
    omega
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (place_spec first _ run)
  intro k hk
  apply WP.spec_bind (place_spec second _ run)
  intro l hl
  rw [sat_sub_val] at hk hl
  obtain ⟨x, hx, hx'⟩ := returns (leg_spec s second hb p run)
  obtain ⟨y, hy, hy'⟩ := returns (leg_spec s first ha p run)
  obtain ⟨u, hu, u'⟩ := returns (holds_spec x y)
  obtain ⟨v, hv, v'⟩ := returns (holds_spec y x)
  obtain ⟨o, ho, o'⟩ := returns (one_port_spec s first second ha hb run)
  have unfolded : RunPair s i.val first j.val second (fromStartOf run) ↔
      ((p.val = 0 → o = true) ∧
        ((k.val ≤ p.val ∧ l.val ≤ p.val) ∨ (l.val = p.val ∧ k.val = p.val + 1 ∧ u = true) ∨
          (k.val = p.val ∧ l.val = p.val + 1 ∧ v = true))) := by
    unfold RunPair
    rw [← hk, ← hl]
    constructor
    · rintro ⟨q, cq, port, h⟩
      obtain rfl : q = p.val := cq.unique common
      rw [← hx', ← hy', ← u', ← v'] at h
      exact ⟨fun z => o'.mpr (port z), h⟩
    · rintro ⟨port, h⟩
      refine ⟨p.val, common, fun z => o'.mp (port z), ?_⟩
      rw [← hx', ← hy', ← u', ← v']
      exact h
  rw [unfolded]
  have zero : p = 0#usize ↔ p.val = 0 := by
    constructor <;> intro h <;> scalar_tac
  have le1 : k ≤ p ↔ k.val ≤ p.val := by scalar_tac
  have le2 : l ≤ p ↔ l.val ≤ p.val := by scalar_tac
  have eq1 : l = p ↔ l.val = p.val := by
    constructor <;> intro h <;> scalar_tac
  have eq2 : k = p ↔ k.val = p.val := by
    constructor <;> intro h <;> scalar_tac
  have eq3 : k = core.num.Usize.saturating_add p 1#usize ↔ k.val = p.val + 1 := by
    rw [← next]; constructor <;> intro h <;> scalar_tac
  have eq4 : l = core.num.Usize.saturating_add p 1#usize ↔ l.val = p.val + 1 := by
    rw [← next]; constructor <;> intro h <;> scalar_tac
  simp only [zero, le1, le2, eq1, eq2, eq3, eq4, hx, hy, hu, hv, ho, Std.bind_ok]
  split_ifs
  all_goals simp only [WP.spec_ok]
  all_goals cases u <;> cases v <;> simp_all <;> omega

theorem shared_legs_spec (s : scene.Scene) (i j : Usize) (first second : scene.Edge)
    (ha : first.first.val + first.count.val ≤ s.items.val.length)
    (hb : second.first.val + second.count.val ≤ s.items.val.length)
    (small : first.count.val ≤ 4096) :
    route.overlap.shared_legs s (i, first) (j, second)
      ⦃ r => (r = true ↔ SharedLegs s i.val first j.val second) ⦄ := by
  unfold route.overlap.shared_legs SharedLegs
  have leaving : (if first.«from» = second.«from» then
        route.overlap.legs_on_run s (i, first) (j, second) route.legs.Run.From else ok false)
      ⦃ r => (r = true ↔ first.«from» = second.«from» ∧
        RunPair s i.val first j.val second true) ⦄ := by
    split
    · refine WP.spec_mono (legs_on_run_spec s i j first second ha hb small .From) (fun r hr => ?_)
      rw [hr]; exact ⟨fun h => ⟨by assumption, h⟩, fun h => h.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro h; exact absurd h (by assumption)
  apply WP.spec_bind leaving
  intro x hx
  have arriving : (if first.to = second.to then
        route.overlap.legs_on_run s (i, first) (j, second) route.legs.Run.To else ok false)
      ⦃ r => (r = true ↔ first.to = second.to ∧ RunPair s i.val first j.val second false) ⦄ := by
    split
    · refine WP.spec_mono (legs_on_run_spec s i j first second ha hb small .To) (fun r hr => ?_)
      rw [hr]; exact ⟨fun h => ⟨by assumption, h⟩, fun h => h.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro h; exact absurd h (by assumption)
  apply WP.spec_bind arriving
  intro y hy
  rw [← hx, ← hy]
  cases x <;> simp [WP.spec_ok]

/-- An edge of an admitted scene: its legs are items, and its boxes are too. -/
structure GoodEdge (s : scene.Scene) (edge : scene.Edge) : Prop where
  inItems : edge.first.val + edge.count.val ≤ s.items.val.length
  small : edge.count.val ≤ 4096
  fromBox : ∃ box, s.items.val[edge.«from».val]? = some box ∧ InRange box.rect
  toBox : ∃ box, s.items.val[edge.to.val]? = some box ∧ InRange box.rect

theorem good_edge (s : scene.Scene) (w : WellFormed s) (it : scene.Item) (edge : scene.Edge)
    (h : edgeOf s it = some edge) : GoodEdge s edge := by
  obtain ⟨e, _, he⟩ := Option.bind_eq_some_iff.mp h
  have ok_ := w.edges _ _ he
  have count := w.itemCount
  have box : ∀ n, IsBox s n → ∃ box, s.items.val[n]? = some box ∧ InRange box.rect := by
    rintro n ⟨b, hb, -⟩
    exact ⟨b, hb, (w.items _ _ hb).rectInRange⟩
  exact ⟨ok_.inItems, by have := ok_.inItems; omega, box _ ok_.fromBox, box _ ok_.toBox⟩

theorem arrives_spec (s : scene.Scene) (edge : scene.Edge) (g : GoodEdge s edge)
    (mark : geom.Rect) (hm : InRange mark) :
    route.legs.arrives s mark edge ⦃ r => (r = true ↔ Arrives s mark edge) ⦄ := by
  unfold route.legs.arrives Arrives
  obtain ⟨box, hbox, range⟩ := g.toBox
  have zero : (0#usize).val = 0 := by simp
  apply WP.spec_bind (leg_spec s edge g.inItems 0#usize .To)
  intro o ho
  rw [zero] at ho
  change o = legAt s edge false 0 at ho
  rw [← ho]
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val, hbox]
  cases o with
  | none => simp [WP.spec_ok]
  | some last =>
    apply WP.spec_bind (intersects_iff mark last)
    intro c hc
    split
    · have meet : Meet mark last := hc.mp (by assumption)
      refine WP.spec_mono (near_spec mark box.rect hm range) (fun r hr => ?_)
      rw [hr]
      constructor
      · exact fun h => ⟨last, box, rfl, rfl, meet, h⟩
      · rintro ⟨l, b, p, q, -, h⟩
        cases p; cases q; exact h
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨l, b, p, -, h, -⟩
      cases p
      exact absurd (hc.mpr h) (by assumption)

theorem leaves_spec (s : scene.Scene) (edge : scene.Edge) (g : GoodEdge s edge)
    (mark : geom.Rect) (hm : InRange mark) :
    route.legs.leaves s mark edge ⦃ r => (r = true ↔ Leaves s mark edge) ⦄ := by
  unfold route.legs.leaves Leaves
  obtain ⟨box, hbox, range⟩ := g.fromBox
  have zero : (0#usize).val = 0 := by simp
  apply WP.spec_bind (leg_spec s edge g.inItems 0#usize .From)
  intro o ho
  rw [zero] at ho
  change o = legAt s edge true 0 at ho
  rw [← ho]
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val, hbox]
  cases o with
  | none => simp [WP.spec_ok]
  | some first =>
    apply WP.spec_bind (intersects_iff mark first)
    intro c hc
    split
    · have meet : Meet mark first := hc.mp (by assumption)
      refine WP.spec_mono (near_spec mark box.rect hm range) (fun r hr => ?_)
      rw [hr]
      constructor
      · exact fun h => ⟨first, box, rfl, rfl, meet, h⟩
      · rintro ⟨l, b, p, q, -, h⟩
        cases p; cases q; exact h
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨l, b, p, -, h, -⟩
      cases p
      exact absurd (hc.mpr h) (by assumption)

theorem is_head_spec (s : scene.Scene) (edge : scene.Edge) (g : GoodEdge s edge)
    (it : scene.Item) (hm : InRange it.rect) :
    route.legs.is_head s it edge ⦃ r => (r = true ↔ IsHead s it edge) ⦄ := by
  unfold route.legs.is_head IsHead
  apply WP.spec_bind (role_eq_spec it.role .Mark)
  intro c hc
  split
  · have mark : it.role = .Mark := hc.mp (by assumption)
    apply WP.spec_bind (arrives_spec s edge g it.rect hm)
    intro a ha
    split
    · simp only [WP.spec_ok, true_iff]
      exact ⟨mark, Or.inl (ha.mp (by assumption))⟩
    · refine WP.spec_mono (leaves_spec s edge g it.rect hm) (fun r hr => ?_)
      rw [hr]
      exact ⟨fun h => ⟨mark, Or.inr h⟩,
        fun h => h.2.resolve_left (fun k => absurd (ha.mpr k) (by assumption))⟩
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    exact fun h => absurd (hc.mpr h.1) (by assumption)

theorem on_run_spec (s : scene.Scene) (j : Usize) (edge mate : scene.Edge)
    (ha : edge.first.val + edge.count.val ≤ s.items.val.length)
    (hb : mate.first.val + mate.count.val ≤ s.items.val.length) (run : route.legs.Run) :
    route.overlap.on_run s (j, edge) mate run
      ⦃ r => (r = true ↔ OnRun s j.val edge mate (fromStartOf run)) ⦄ := by
  unfold route.overlap.on_run OnRun
  apply WP.spec_bind (common_legs_spec s edge mate ha hb run)
  rintro p ⟨common, -⟩
  apply WP.spec_bind (one_port_spec s edge mate ha hb run)
  intro c hc
  split
  · have port := hc.mp (by assumption)
    simp only [lift, Std.bind_ok]
    apply WP.spec_bind (place_spec edge _ run)
    intro k hk
    rw [sat_sub_val] at hk
    simp only [WP.spec_ok, decide_eq_true_eq]
    rw [← hk]
    constructor
    · exact fun h => ⟨p.val, common, port, by scalar_tac⟩
    · rintro ⟨q, cq, -, h⟩
      obtain rfl : q = p.val := cq.unique common
      scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨q, -, h, -⟩
    exact absurd (hc.mpr h) (by assumption)

theorem has_mark_spec (s : scene.Scene) (edge : Option Usize) (mark : geom.Rect) :
    route.overlap.has_mark s edge mark ⦃ r => (r = true ↔ HasMark s edge mark) ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.overlap.has_mark route.overlap.has_mark_loop
  apply loop.spec_decr_nat (measure := fun (k : Usize) => s.items.val.length - k.val)
    (inv := fun (k : Usize) => ∀ (n : Nat) it, n < k.val → s.items.val[n]? = some it →
      ¬(it.role = .Mark ∧ it.edge = edge ∧ it.rect = mark))
  · intro k seen
    unfold route.overlap.has_mark_loop.body
    dsimp only
    split
    case isFalse =>
      have past : s.items.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨it, hit, h⟩
      obtain ⟨n, hn⟩ := List.mem_iff_getElem?.mp hit
      have := (List.getElem?_eq_some_iff.mp hn).1
      exact seen n it (by omega) hn h
    have hlt : k.val < s.items.val.length := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
    have next : ¬(s.items.val[k.val].role = .Mark ∧ s.items.val[k.val].edge = edge ∧
          s.items.val[k.val].rect = mark) →
        (do
          let k1 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont k1 : ControlFlow Usize Bool))
          ⦃ r => match r with
            | .done y => (y = true ↔ HasMark s edge mark)
            | .cont k' => (∀ (n : Nat) it, n < k'.val → s.items.val[n]? = some it →
                ¬(it.role = .Mark ∧ it.edge = edge ∧ it.rect = mark)) ∧
              s.items.val.length - k'.val < s.items.val.length - k.val ⦄ := by
      intro no
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨fun n it h1 h2 => ?_, by omega⟩
      by_cases h : n = k.val
      · subst h
        rw [List.getElem?_eq_getElem hlt] at h2
        cases h2
        exact no
      · exact seen n it (by omega) h2
    apply WP.spec_bind (role_eq_spec _ .Mark)
    intro b hb
    split
    swap
    · exact WP.spec_mono (next (fun h => absurd (hb.mpr h.1) (by assumption))) (fun r hr => by cases r <;> exact hr)
    apply WP.spec_bind (same_index_spec _ edge)
    intro c hc
    split
    swap
    · exact WP.spec_mono (next (fun h => absurd (hc.mpr h.2.1) (by assumption))) (fun r hr => by cases r <;> exact hr)
    apply WP.spec_bind (same_leg_spec (some s.items.val[k.val].rect) (some mark))
    intro d hd
    split
    · simp only [WP.spec_ok, true_iff]
      obtain ⟨x, p, q⟩ := hd.mp (by assumption)
      exact ⟨_, List.getElem_mem hlt, hb.mp (by assumption), hc.mp (by assumption),
        by rw [← q] at p; exact Option.some.inj p⟩
    · exact WP.spec_mono (next (fun h => absurd (hd.mpr ⟨mark, by rw [h.2.2], rfl⟩) (by assumption))) (fun r hr => by cases r <;> exact hr)
  · intro n it h
    simp at h

theorem shared_heads_spec (s : scene.Scene) (x y : geom.Rect) (first second : scene.Edge)
    (g : GoodEdge s first) (h : GoodEdge s second) (hx : InRange x) (hy : InRange y) :
    route.overlap.shared_heads s (x, first) (y, second)
      ⦃ r => (r = true ↔ SharedHeads s x first y second) ⦄ := by
  unfold route.overlap.shared_heads SharedHeads
  have port : ∀ (run : route.legs.Run) (c : Prop) [Decidable c],
      (if c then route.overlap.one_port s first second run else ok false)
        ⦃ r => (r = true ↔ c ∧ OnePort s first second (fromStartOf run)) ⦄ := by
    intro run c _
    split
    · refine WP.spec_mono (one_port_spec s first second g.inItems h.inItems run) (fun r hr => ?_)
      rw [hr]; exact ⟨fun k => ⟨by assumption, k⟩, fun k => k.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro k; exact absurd k (by assumption)
  apply WP.spec_bind (port .From _)
  intro leaving hl
  apply WP.spec_bind (port .To _)
  intro arriving ha
  change (arriving = true ↔ first.to = second.to ∧ OnePort s first second false) at ha
  change (leaving = true ↔ first.«from» = second.«from» ∧ OnePort s first second true) at hl
  apply WP.spec_bind (same_leg_spec (some x) (some y))
  intro b hb
  have same : SameLeg (some x) (some y) ↔ x = y := by
    unfold SameLeg
    constructor
    · rintro ⟨z, p, q⟩
      cases p; cases q; rfl
    · rintro rfl; exact ⟨x, rfl, rfl⟩
  rw [same] at hb
  have one : (if b = true then if leaving = true then ok true else ok arriving else ok false)
      ⦃ r => (r = true ↔ x = y ∧ (leaving = true ∨ arriving = true)) ⦄ := by
    rw [← hb]
    cases b <;> cases leaving <;> simp [WP.spec_ok]
  apply WP.spec_bind one
  intro o1 ho1
  have both : (if arriving = true then do
        let b1 ← route.legs.arrives s x first
        if b1 = true then route.legs.arrives s y second else ok false
      else ok false)
      ⦃ r => (r = true ↔ arriving = true ∧ Arrives s x first ∧ Arrives s y second) ⦄ := by
    split
    swap
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro k; exact absurd k (by assumption)
    apply WP.spec_bind (arrives_spec s first g x hx)
    intro c hc
    split
    · refine WP.spec_mono (arrives_spec s second h y hy) (fun r hr => ?_)
      rw [hr]
      exact ⟨fun k => ⟨by assumption, hc.mp (by assumption), k⟩, fun k => k.2.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd (hc.mpr k.2.1) (by assumption)
  apply WP.spec_bind both
  intro o2 ho2
  rw [← hl, ← ha, ← ho1, ← ho2]
  cases o1 <;> simp [WP.spec_ok]

theorem shared_head_spec (s : scene.Scene) (mark : geom.Rect) (first second : scene.Edge)
    (low high : Usize) (other : Option Usize) (g : GoodEdge s first) (h : GoodEdge s second)
    (hm : InRange mark) :
    route.overlap.shared_head s (mark, first) ((low, high), second) other
      ⦃ r => (r = true ↔ SharedHead s mark first low.val high.val second other) ⦄ := by
  unfold route.overlap.shared_head SharedHead
  have run : ∀ (r : route.legs.Run),
      (do
        let b1 ← route.overlap.on_run s (low, second) first r
        if b1 = true then route.overlap.on_run s (high, second) first r else ok false)
        ⦃ x => (x = true ↔ OnRun s low.val second first (fromStartOf r) ∧
          OnRun s high.val second first (fromStartOf r)) ⦄ := by
    intro r
    apply WP.spec_bind (on_run_spec s low second first h.inItems g.inItems r)
    intro c hc
    split
    · refine WP.spec_mono (on_run_spec s high second first h.inItems g.inItems r) (fun x hx => ?_)
      rw [hx]
      exact ⟨fun k => ⟨hc.mp (by assumption), k⟩, fun k => k.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd (hc.mpr k.1) (by assumption)
  have arriving : (if first.to = second.to then do
        let b ← route.legs.arrives s mark first
        if b = true then do
            let b1 ← route.overlap.on_run s (low, second) first route.legs.Run.To
            if b1 = true then route.overlap.on_run s (high, second) first route.legs.Run.To else ok false
          else ok false
      else ok false)
      ⦃ r => (r = true ↔ first.to = second.to ∧ Arrives s mark first ∧
        OnRun s low.val second first false ∧ OnRun s high.val second first false) ⦄ := by
    split
    swap
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd k.1 (by assumption)
    apply WP.spec_bind (arrives_spec s first g mark hm)
    intro c hc
    split
    · refine WP.spec_mono (run .To) (fun x hx => ?_)
      rw [hx]
      exact ⟨fun k => ⟨by assumption, hc.mp (by assumption), k⟩, fun k => k.2.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd (hc.mpr k.2.1) (by assumption)
  apply WP.spec_bind arriving
  intro a ha
  have leaving : (if first.«from» = second.«from» then do
        let b ← route.overlap.has_mark s other mark
        if b = true then do
            let b1 ← route.overlap.on_run s (low, second) first route.legs.Run.From
            if b1 = true then route.overlap.on_run s (high, second) first route.legs.Run.From else ok false
          else ok false
      else ok false)
      ⦃ r => (r = true ↔ first.«from» = second.«from» ∧ HasMark s other mark ∧
        OnRun s low.val second first true ∧ OnRun s high.val second first true) ⦄ := by
    split
    swap
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd k.1 (by assumption)
    apply WP.spec_bind (has_mark_spec s other mark)
    intro c hc
    split
    · refine WP.spec_mono (run .From) (fun x hx => ?_)
      rw [hx]
      exact ⟨fun k => ⟨by assumption, hc.mp (by assumption), k⟩, fun k => k.2.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro k; exact absurd (hc.mpr k.2.1) (by assumption)
  apply WP.spec_bind leaving
  intro b hb
  rw [← ha, ← hb]
  cases a <;> simp [WP.spec_ok]

theorem stands_on_spec (s : scene.Scene) (i : Usize) (it : scene.Item) (edge : scene.Edge)
    (g : GoodEdge s edge) :
    route.legs.stands_on s i it edge ⦃ o => ∀ lo hi, StandsOn s i.val it edge lo hi ↔
      ∃ l h : Usize, o = some (l, h) ∧ l.val = lo ∧ h.val = hi ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have inItems := g.inItems
  unfold route.legs.stands_on StandsOn
  apply WP.spec_bind (role_eq_spec it.role .Segment)
  intro c hc
  split
  · have seg : it.role = .Segment := hc.mp (by assumption)
    simp only [WP.spec_ok]
    intro lo hi
    constructor
    · rintro (⟨-, a, b⟩ | ⟨n, -⟩)
      · exact ⟨i, i, rfl, a.symm, b.symm⟩
      · exact absurd seg n
    · rintro ⟨l, h, p, a, b⟩
      cases p
      exact Or.inl ⟨seg, a.symm, b.symm⟩
  have nseg : it.role ≠ .Segment := fun h => absurd (hc.mpr h) (by assumption)
  simp only [lift, Std.bind_ok]
  have last : (core.num.Usize.saturating_add edge.first edge.count).val =
      edge.first.val + edge.count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add edge.first edge.count = stop at last
  unfold route.legs.stands_on_loop
  -- What `found` says about the segments before `k`.
  let Seen : Option (Usize × Usize) → Nat → Prop := fun found k =>
    match found with
    | none => ∀ n, n < k → ¬Touches s it.rect edge n
    | some (l, h) => Touches s it.rect edge l.val ∧ Touches s it.rect edge h.val ∧
        l.val < k ∧ h.val < k ∧ ∀ n, n < k → Touches s it.rect edge n → l.val ≤ n ∧ n ≤ h.val
  apply loop.spec_decr_nat
    (measure := fun (p : Option (Usize × Usize) × Usize) => stop.val - p.2.val)
    (inv := fun (p : Option (Usize × Usize) × Usize) =>
      edge.first.val ≤ p.2.val ∧ p.2.val ≤ stop.val ∧ Seen p.1 p.2.val)
  · rintro ⟨found, k⟩ ⟨low, high, seen⟩
    dsimp only at low high seen ⊢
    unfold route.legs.stands_on_loop.body
    split
    swap
    · have e : k.val = stop.val := by scalar_tac
      simp only [WP.spec_ok]
      intro lo hi
      have past : ∀ n, Touches s it.rect edge n → n < k.val := by
        intro n t
        have := t.2.1
        omega
      cases found with
      | none =>
        constructor
        · rintro (⟨n, -⟩ | ⟨-, t, -⟩)
          · exact absurd n nseg
          · exact absurd t (seen lo (past lo t))
        · rintro ⟨l, h, p, -⟩
          cases p
      | some f =>
        obtain ⟨l, h⟩ := f
        obtain ⟨tl, th, -, -, all⟩ := seen
        constructor
        · rintro (⟨n, -⟩ | ⟨-, a, b, ends⟩)
          · exact absurd n nseg
          have x := all lo (past lo a) a
          have y := all hi (past hi b) b
          have u := ends _ tl
          have v := ends _ th
          exact ⟨l, h, rfl, by omega, by omega⟩
        · rintro ⟨l', h', p, a, b⟩
          cases p
          subst a; subst b
          exact Or.inr ⟨nseg, tl, th, fun n t => all n (past n t) t⟩
    have below : k.val < stop.val := by scalar_tac
    have hlt : k.val < s.items.val.length := by omega
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
    have next : ∀ f : Option (Usize × Usize), Seen f (k.val + 1) →
        (do
          let k1 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont (f, k1) : ControlFlow (Option (Usize × Usize) × Usize)
            (Option (Usize × Usize))))
          ⦃ r => match r with
            | .done o => ∀ lo hi,
                (it.role = .Segment ∧ lo = i.val ∧ hi = i.val) ∨
                  (it.role ≠ .Segment ∧ Touches s it.rect edge lo ∧ Touches s it.rect edge hi ∧
                    ∀ n, Touches s it.rect edge n → lo ≤ n ∧ n ≤ hi) ↔
                ∃ l h : Usize, o = some (l, h) ∧ l.val = lo ∧ h.val = hi
            | .cont p' => (edge.first.val ≤ p'.2.val ∧ p'.2.val ≤ stop.val ∧
                Seen p'.1 p'.2.val) ∧ stop.val - p'.2.val < stop.val - k.val ⦄ := by
      intro f hf
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      exact ⟨⟨by omega, by omega, by rw [e]; exact hf⟩, by omega⟩
    obtain ⟨b, hb, hb'⟩ := returns (intersects_iff it.rect s.items.val[k.val].rect)
    simp only [hb, Std.bind_ok]
    cases b with
    | false =>
      have no : ¬Touches s it.rect edge k.val := by
        rintro ⟨-, -, sg, hsg, meet⟩
        rw [List.getElem?_eq_getElem hlt] at hsg
        cases hsg
        exact absurd (hb'.mpr meet) Bool.false_ne_true
      simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
      refine WP.spec_mono (next found ?_) (fun r hr => by cases r <;> exact hr)
      cases found with
      | none =>
        intro n hn
        by_cases h : n = k.val
        · rw [h]; exact no
        · exact seen n (by omega)
      | some f =>
        obtain ⟨l, h⟩ := f
        obtain ⟨tl, th, a, b', all⟩ := seen
        refine ⟨tl, th, by omega, by omega, fun n hn t => ?_⟩
        by_cases e : n = k.val
        · rw [e] at t; exact absurd t no
        · exact all n (by omega) t
    | true =>
      have yes : Touches s it.rect edge k.val :=
        ⟨low, by omega, _, List.getElem?_eq_getElem hlt, hb'.mp rfl⟩
      simp only [ite_true]
      cases found with
      | none =>
        simp only [Std.bind_ok]
        refine WP.spec_mono (next (some (k, k)) ?_) (fun r hr => by cases r <;> exact hr)
        refine ⟨yes, yes, by omega, by omega, fun n hn t => ?_⟩
        by_cases e : n = k.val
        · omega
        · exact absurd t (seen n (by omega))
      | some f =>
        obtain ⟨l, h⟩ := f
        obtain ⟨tl, th, a, b', all⟩ := seen
        refine WP.spec_bind (?_ : WP.spec _ (fun f => f = some (l, k))) (fun f hf => ?_)
        · refine WP.spec_bind (?_ : WP.spec _ (fun x => x = l)) (fun x hx => by
            simp [WP.spec_ok, hx])
          simp [WP.spec_ok]
        subst hf
        refine WP.spec_mono (next (some (l, k)) ?_) (fun r hr => by cases r <;> exact hr)
        refine ⟨tl, yes, by omega, by omega, fun n hn t => ?_⟩
        by_cases e : n = k.val
        · omega
        · have := all n (by omega) t
          omega
  · refine ⟨le_rfl, by dsimp only; omega, fun n hn t => ?_⟩
    have := t.1
    dsimp only at hn
    omega

theorem shared_ink_spec (s : scene.Scene) (i j : Usize) (a b : scene.Item)
    (first second : scene.Edge) (g : GoodEdge s first) (h : GoodEdge s second)
    (ha : InRange a.rect) (hb : InRange b.rect) :
    route.overlap.shared_ink s (i, a, first) (j, b, second)
      ⦃ r => (r = true ↔ SharedInk s i.val a first j.val b second) ⦄ := by
  unfold route.overlap.shared_ink SharedInk
  apply WP.spec_bind (is_head_spec s first g a ha)
  intro head hh
  apply WP.spec_bind (is_head_spec s second h b hb)
  intro mate hm
  rw [← hh, ← hm]
  obtain ⟨oa, hoa, sa⟩ := returns (stands_on_spec s i a first g)
  obtain ⟨ob, hob, sb⟩ := returns (stands_on_spec s j b second h)
  cases head with
  | true =>
    cases mate with
    | true =>
      simp only [ite_true]
      refine WP.spec_mono (shared_heads_spec s _ _ first second g h ha hb) (fun r hr => ?_)
      rw [hr]; simp
    | false =>
      simp only [ite_true, Bool.false_eq_true, ite_false, hob, Std.bind_ok]
      cases ob with
      | none =>
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro (⟨-, x, -⟩ | ⟨-, -, lo, hi, st, -⟩ | ⟨x, -⟩ | ⟨x, -⟩)
        · exact x
        · obtain ⟨l, h', p, -⟩ := (sb lo hi).mp st
          cases p
        · exact x trivial
        · exact x trivial
      | some legs =>
        obtain ⟨l, h'⟩ := legs
        refine WP.spec_mono (shared_head_spec s a.rect first second l h' b.edge g h ha)
          (fun r hr => ?_)
        rw [hr]
        constructor
        · intro k
          exact Or.inr (Or.inl ⟨trivial, not_false, l.val, h'.val,
            (sb _ _).mpr ⟨l, h', rfl, rfl, rfl⟩, k⟩)
        · rintro (⟨-, x, -⟩ | ⟨-, -, lo, hi, st, k⟩ | ⟨x, -⟩ | ⟨x, -⟩)
          · exact x.elim
          · obtain ⟨l2, h2, p, e1, e2⟩ := (sb lo hi).mp st
            cases p
            rw [← e1, ← e2] at k
            exact k
          · exact absurd trivial x
          · exact absurd trivial x
  | false =>
    cases mate with
    | true =>
      simp only [ite_true, Bool.false_eq_true, ite_false, hoa, Std.bind_ok]
      cases oa with
      | none =>
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro (⟨x, -⟩ | ⟨x, -⟩ | ⟨-, -, lo, hi, st, -⟩ | ⟨-, x, -⟩)
        · exact x
        · exact x
        · obtain ⟨l, h', p, -⟩ := (sa lo hi).mp st
          cases p
        · exact x trivial
      | some legs =>
        obtain ⟨l, h'⟩ := legs
        refine WP.spec_mono (shared_head_spec s b.rect second first l h' a.edge h g hb)
          (fun r hr => ?_)
        rw [hr]
        constructor
        · intro k
          exact Or.inr (Or.inr (Or.inl ⟨not_false, trivial, l.val, h'.val,
            (sa _ _).mpr ⟨l, h', rfl, rfl, rfl⟩, k⟩))
        · rintro (⟨x, -⟩ | ⟨x, -⟩ | ⟨-, -, lo, hi, st, k⟩ | ⟨-, x, -⟩)
          · exact x.elim
          · exact x.elim
          · obtain ⟨l2, h2, p, e1, e2⟩ := (sa lo hi).mp st
            cases p
            rw [← e1, ← e2] at k
            exact k
          · exact absurd trivial x
    | false =>
      simp only [Bool.false_eq_true, ite_false, hoa, hob, Std.bind_ok]
      have none_ : (oa = none ∨ ob = none) →
          ¬((False ∧ False ∧ SharedHeads s a.rect first b.rect second) ∨
            (False ∧ ¬False ∧ ∃ low high, StandsOn s j.val b second low high ∧
              SharedHead s a.rect first low high second b.edge) ∨
            (¬False ∧ False ∧ ∃ low high, StandsOn s i.val a first low high ∧
              SharedHead s b.rect second low high first a.edge) ∨
            (¬False ∧ ¬False ∧ ∃ n o m q, StandsOn s i.val a first n o ∧
              StandsOn s j.val b second m q ∧ SharedLegs s n first m second ∧
              SharedLegs s n first q second ∧ SharedLegs s o first m second ∧
              SharedLegs s o first q second)) := by
        intro none_
        rintro (⟨x, -⟩ | ⟨x, -⟩ | ⟨-, x, -⟩ | ⟨-, -, n, o, m, q, st, su, -⟩)
        · exact x.elim
        · exact x.elim
        · exact x.elim
        obtain ⟨l1, h1, p, -⟩ := (sa n o).mp st
        obtain ⟨l2, h2, q', -⟩ := (sb m q).mp su
        rcases none_ with e | e
        · rw [e] at p; cases p
        · rw [e] at q'; cases q'
      cases oa with
      | none =>
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        exact none_ (Or.inl rfl)
      | some p =>
        cases ob with
        | none =>
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          exact none_ (Or.inr rfl)
        | some p1 =>
          obtain ⟨n, o⟩ := p
          obtain ⟨m, q⟩ := p1
          dsimp only
          have legs : ∀ (x y : Usize), route.overlap.shared_legs s (x, first) (y, second)
              ⦃ r => (r = true ↔ SharedLegs s x.val first y.val second) ⦄ :=
            fun x y => shared_legs_spec s x y first second g.inItems h.inItems g.small
          apply WP.spec_bind (legs n m)
          intro b1 hb1
          have low : (if b1 = true then route.overlap.shared_legs s (n, first) (q, second) else ok false)
              ⦃ r => (r = true ↔ SharedLegs s n.val first m.val second ∧
                SharedLegs s n.val first q.val second) ⦄ := by
            split
            · refine WP.spec_mono (legs n q) (fun r hr => ?_)
              rw [hr]
              exact ⟨fun k => ⟨hb1.mp (by assumption), k⟩, fun k => k.2⟩
            · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              intro k; exact absurd (hb1.mpr k.1) (by assumption)
          apply WP.spec_bind low
          intro lo_ hlo
          apply WP.spec_bind (legs o m)
          intro b2 hb2
          have high : (if b2 = true then route.overlap.shared_legs s (o, first) (q, second) else ok false)
              ⦃ r => (r = true ↔ SharedLegs s o.val first m.val second ∧
                SharedLegs s o.val first q.val second) ⦄ := by
            split
            · refine WP.spec_mono (legs o q) (fun r hr => ?_)
              rw [hr]
              exact ⟨fun k => ⟨hb2.mp (by assumption), k⟩, fun k => k.2⟩
            · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              intro k; exact absurd (hb2.mpr k.1) (by assumption)
          apply WP.spec_bind high
          intro hi_ hhi
          have whole : ((False ∧ False ∧ SharedHeads s a.rect first b.rect second) ∨
              (False ∧ ¬False ∧ ∃ low high, StandsOn s j.val b second low high ∧
                SharedHead s a.rect first low high second b.edge) ∨
              (¬False ∧ False ∧ ∃ low high, StandsOn s i.val a first low high ∧
                SharedHead s b.rect second low high first a.edge) ∨
              (¬False ∧ ¬False ∧ ∃ n o m q, StandsOn s i.val a first n o ∧
                StandsOn s j.val b second m q ∧ SharedLegs s n first m second ∧
                SharedLegs s n first q second ∧ SharedLegs s o first m second ∧
                SharedLegs s o first q second)) ↔ (lo_ = true ∧ hi_ = true) := by
            rw [hlo, hhi]
            constructor
            · rintro (⟨x, -⟩ | ⟨x, -⟩ | ⟨-, x, -⟩ | ⟨-, -, n', o', m', q', st, su, r1, r2, r3, r4⟩)
              · exact x.elim
              · exact x.elim
              · exact x.elim
              obtain ⟨l1, h1, e, e1, e2⟩ := (sa n' o').mp st
              obtain ⟨l2, h2, e', e3, e4⟩ := (sb m' q').mp su
              cases e; cases e'
              rw [← e1, ← e3] at r1
              rw [← e1, ← e4] at r2
              rw [← e2, ← e3] at r3
              rw [← e2, ← e4] at r4
              exact ⟨⟨r1, r2⟩, r3, r4⟩
            · rintro ⟨⟨r1, r2⟩, r3, r4⟩
              exact Or.inr (Or.inr (Or.inr ⟨not_false, not_false, _, _, _, _,
                (sa _ _).mpr ⟨n, o, rfl, rfl, rfl⟩, (sb _ _).mpr ⟨m, q, rfl, rfl, rfl⟩,
                r1, r2, r3, r4⟩))
          rw [whole]
          cases lo_ <;> simp [WP.spec_ok]

theorem share_trunk_spec (s : scene.Scene) (w : WellFormed s) (i j : Usize) (a b : scene.Item)
    (hi : s.items.val[i.val]? = some a) (hj : s.items.val[j.val]? = some b) :
    route.overlap.share_trunk s (i, a) (j, b)
      ⦃ r => (r = true ↔ SharedTrunk s i.val a j.val b) ⦄ := by
  unfold route.overlap.share_trunk SharedTrunk
  apply WP.spec_bind (edge_of_spec s a)
  intro x hx'
  apply WP.spec_bind (edge_of_spec s b)
  intro y hy'
  rw [← hx', ← hy']
  cases x with
  | none => simp [WP.spec_ok]
  | some first =>
    cases y with
    | none => simp [WP.spec_ok]
    | some second =>
      have trunk : route.overlap.same_trunk first.trunk second.trunk ⦃ t => (t = true ↔
          ∃ k, first.trunk = some k ∧ second.trunk = some k) ⦄ := by
        unfold route.overlap.same_trunk
        cases first.trunk with
        | none => simp [WP.spec_ok]
        | some p =>
          cases second.trunk with
          | none => simp [WP.spec_ok]
          | some q =>
            simp only [WP.spec_ok, decide_eq_true_eq, Option.some.injEq]
            constructor
            · intro t; exact ⟨p, rfl, t.symm⟩
            · rintro ⟨k, rfl, rfl⟩; rfl
      apply WP.spec_bind trunk
      intro t ht
      split
      · have both := ht.mp (by assumption)
        refine WP.spec_mono (shared_ink_spec s i j a b first second
          (good_edge s w a first hx'.symm) (good_edge s w b second hy'.symm)
          (w.items _ _ hi).rectInRange (w.items _ _ hj).rectInRange) (fun r hr => ?_)
        rw [hr]
        constructor
        · exact fun k => ⟨first, second, rfl, rfl, both, k⟩
        · rintro ⟨f, g, p, q, -, k⟩
          cases p; cases q; exact k
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨f, g, p, q, k, -⟩
        cases p; cases q
        exact absurd (ht.mpr k) (by assumption)


theorem overlapped_after_spec (s : scene.Scene) (w : WellFormed s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.overlap.overlapped_after s i item out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, Overlapping s i.val j v) ⦄ := by
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have ri := (w.items _ _ hit).rectInRange
  unfold route.overlap.overlapped_after route.overlap.overlapped_after_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_carry_spec item (route.overlap.overlapped_after_loop.body s i) out k
    s.items.val.length 1 (Overlapping s i.val) (by omega) (by omega) ?_) ?_
  swap
  · intro r hr
    refine hr.weaken (by omega) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hij, _, hj, _⟩ := h'
    exact ⟨j, by omega, (List.getElem?_eq_some_iff.mp hj).1, h⟩
  intro o j hj ho
  unfold route.overlap.overlapped_after_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail_carry item _ _ _ _ _ _ hlt hmax
  have ro := (w.items _ _ hother).rectInRange
  have none : (¬Painted other ∨ other.edge = item.edge ∨ SharedTrunk s i.val item j.val other ∨
      Crossing item other) →
      (ok (item, o) : Result (scene.Item × alloc.vec.Vec scene.Finding))
        ⦃ r => r.1 = item ∧ Appends o.val r.2.val 1 (Overlapping s i.val j.val) ⦄ := by
    intro h
    refine (WP.spec_ok _).mpr ⟨rfl, Appends.refl (fun v ⟨x, y, _, hx, hy, _, hp, he, ht, hc, _⟩ => ?_)⟩
    cases hit.symm.trans hx
    cases hother.symm.trans hy
    rcases h with h | h | h | h
    · exact h hp
    · exact he h
    · exact ht h
    · exact hc h
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec other.role)
  obtain ⟨x, hx, hx'⟩ := returns (same_index_iff other.edge item.edge)
  obtain ⟨y, hy, hy'⟩ := returns (share_trunk_spec s w i j item other hit hother)
  obtain ⟨z, hz, hz'⟩ := returns (is_crossing_spec item other ri ro)
  simp only [hb, Std.bind_ok]
  cases b with
  | false => exact none (Or.inl (fun h => by have := hb'.mpr h; cases this))
  | true =>
    simp only [ite_true, hx, Std.bind_ok]
    cases x with
    | true => simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inl (hx'.mp rfl)))
    | false =>
      simp only [Bool.false_eq_true, ite_false, hy, Std.bind_ok]
      cases y with
      | true =>
        simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inr (Or.inl (hy'.mp rfl))))
      | false =>
        simp only [Bool.false_eq_true, ite_false, hz, Std.bind_ok]
        cases z with
        | true =>
          simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inr (Or.inr (hz'.mp rfl))))
        | false =>
          simp only [Bool.false_eq_true, ite_false]
          apply WP.spec_bind (require_clear_spec _ _ _ _ _ _ ri ro o (ho hlt))
          intro r hr
          refine (WP.spec_ok _).mpr ⟨rfl, hr.weaken le_rfl (fun v ⟨p, q, _, hp, hq, _, _, _, _, _, hv, near⟩ => ?_)⟩
          cases hit.symm.trans hp
          cases hother.symm.trans hq
          exact ⟨hv, by rw [ink_gap_val]; exact near⟩

theorem edge_overlap_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.overlap.edge_overlap s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, Overlapping s i j v) ⦄ := by
  unfold route.overlap.edge_overlap route.overlap.edge_overlap_loop
  refine WP.spec_mono (scan_spec (route.overlap.edge_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, Overlapping s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.overlap.edge_overlap_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    simp only [hb, Std.bind_ok]
    split
    · exact overlapped_after_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, x, _, _, hx, _, hp, _⟩ => ?_))
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hp) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G008 -/

theorem labels_met_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.labels_met s i item.rect out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, OverLabel s i.val j v) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  unfold route.labels_met route.labels_met_loop
  refine WP.spec_mono (scan_spec (route.labels_met_loop.body s i item.rect) out 0#usize
    s.items.val.length 1 (OverLabel s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.labels_met_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Label)
    simp only [hb, Std.bind_ok]
    split
    · apply WP.spec_bind (room_spec other)
      rintro _ rfl
      have item_ok := w.items _ _ hother
      refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri
        (roomOf_inRange item_ok.rectInRange item_ok.slotInRange) o (ho hlt))
        (fun r hr => hr.weaken le_rfl (fun v ⟨x, y, hx, hy, _, _, hv, near⟩ => ?_))
      cases hit.symm.trans hx
      cases hother.symm.trans hy
      exact ⟨hv, by rw [ink_gap_val]; exact near⟩
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, y, _, hy, _, hl, _⟩ => ?_))
      cases hother.symm.trans hy
      exact absurd (hb'.mpr hl) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem edge_over_label_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_over_label s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, OverLabel s i j v) ⦄ := by
  unfold route.edge_over_label route.edge_over_label_loop
  refine WP.spec_mono (scan_spec (route.edge_over_label_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, OverLabel s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.edge_over_label_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    simp only [hb, Std.bind_ok]
    split
    · exact labels_met_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, x, _, hx, _, hp, _⟩ => ?_))
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hp) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G009: where a segment may join -/

theorem is_square_spec (r : geom.Rect) (h : InRange r) (side : I32) :
    route.convention.is_square r side ⦃ b => (b = true ↔
      r.x1.val - r.x0.val = side.val ∧ r.y1.val - r.y0.val = side.val) ⦄ := by
  unfold route.convention.is_square
  apply WP.spec_bind (width_exact r h)
  intro w hw
  split
  · apply WP.spec_bind (height_exact r h)
    intro ht hh
    simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    exfalso
    scalar_tac

theorem either_same_spec (a b c d : I32) :
    route.convention.either_same a b c d ⦃ r => (r = true ↔ a.val = b.val ∨ c.val = d.val) ⦄ := by
  unfold route.convention.either_same
  have x : (a = b) ↔ a.val = b.val := by constructor <;> intro t <;> scalar_tac
  have y : (c = d) ↔ c.val = d.val := by constructor <;> intro t <;> scalar_tac
  split <;> simp_all [WP.spec_ok]

theorem corner_spec (a d : geom.Rect) (ha : InRange a) (hd : InRange d) :
    route.convention.corner a d ⦃ r => (r = true ↔ Cornered a d) ⦄ := by
  unfold route.convention.corner Cornered
  apply WP.spec_bind (height_exact a ha)
  intro w hw
  obtain ⟨o, ho, ho'⟩ := returns (axis_spec a ha)
  obtain ⟨p, hp, hp'⟩ := returns (axis_spec d hd)
  obtain ⟨wd, hwd, hwd'⟩ := returns (width_exact d hd)
  have same : (wd = w) ↔ d.x1.val - d.x0.val = a.y1.val - a.y0.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [ho, hp, hwd, Std.bind_ok, ← ho'.1, ← hp'.2, ← same]
  have no : (ok false : Result Bool) ⦃ r => (r = true ↔ False) ⦄ := by simp [WP.spec_ok]
  rcases o with _ | ⟨_ | _⟩
  · simpa using no
  swap
  · simpa using no
  rcases p with _ | ⟨_ | _⟩
  · simpa using no
  · simpa using no
  simp only [Std.bind_ok, ite_true, true_and]
  split
  swap
  · have : ¬wd = w := by assumption
    simp [WP.spec_ok, this]
  rename_i e
  simp only [e, true_and]
  apply WP.spec_bind (intersection_value a d)
  rintro c ⟨hnone, hsome⟩
  cases c with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨h1, h2, _⟩
    exact (hnone.mp rfl) ⟨h1, h2⟩
  | some common =>
    have nonempty : max a.x0.val d.x0.val < min a.x1.val d.x1.val ∧
        max a.y0.val d.y0.val < min a.y1.val d.y1.val := by
      by_contra h
      have := hnone.mpr h
      cases this
    obtain ⟨c0, c1, c2, c3⟩ := hsome common rfl
    have inr : InRange common := by
      unfold InRange Admissible at ha hd ⊢
      unfold limit at ha hd ⊢
      omega
    obtain ⟨q, hq, hq'⟩ := returns (is_square_spec common inr w)
    obtain ⟨u, hu, hu'⟩ := returns (either_same_spec common.x0 a.x0 common.x1 a.x1)
    obtain ⟨v, hv, hv'⟩ := returns (either_same_spec common.y0 d.y0 common.y1 d.y1)
    rw [c0, c1, c2, c3, hw] at hq'
    rw [c0, c2] at hu'
    rw [c1, c3] at hv'
    simp only [hq, hu, hv, Std.bind_ok, nonempty.1, nonempty.2, true_and, ← hu', ← hv']
    rw [← and_assoc, ← hq']
    cases q <;> cases u <;> simp [WP.spec_ok]

theorem join_spec (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    route.convention.join a b ⦃ r => (r = true ↔ Joins a b) ⦄ := by
  unfold route.convention.join Joins
  obtain ⟨x, hx, hx'⟩ := returns (corner_spec a b ha hb)
  obtain ⟨y, hy, hy'⟩ := returns (corner_spec b a hb ha)
  simp only [hx, hy, Std.bind_ok, ← hx', ← hy']
  cases x <;> simp [WP.spec_ok]

theorem across_end_on_spec (seg : geom.Rect) (e : route.convention.End) (box : geom.Rect) (inside : Bool)
    (p : Prop) (hp : inside = true ↔ p) :
    route.convention.across_end_on seg e box inside ⦃ r => (r = true ↔
      AcrossEndOn seg (match e with | .Low => true | .High => false) box p) ⦄ := by
  unfold route.convention.across_end_on AcrossEndOn
  have eq : ∀ a b : I32, (a = b) ↔ a.val = b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  have le : ∀ a b : I32, (a ≤ b) ↔ a.val ≤ b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  have lt : ∀ a b : I32, (a < b) ↔ a.val < b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  cases e <;> simp only [Std.bind_ok] <;>
  · apply WP.spec_bind (and_spec _ _ _ (fun _ => decide_spec _))
    intro beside hbeside
    apply WP.spec_bind (or_spec _ _ _ (fun _ => and_spec _ _ _ (fun _ => decide_spec _)))
    intro side hside
    refine WP.spec_mono (and_spec _ _ _ (fun _ => and_spec _ (ok side) (side = true)
      (fun _ => (WP.spec_ok _).mpr Iff.rfl))) (fun r hr => ?_)
    rw [hr, hbeside, hside]
    simp only [eq, le, lt, hp, and_assoc, Bool.false_eq_true, ite_true, ite_false]

theorem end_on_spec (seg : geom.Rect) (e : route.convention.End) (box : geom.Rect) (inside : Bool)
    (p : Prop) (hp : inside = true ↔ p) (hs : InRange seg) :
    route.convention.end_on seg e box inside ⦃ r => (r = true ↔
      EndOn seg (match e with | .Low => true | .High => false) box p) ⦄ := by
  unfold route.convention.end_on EndOn
  apply WP.spec_bind (axis_spec seg hs)
  rintro o ⟨ha, hd⟩
  rcases o with _ | ⟨_ | _⟩
  · have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
    have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
    simp [WP.spec_ok, na, nd]
  · have a : Across seg := ha.mp rfl
    have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
    refine WP.spec_mono (across_end_on_spec seg e box inside p hp) (fun r hr => ?_)
    simp [hr, a, nd]
  · have d : Down seg := hd.mp rfl
    have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
    unfold route.convention.transposed
    simp only [Std.bind_ok]
    refine WP.spec_mono (across_end_on_spec _ e _ inside p hp) (fun r hr => ?_)
    simp only [hr, d, na, false_and, false_or, true_and]
    rfl

theorem is_joined_at_spec (seg : geom.Rect) (e : route.convention.End) (n : Option geom.Rect)
    (hs : InRange seg) (hn : ∀ o, n = some o → InRange o) :
    route.convention.is_joined_at seg e n ⦃ r => (r = true ↔ ∃ other, n = some other ∧
      ContinuedAt seg (match e with | .Low => true | .High => false) other) ⦄ := by
  unfold route.convention.is_joined_at ContinuedAt
  cases n with
  | none => simp [WP.spec_ok]
  | some other =>
    have eq : ∀ a b : I32, (a = b) ↔ a.val = b.val := fun a b => by
      constructor <;> intro t <;> scalar_tac
    apply WP.spec_bind (join_spec seg other hs (hn other rfl))
    intro j hj
    simp only [Option.some.injEq, exists_eq_left', ← hj]
    split
    swap
    · have : j = false := by simp_all
      simp [WP.spec_ok, this]
    have jt : j = true := by assumption
    apply WP.spec_bind (axis_spec seg hs)
    rintro o ⟨ha, hd⟩
    rcases o with _ | ⟨_ | _⟩
    · have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
      have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
      simp [WP.spec_ok, na, nd]
    · have a : Across seg := ha.mp rfl
      have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
      cases e <;> simp [WP.spec_ok, jt, a, nd, eq]
    · have d : Down seg := hd.mp rfl
      have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
      cases e <;> simp [WP.spec_ok, jt, d, na, eq]

theorem free_end_on_spec (seg : geom.Rect) (n : Option geom.Rect) (box : geom.Rect)
    (inside : Bool) (p : Prop) (hp : inside = true ↔ p) (hs : InRange seg)
    (hn : ∀ o, n = some o → InRange o) :
    route.chain.free_end_on seg n box inside ⦃ r => (r = true ↔ FreeEndOn seg n box p) ⦄ := by
  obtain ⟨a, ha, ha'⟩ := returns (end_on_spec seg .Low box inside p hp hs)
  obtain ⟨b, hb, hb'⟩ := returns (end_on_spec seg .High box inside p hp hs)
  obtain ⟨c, hc, hc'⟩ := returns (is_joined_at_spec seg .Low n hs hn)
  obtain ⟨d, hd, hd'⟩ := returns (is_joined_at_spec seg .High n hs hn)
  simp only at ha' hb' hc' hd'
  have free : ∀ low : Bool, (∀ other, n = some other → ¬ContinuedAt seg low other) ↔
      ¬∃ other, n = some other ∧ ContinuedAt seg low other := by simp
  unfold route.chain.free_end_on FreeEndOn
  rw [Bool.exists_bool]
  simp only [free, ← ha', ← hb', ← hc', ← hd']
  simp only [ha, hb, hc, hd, Std.bind_ok]
  cases a <;> cases b <;> cases c <;> cases d <;> simp [WP.spec_ok, hc, hd]

theorem rect_of_spec (s : scene.Scene) (i : Usize) :
    route.rect_of s i ⦃ o => o = rectAt s i.val ⦄ := by
  unfold route.rect_of rectAt
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
  cases s.items.val[i.val]? <;> simp [WP.spec_ok]

theorem rectAt_inRange {s : scene.Scene} (w : WellFormed s) {i : Nat} {r : geom.Rect}
    (h : rectAt s i = some r) : InRange r := by
  unfold rectAt at h
  obtain ⟨it, hit, rfl⟩ := Option.map_eq_some_iff.mp h
  exact (w.items _ _ hit).rectInRange

theorem starts_on_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (seg : geom.Rect) (hseg : InRange seg) (edge : scene.Edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.chain.starts_on s seg edge ⦃ r => (r = true ↔ StartsAt s seg edge) ⦄ := by
  unfold route.chain.starts_on StartsAt
  apply WP.spec_bind (rect_of_spec s edge.«from»)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some box =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.«from» edge.to)
    intro inside hinside
    have neighbour : (if edge.count > 1#usize then do
          let i ← lift (core.num.Usize.saturating_add edge.first 1#usize)
          route.rect_of s i
        else ok none) ⦃ n => n = if 1 < edge.count.val then rectAt s (edge.first.val + 1)
          else none ⦄ := by
      have one : (1#usize).val = 1 := by simp
      split
      · have : 1 < edge.count.val := by scalar_tac
        apply WP.spec_bind (sat_add_spec edge.first 1#usize)
        intro i hi
        have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
        have e : i.val = edge.first.val + 1 := by omega
        refine WP.spec_mono (rect_of_spec s i) (fun r hr => ?_)
        rw [hr, e, if_pos this]
      · have : ¬1 < edge.count.val := by scalar_tac
        simp [WP.spec_ok, this]
    apply WP.spec_bind neighbour
    intro n hn
    rw [← hn]
    refine free_end_on_spec seg n box inside _ hinside hseg (fun o ho' => ?_)
    rw [ho'] at hn
    split at hn
    · exact rectAt_inRange w hn.symm
    · cases hn

theorem opposite_ends_on_spec (s : scene.Scene) (hs : ParentsEarlier s) (seg : geom.Rect)
    (hseg : InRange seg) (edge : scene.Edge) (tgt : geom.Rect) (to_inside : Bool)
    (hto : to_inside = true ↔ Anc s edge.to.val edge.«from».val) :
    route.chain.opposite_ends_on s seg edge tgt to_inside
      ⦃ r => (r = true ↔ SpansBoth s seg edge tgt) ⦄ := by
  unfold route.chain.opposite_ends_on SpansBoth
  apply WP.spec_bind (rect_of_spec s edge.«from»)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some box =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.«from» edge.to)
    intro fi hfi
    obtain ⟨a, ha, ha'⟩ := returns (end_on_spec seg .Low box fi _ hfi hseg)
    obtain ⟨b, hb, hb'⟩ := returns (end_on_spec seg .High tgt to_inside _ hto hseg)
    obtain ⟨c, hc, hc'⟩ := returns (end_on_spec seg .High box fi _ hfi hseg)
    obtain ⟨d, hd, hd'⟩ := returns (end_on_spec seg .Low tgt to_inside _ hto hseg)
    simp only at ha' hb' hc' hd'
    rw [Bool.exists_bool]
    simp only [Bool.not_false, Bool.not_true, ← ha', ← hb', ← hc', ← hd']
    simp only [ha, hb, hc, hd, Std.bind_ok]
    cases a <;> cases b <;> cases c <;> cases d <;> simp [WP.spec_ok, hb, hd]

theorem ends_on_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (seg : geom.Rect) (hseg : InRange seg) (edge : scene.Edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.chain.ends_on s seg edge ⦃ r => (r = true ↔ EndsAt s seg edge) ⦄ := by
  unfold route.chain.ends_on EndsAt
  apply WP.spec_bind (rect_of_spec s edge.to)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some tgt =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.to edge.«from»)
    intro inside hinside
    split
    · have many : 1 < edge.count.val := by scalar_tac
      simp only [many, forall_const, not_true_eq_false, IsEmpty.forall_iff, and_true]
      obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge run)
      simp only [hl, Std.bind_ok, lift]
      have e : (core.num.Usize.saturating_sub l 1#usize).val = lastOf edge - 1 := by
        rw [sat_sub_val, hl']; simp
      apply WP.spec_bind (rect_of_spec s _)
      intro n hn
      rw [e] at hn
      rw [← hn]
      exact free_end_on_spec seg n tgt inside _ hinside hseg
        (fun o ho' => rectAt_inRange w (hn.symm.trans ho'))
    · have single : ¬1 < edge.count.val := by scalar_tac
      simp only [single, IsEmpty.forall_iff, true_and, not_false_eq_true, forall_const]
      apply WP.spec_bind (starts_on_spec s w hs seg hseg edge run)
      intro st hst
      split
      · have starts := hst.mp (by assumption)
        refine WP.spec_mono (opposite_ends_on_spec s hs seg hseg edge tgt inside hinside)
          (fun r hr => ?_)
        simp [hr, starts]
      · have no : ¬StartsAt s seg edge := fun h => absurd (hst.mpr h) (by assumption)
        refine WP.spec_mono (free_end_on_spec seg none tgt inside _ hinside hseg (by simp))
          (fun r hr => ?_)
        simp [hr, no]

/-! ## G009: the passes -/

/-- Push the finding of a broken route. -/
theorem report_broken_spec (a : Usize) (b : Option Usize) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) (need : Subject → Prop)
    (sole : ∀ v, need v → v = (.RouteBroken, a.val, b.map (·.val))) :
    (do
      let f ← route.chain.broken a b
      alloc.vec.Vec.push out f) ⦃ r => Appends out.val r.val 1 need ⦄ := by
  unfold route.chain.broken
  simp only [Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  rw [hr]
  refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
  rw [sole v hv]; exact ⟨rfl, rfl, rfl⟩

theorem break_between_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.break_between s i item edge j other out
      ⦃ r => Appends out.val r.val 1 (BrokenAt s i.val j.val) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have run : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  have open_ : ∀ v, BrokenAt s i.val j.val v → v = (.RouteBroken, i.val, some j.val) ∧
      ((other.role = .Segment ∧ other.edge = item.edge ∧
          ((j.val = i.val + 1 ∧ ¬Joins item.rect other.rect) ∨
            (i.val + 1 < j.val ∧ Meet item.rect other.rect))) ∨
        (other.role = .Box ∧
          ((i.val = edge.first.val ∧ j.val = edge.«from».val ∧ ¬StartsAt s item.rect edge) ∨
            (i.val = lastOf edge ∧ j.val = edge.to.val ∧ ¬EndsAt s item.rect edge)))) := by
    rintro v ⟨it', edge', other', h1, h2, _, h4, hv, h⟩
    cases hit.symm.trans h1
    cases hother.symm.trans h2
    cases hedge.symm.trans h4
    exact ⟨hv, h⟩
  have sole : ∀ v, BrokenAt s i.val j.val v → v = (.RouteBroken, i.val, (some j).map (·.val)) :=
    fun v h => (open_ v h).1
  have quiet : (∀ v, ¬BrokenAt s i.val j.val v) →
      (ok out : Result (alloc.vec.Vec scene.Finding))
        ⦃ r => Appends out.val r.val 1 (BrokenAt s i.val j.val) ⦄ :=
    fun h => (WP.spec_ok _).mpr (Appends.refl h)
  unfold route.chain.break_between
  simp only [lift, Std.bind_ok]
  have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
    rw [sat_add_val]; have : (1#usize).val = 1 := by simp
    omega
  cases hrole : other.role <;> dsimp only
  case Label =>
    refine quiet (fun v h => ?_)
    rcases (open_ v h).2 with ⟨h, _⟩ | ⟨h, _⟩ <;> rw [hrole] at h <;> cases h
  case Curve =>
    refine quiet (fun v h => ?_)
    rcases (open_ v h).2 with ⟨h, _⟩ | ⟨h, _⟩ <;> rw [hrole] at h <;> cases h
  case Mark =>
    refine quiet (fun v h => ?_)
    rcases (open_ v h).2 with ⟨h, _⟩ | ⟨h, _⟩ <;> rw [hrole] at h <;> cases h
  case Box =>
    have box : ∀ v, BrokenAt s i.val j.val v →
        (i.val = edge.first.val ∧ j.val = edge.«from».val ∧ ¬StartsAt s item.rect edge) ∨
          (i.val = lastOf edge ∧ j.val = edge.to.val ∧ ¬EndsAt s item.rect edge) := by
      intro v h
      rcases (open_ v h).2 with ⟨h, _⟩ | ⟨_, h⟩
      · rw [hrole] at h; cases h
      · exact h
    obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge run)
    have atFrom : (if i = edge.first then ok (decide (j = edge.«from»)) else ok false)
        ⦃ b => (b = true ↔ i.val = edge.first.val ∧ j.val = edge.«from».val) ⦄ := by
      split
      · simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac
    have atTo : (if i = l then ok (decide (j = edge.to)) else ok false)
        ⦃ b => (b = true ↔ i.val = lastOf edge ∧ j.val = edge.to.val) ⦄ := by
      rw [← hl']
      split
      · simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac
    apply WP.spec_bind atFrom
    intro af haf
    simp only [hl, Std.bind_ok]
    apply WP.spec_bind atTo
    intro at_ hat
    have starts := starts_on_spec s w hs item.rect ri edge run
    have ends := ends_on_spec s w hs item.rect ri edge run
    have first : (if af = true then do
          let b ← route.chain.starts_on s item.rect edge
          ok (item, decide ¬(b = true))
        else ok (item, false)) ⦃ p => p.1 = item ∧
          (p.2 = true ↔ af = true ∧ ¬StartsAt s item.rect edge) ⦄ := by
      split
      · apply WP.spec_bind starts
        intro b hb
        simp only [WP.spec_ok, decide_eq_true_eq, true_and]
        rw [hb]; simp [*]
      · simp_all [WP.spec_ok]
    apply WP.spec_bind first
    rintro ⟨item1, loose⟩ ⟨e1, hloose⟩
    dsimp only at e1 hloose ⊢
    subst item1
    have second : (if at_ = true then do
          let b ← route.chain.ends_on s item.rect edge
          ok (decide ¬(b = true))
        else ok false) ⦃ q => (q = true ↔ at_ = true ∧ ¬EndsAt s item.rect edge) ⦄ := by
      split
      · apply WP.spec_bind ends
        intro b hb
        simp only [WP.spec_ok, decide_eq_true_eq]
        rw [hb]; simp [*]
      · simp_all [WP.spec_ok]
    apply WP.spec_bind second
    intro loose_end hend
    split
    · exact report_broken_spec i (some j) out room _ sole
    split
    · exact report_broken_spec i (some j) out room _ sole
    refine quiet (fun v h => ?_)
    rcases box v h with ⟨a, b, c⟩ | ⟨a, b, c⟩
    · exact absurd (hloose.mpr ⟨haf.mpr ⟨a, b⟩, c⟩) (by assumption)
    · exact absurd (hend.mpr ⟨hat.mpr ⟨a, b⟩, c⟩) (by assumption)
  case Segment =>
    have seg : ∀ v, BrokenAt s i.val j.val v → other.edge = item.edge ∧
        ((j.val = i.val + 1 ∧ ¬Joins item.rect other.rect) ∨
          (i.val + 1 < j.val ∧ Meet item.rect other.rect)) := by
      intro v h
      rcases (open_ v h).2 with ⟨_, h⟩ | ⟨h, _⟩
      · exact h
      · rw [hrole] at h; cases h
    obtain ⟨b, hb, hb'⟩ := returns (same_index_iff other.edge item.edge)
    obtain ⟨c, hc, hc'⟩ := returns (join_spec item.rect other.rect ri ro)
    simp only [hb, hc, Std.bind_ok]
    cases b with
    | false =>
      simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
      refine quiet (fun v h => ?_)
      have := hb'.mpr (seg v h).1
      cases this
    | true =>
      have eqj : (j = core.num.Usize.saturating_add i 1#usize) ↔ j.val = i.val + 1 := by
        rw [← next]; constructor <;> intro t <;> scalar_tac
      have gtj : (j > core.num.Usize.saturating_add i 1#usize) ↔ i.val + 1 < j.val := by
        rw [← next]; constructor <;> intro t <;> scalar_tac
      simp only [ite_true, eqj, gtj]
      by_cases h1 : j.val = i.val + 1
      · have h2 : ¬i.val + 1 < j.val := by omega
        simp only [if_pos h1, if_neg h2]
        cases c with
        | true =>
          simp only [ite_true, Std.bind_ok, lt_irrefl, ite_false]
          refine quiet (fun v h => ?_)
          rcases (seg v h).2 with ⟨_, n⟩ | ⟨n, _⟩
          · exact n (hc'.mp rfl)
          · omega
        | false =>
          simp only [Bool.false_eq_true, ite_false, lt_irrefl]
          exact WP.spec_bind (report_broken_spec i (some j) out room _ sole)
            (fun r hr => (WP.spec_ok _).mpr hr)
      · simp only [if_neg h1, Std.bind_ok]
        by_cases h2 : i.val + 1 < j.val
        · simp only [if_pos h2]
          refine WP.spec_mono (require_disjoint_spec _ i j _ _ out room)
            (fun r hr => hr.weaken le_rfl (fun v h => ?_))
          rcases (seg v h).2 with ⟨n, _⟩ | ⟨_, m⟩
          · exact absurd n h1
          · exact ⟨(open_ v h).1, m⟩
        · simp only [if_neg h2]
          refine quiet (fun v h => ?_)
          rcases (seg v h).2 with ⟨n, _⟩ | ⟨n, _⟩
          · exact h1 n
          · exact h2 n

theorem breaks_of_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.breaks_of s i item edge out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, BrokenAt s i.val j v) ⦄ := by
  unfold route.chain.breaks_of route.chain.breaks_of_loop
  refine WP.spec_mono (scan_spec (route.chain.breaks_of_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (BrokenAt s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.chain.breaks_of_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    exact break_between_spec s w hs i item hit hseg edge hedge j other hother o (ho hlt)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem loose_mark_spec (s : scene.Scene) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.loose_mark s i item.rect edge out
      ⦃ r => Appends out.val r.val 1 (Hanging s i.val) ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.chain.loose_mark route.chain.loose_mark_loop
  simp only [lift, Std.bind_ok]
  have hend : (core.num.Usize.saturating_add edge.first edge.count).val =
      edge.first.val + edge.count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add edge.first edge.count = last at hend
  apply loop.spec_decr_nat
    (measure := fun k : Usize => last.val - k.val)
    (inv := fun k : Usize => edge.first.val ≤ k.val ∧ ∀ (n : Nat) segment, edge.first.val ≤ n →
      n < k.val → n < last.val → s.items.val[n]? = some segment → ¬Meet item.rect segment.rect)
  · intro k ⟨hk, hinv⟩
    unfold route.chain.loose_mark_loop.body
    have one : (1#usize).val = 1 := by simp
    split
    swap
    · have past : last.val ≤ k.val := by scalar_tac
      have push := report_broken_spec i none out room (Hanging s i.val)
        (fun v ⟨_, _, _, _, _, hv, _⟩ => hv)
      unfold route.chain.broken at push ⊢
      simp only [Std.bind_ok] at push ⊢
      exact WP.spec_bind push (fun r hr => (WP.spec_ok _).mpr hr)
    have below : k.val < last.val := by scalar_tac
    have next : ∀ x, s.items.val[k.val]? = x →
        (∀ segment, x = some segment → ¬Meet item.rect segment.rect) →
        (do
          let s2 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont s2 : ControlFlow Usize (alloc.vec.Vec scene.Finding)))
          ⦃ r => match r with
            | .done y => Appends out.val y.val 1 (Hanging s i.val)
            | .cont k' => (edge.first.val ≤ k'.val ∧ ∀ (n : Nat) segment, edge.first.val ≤ n →
                n < k'.val → n < last.val → s.items.val[n]? = some segment →
                  ¬Meet item.rect segment.rect) ∧ last.val - k'.val < last.val - k.val ⦄ := by
      intro x hx free
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      refine (WP.spec_ok _).mpr ⟨⟨by omega, fun n segment h1 h2 h3 h4 => ?_⟩, by omega⟩
      by_cases h : n = k.val
      · subst h; exact free segment (hx.symm.trans h4)
      · exact hinv n segment h1 (by omega) h3 h4
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
    cases hx : s.items.val[k.val]? with
    | none =>
      dsimp only
      refine WP.spec_mono (next _ hx (by simp)) (fun r hr => ?_)
      cases r <;> exact hr
    | some segment =>
      obtain ⟨b, hb, hb'⟩ := returns (intersects_iff item.rect segment.rect)
      simp only [hb, Std.bind_ok]
      split
      · have met : Meet item.rect segment.rect := hb'.mp (by assumption)
        refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨it', e', h1, _, h3, _, free⟩ => ?_))
        cases hit.symm.trans h1
        cases hedge.symm.trans h3
        exact free k.val segment hk (by omega) hx met
      · refine WP.spec_mono (next _ hx (fun seg' e met => ?_)) (fun r hr => by cases r <;> exact hr)
        cases e
        exact absurd (hb'.mpr met) (by assumption)
  · exact ⟨le_rfl, fun n _ h1 h2 => by omega⟩

theorem outside_span_spec (j lo hi : Usize) (hlo : lo.val + 1 ≤ Usize.max) :
    route.chain.outside_span j lo hi ⦃ b => (b = true ↔ j.val < hi.val - 1 ∨ lo.val + 1 < j.val) ⦄ := by
  unfold route.chain.outside_span
  simp only [lift, Std.bind_ok]
  have hsub : (core.num.Usize.saturating_sub hi 1#usize).val = hi.val - 1 := by
    rw [sat_sub_val]
    have : (1#usize).val = 1 := by simp
    omega
  have hadd : (core.num.Usize.saturating_add lo 1#usize).val = lo.val + 1 := by
    rw [sat_add_val]
    have : (1#usize).val = 1 := by simp
    omega
  split
  · simp only [WP.spec_ok, true_iff]
    left; have : j.val < (core.num.Usize.saturating_sub hi 1#usize).val := by scalar_tac
    omega
  · simp only [WP.spec_ok, decide_eq_true_eq]
    have hnot : ¬j.val < hi.val - 1 := by
      have : (core.num.Usize.saturating_sub hi 1#usize).val ≤ j.val := by scalar_tac
      omega
    constructor
    · intro h; right; have : (core.num.Usize.saturating_add lo 1#usize).val < j.val := by scalar_tac
      omega
    · rintro (h | h)
      · exact absurd h hnot
      · scalar_tac

theorem spans_disjoint_spec (lo1 hi1 lo2 hi2 : Usize) :
    route.chain.spans_disjoint lo1 hi1 lo2 hi2 ⦃ b => (b = true ↔ hi1.val < lo2.val ∨ hi2.val < lo1.val) ⦄ := by
  unfold route.chain.spans_disjoint
  split
  · simp only [WP.spec_ok, true_iff]; left; scalar_tac
  · simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro h; right; scalar_tac
    · rintro (h | h)
      · exfalso; scalar_tac
      · scalar_tac

theorem marks_must_part_spec (s : scene.Scene) (first second : scene.Item) (edge : scene.Edge)
    (g : GoodEdge s edge) (h1 : InRange first.rect) (h2 : InRange second.rect)
    (lo1 hi1 lo2 hi2 : Usize) :
    route.chain.marks_must_part s first second edge (lo1, hi1) (lo2, hi2)
      ⦃ b => (b = true ↔ (hi1.val < lo2.val ∨ hi2.val < lo1.val) ∨
        IsHead s first edge ∨ IsHead s second edge) ⦄ := by
  unfold route.chain.marks_must_part
  apply WP.spec_bind (spans_disjoint_spec lo1 hi1 lo2 hi2)
  intro d hd
  split
  · simp only [WP.spec_ok, true_iff]; exact Or.inl (hd.mp (by assumption))
  apply WP.spec_bind (is_head_spec s edge g first h1)
  intro a ha
  split
  · simp only [WP.spec_ok, true_iff]; exact Or.inr (Or.inl (ha.mp (by assumption)))
  apply WP.spec_mono (is_head_spec s edge g second h2)
  intro c hc
  constructor
  · intro h; exact Or.inr (Or.inr (hc.mp h))
  · rintro (h | h | h)
    · exact absurd (hd.mpr h) (by assumption)
    · exact absurd (ha.mpr h) (by assumption)
    · exact hc.mpr h

theorem stands_on_unique {s : scene.Scene} {i : Nat} {it : scene.Item} {edge : scene.Edge}
    {lo1 hi1 lo2 hi2 : Nat} (h1 : StandsOn s i it edge lo1 hi1) (h2 : StandsOn s i it edge lo2 hi2) :
    lo1 = lo2 ∧ hi1 = hi2 := by
  rcases h1 with ⟨hs, rfl, rfl⟩ | ⟨hns, tl1, th1, hb1⟩
  · rcases h2 with ⟨_, rfl, rfl⟩ | ⟨hns, _⟩
    · exact ⟨rfl, rfl⟩
    · exact absurd hs hns
  · rcases h2 with ⟨hs, _⟩ | ⟨_, tl2, th2, hb2⟩
    · exact absurd hs hns
    · have a := hb1 lo2 tl2
      have b := hb2 lo1 tl1
      have c := hb1 hi2 th2
      have d := hb2 hi1 th1
      omega

theorem mark_break_between_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge) (g : GoodEdge s edge) (lo hi : Usize)
    (hstand : StandsOn s i.val item edge lo.val hi.val) (hlo : lo.val + 1 ≤ Usize.max)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.mark_break_between s (i, item) edge (lo, hi) (j, other) out
      ⦃ r => Appends out.val r.val 1 (MarkBrokenAt s i.val j.val) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have open_ : ∀ v, MarkBrokenAt s i.val j.val v →
      v = (.RouteBroken, i.val, some j.val) ∧ other.edge = item.edge ∧ Contact item.rect other.rect ∧
      ((other.role = .Segment ∧ (j.val < hi.val - 1 ∨ lo.val + 1 < j.val)) ∨
        (other.role = .Mark ∧ i.val < j.val ∧ ∃ lo2 hi2, StandsOn s j.val other edge lo2 hi2 ∧
          ((hi.val < lo2 ∨ hi2 < lo.val) ∨ IsHead s item edge ∨ IsHead s other edge))) := by
    rintro v ⟨it', e', o', lo', hi', h1, h2, _, h3, h4, h5, hv, hc, body⟩
    cases hit.symm.trans h1
    cases hother.symm.trans h2
    cases hedge.symm.trans h3
    obtain ⟨rfl, rfl⟩ := stands_on_unique hstand h5
    exact ⟨hv, h4, hc, body⟩
  have quiet : (∀ v, ¬MarkBrokenAt s i.val j.val v) →
      (ok out : Result (alloc.vec.Vec scene.Finding))
        ⦃ r => Appends out.val r.val 1 (MarkBrokenAt s i.val j.val) ⦄ :=
    fun h => (WP.spec_ok _).mpr (Appends.refl h)
  unfold route.chain.mark_break_between
  apply WP.spec_bind (same_index_iff other.edge item.edge)
  intro b hb'
  cases b with
  | false =>
    simp only [Bool.false_eq_true, ite_false]
    exact quiet (fun v h => by have := hb'.mpr (open_ v h).2.1; cases this)
  | true =>
    simp only [ite_true]
    cases hrole : other.role <;> dsimp only
    case Box =>
      refine quiet (fun v h => ?_)
      rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨hr, _⟩ <;> rw [hrole] at hr <;> cases hr
    case Label =>
      refine quiet (fun v h => ?_)
      rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨hr, _⟩ <;> rw [hrole] at hr <;> cases hr
    case Curve =>
      refine quiet (fun v h => ?_)
      rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨hr, _⟩ <;> rw [hrole] at hr <;> cases hr
    case Segment =>
      apply WP.spec_bind (outside_span_spec j lo hi hlo)
      intro b1 hb1
      split
      · refine WP.spec_mono (require_separated_spec _ i j item.rect other.rect ri ro out room)
          (fun r hr => hr.weaken le_rfl (fun v h => ⟨(open_ v h).1, (open_ v h).2.2.1⟩))
      · refine quiet (fun v h => ?_)
        rcases (open_ v h).2.2.2 with ⟨_, hspan⟩ | ⟨hr, _⟩
        · exact absurd (hb1.mpr hspan) (by assumption)
        · rw [hrole] at hr; cases hr
    case Mark =>
      split
      swap
      · refine quiet (fun v h => ?_)
        rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨_, hlt, _⟩
        · rw [hrole] at hr; cases hr
        · exfalso; scalar_tac
      obtain ⟨o2, ho2, ho2'⟩ := returns (stands_on_spec s j other edge g)
      simp only [ho2, Std.bind_ok]
      cases o2 with
      | none =>
        refine quiet (fun v h => ?_)
        rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨_, _, lo2, hi2, hs2, _⟩
        · rw [hrole] at hr; cases hr
        · obtain ⟨_, _, e, _⟩ := (ho2' lo2 hi2).mp hs2; cases e
      | some p =>
        obtain ⟨lo2, hi2⟩ := p
        dsimp only
        have hs2 : StandsOn s j.val other edge lo2.val hi2.val :=
          (ho2' lo2.val hi2.val).mpr ⟨lo2, hi2, rfl, rfl, rfl⟩
        apply WP.spec_bind (marks_must_part_spec s item other edge g ri ro lo hi lo2 hi2)
        intro b1 hb1
        split
        · refine WP.spec_mono (require_separated_spec _ i j item.rect other.rect ri ro out room)
            (fun r hr => hr.weaken le_rfl (fun v h => ⟨(open_ v h).1, (open_ v h).2.2.1⟩))
        · refine quiet (fun v h => ?_)
          rcases (open_ v h).2.2.2 with ⟨hr, _⟩ | ⟨_, _, lo2', hi2', hs2', hpart⟩
          · rw [hrole] at hr; cases hr
          · obtain ⟨rfl, rfl⟩ := stands_on_unique hs2 hs2'
            exact absurd (hb1.mpr hpart) (by assumption)

theorem own_mark_breaks_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge) (g : GoodEdge s edge) (lo hi : Usize)
    (hstand : StandsOn s i.val item edge lo.val hi.val) (hlo : lo.val + 1 ≤ Usize.max)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.own_mark_breaks s i item edge (lo, hi) out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, MarkBrokenAt s i.val j v) ⦄ := by
  unfold route.chain.own_mark_breaks route.chain.own_mark_breaks_loop
  refine WP.spec_mono (scan_spec (route.chain.own_mark_breaks_loop.body s i item edge (lo, hi)) out 0#usize
    s.items.val.length 1 (MarkBrokenAt s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.chain.own_mark_breaks_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    exact mark_break_between_spec s w i item hit hmark edge hedge g lo hi hstand hlo j other
      hother o (ho hlt)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, _, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem route_broken_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.chain.route_broken s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => (∃ i j, BrokenAt s i j v) ∨ (∃ i, Hanging s i v) ∨
          (∃ i j, MarkBrokenAt s i j v)) ⦄ := by
  unfold route.chain.route_broken route.chain.route_broken_loop
  refine WP.spec_mono (scan_spec (route.chain.route_broken_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun i v => (∃ j, BrokenAt s i j v) ∨ Hanging s i v ∨ (∃ j, MarkBrokenAt s i j v))
    (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.chain.route_broken_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    have one : 1 ≤ s.items.val.length := by omega
    have none : (edgeOf s it = none ∨ (it.role ≠ .Segment ∧ it.role ≠ .Mark)) →
        (ok o : Result (alloc.vec.Vec scene.Finding)) ⦃ r => Appends o.val r.val
          s.items.val.length (fun v => (∃ j, BrokenAt s i.val j v) ∨ Hanging s i.val v ∨
            (∃ j, MarkBrokenAt s i.val j v)) ⦄ := by
      intro h
      refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
      rcases hv with ⟨_, x, e, _, hx, _, hr, he, _⟩ | ⟨x, e, hx, hr, he, _⟩ |
          ⟨_, x, e, _, _, _, hx, _, hr, he, _⟩ <;>
        cases hit.symm.trans hx <;> rcases h with h | h
      · rw [h] at he; cases he
      · exact h.1 hr
      · rw [h] at he; cases he
      · exact h.2 hr
      · rw [h] at he; cases he
      · exact h.2 hr
    obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
    simp only [he, Std.bind_ok]
    cases e with
    | none => exact none (Or.inl he'.symm)
    | some edge =>
      dsimp only
      have g : GoodEdge s edge := good_edge s w it edge he'.symm
      have run : edge.first.val + edge.count.val ≤ s.items.val.length := g.inItems
      cases hrole : it.role <;> dsimp only
      case Box => exact none (Or.inr (by simp [hrole]))
      case Label => exact none (Or.inr (by simp [hrole]))
      case Curve => exact none (Or.inr (by simp [hrole]))
      case Segment =>
        refine WP.spec_mono (breaks_of_spec s w hs i it hit hrole edge he'.symm o (ho hlt))
          (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
        rcases hv with h | ⟨x, _, hx, hm, _⟩ | ⟨_, x, _, _, _, _, hx, _, hm, _⟩
        · exact h
        · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
        · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
      case Mark =>
        obtain ⟨o2, ho2, ho2'⟩ := returns (stands_on_spec s i it edge g)
        simp only [ho2, Std.bind_ok]
        cases o2 with
        | none =>
          refine WP.spec_mono (loose_mark_spec s i it hit hrole edge he'.symm run o
            (by have := ho hlt; omega)) (fun r hr => hr.weaken one (fun v hv => ?_))
          rcases hv with ⟨_, x, _, _, hx, _, hm, _⟩ | h | ⟨_, x, e', _, lo', hi', hx, _, _, he2, _, hst, _⟩
          · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
          · exact h
          · cases hit.symm.trans hx
            cases he'.symm.symm.trans he2
            obtain ⟨_, _, eq, _⟩ := (ho2' lo' hi').mp hst; cases eq
        | some p =>
          obtain ⟨lo, hi⟩ := p
          dsimp only
          have hst : StandsOn s i.val it edge lo.val hi.val :=
            (ho2' lo.val hi.val).mpr ⟨lo, hi, rfl, rfl, rfl⟩
          have hlo : lo.val + 1 ≤ Usize.max := by
            rcases hst with ⟨hs', _⟩ | ⟨_, tl, _⟩
            · rw [hrole] at hs'; cases hs'
            · have : lo.val < edge.first.val + edge.count.val := tl.2.1
              omega
          refine WP.spec_mono (own_mark_breaks_spec s w i it hit hrole edge he'.symm g lo hi hst hlo
            o (ho hlt)) (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
          rcases hv with ⟨_, x, _, _, hx, _, hm, _⟩ | ⟨x, e', hx, _, he2, _, hfree⟩ | h
          · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
          · cases hit.symm.trans hx
            cases he'.symm.symm.trans he2
            rcases hst with ⟨hs', _⟩ | ⟨_, tl, _⟩
            · rw [hrole] at hs'; cases hs'
            · obtain ⟨seg, hseg, hmeet⟩ := tl.2.2
              exact absurd hmeet (hfree lo.val seg tl.1 tl.2.1 hseg)
          · exact h
  · intro r hr
    refine hr.weaken (by simp) (fun v hv => ?_)
    rcases hv with ⟨i, j, h⟩ | ⟨i, h⟩ | ⟨i, j, h⟩
    · have h' := h
      obtain ⟨_, _, _, hi, _⟩ := h'
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, Or.inl ⟨j, h⟩⟩
    · have h' := h
      obtain ⟨_, _, hi, _⟩ := h'
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, Or.inr (Or.inl h)⟩
    · have h' := h
      obtain ⟨_, _, _, _, _, hi, _⟩ := h'
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, Or.inr (Or.inr ⟨j, h⟩)⟩

/-! ## All of them -/

theorem check_routes_spec (a : scene.Admitted) (w : WellFormed a.scene)
    (hs : ParentsEarlier a.scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 5 * (a.scene.items.val.length * a.scene.items.val.length)
      ≤ Usize.max) :
    route.check_routes a out ⦃ r =>
      Appends out.val r.val (5 * (a.scene.items.val.length * a.scene.items.val.length))
        (ViolatesRoute a.scene) ⦄ := by
  unfold route.check_routes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (edge_through_box_spec a.scene w hs out (by omega))
  intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (edge_overlap_spec a.scene w o1 (by omega))
  intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (edge_over_label_spec a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_mono (route_broken_spec a.scene w hs o3 (by omega))
  intro r a4
  refine (((a1.trans a2).trans a3).trans a4).weaken (by omega) (fun v h => ?_)
  rcases h with h | h | h | h | h | h
  · exact Or.inl (Or.inl (Or.inl h))
  · exact Or.inl (Or.inl (Or.inr h))
  · exact Or.inl (Or.inr h)
  · exact Or.inr (Or.inl h)
  · exact Or.inr (Or.inr (Or.inl h))
  · exact Or.inr (Or.inr (Or.inr h))

end Tympan.Kernel
