import Proofs.Sound

/-!
# What a finding claims (T1c, the statements)

`Faithful s f` is everything that the finding `f` asserts about the scene `s`: that the fault it
names is there, that no exception covers it, and what its `dx` and `dy` are. Nothing here
mentions the checker's code: the faults are the predicates the soundness theorems use, and the
amounts are arithmetic on the rectangles of the scene. That `check` returns only faithful
findings (`check_exact`) is proved family by family.

Amounts are in sub-units.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-! ## The amounts -/

/-- The distance between the nearer sides across: zero when they touch, negative when one
reaches past the other's side. -/
def apartX (a b : geom.Rect) : Int := max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val)

def apartY (a b : geom.Rect) : Int := max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val)

/-- How much too near: the least that one of the two must move along an axis, in the better
direction, to have `least` between them on that axis. Capped at the largest `i32`, which only an
absurd clearance reaches. -/
def Shortfall (least : Int) (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.dx.val = clamp (least - apartX a b) ∧ f.dy.val = clamp (least - apartY a b)

/-- How far `inner` reaches beyond `outer`: on each axis the farther of its two sides, not their
sum. Zero on an axis where it does not stick out. -/
def Protrusion (outer inner : geom.Rect) (f : scene.Finding) : Prop :=
  f.dx.val = max 0 (max (outer.x0.val - inner.x0.val) (inner.x1.val - outer.x1.val)) ∧
  f.dy.val = max 0 (max (outer.y0.val - inner.y0.val) (inner.y1.val - outer.y1.val))

/-- The width and height of the area the two share. -/
def Shared (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.dx.val = min a.x1.val b.x1.val - max a.x0.val b.x0.val ∧
  f.dy.val = min a.y1.val b.y1.val - max a.y0.val b.y0.val

/-- The sides of a box's border that run the way a segment does, in the order they are tried. -/
def sidesAlong (segment outer inner : geom.Rect) : List geom.Rect :=
  (if segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val then
    [topOf outer inner, bottomOf outer inner] else []) ++
  (if segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val then
    [leftOf outer inner, rightOf outer inner] else [])

/-- The first of those sides that the segment is too near. -/
def FirstSide (segment outer inner side : geom.Rect) : Prop :=
  ∃ before after, sidesAlong segment outer inner = before ++ side :: after ∧
    (∀ earlier ∈ before, ¬Nearer 1024 segment earlier) ∧ Nearer 1024 segment side

/-! ## The claims, rule by rule -/

/-- G001 for a box, label, segment or mark. -/
def ClaimsOutsideCanvas (s : scene.Scene) (f : scene.Finding) : Prop :=
  OutCanvas s f.a.val (subjectOf f) ∧
  ∀ it, s.items.val[f.a.val]? = some it → Protrusion s.canvas (roomOf it) f

/-- G002 for a box or label. -/
def ClaimsOutsideParent (s : scene.Scene) (f : scene.Finding) : Prop :=
  OutParent s f.a.val (subjectOf f) ∧
  ∀ it (p : Usize) parent, s.items.val[f.a.val]? = some it → it.parent = some p →
    s.items.val[p.val]? = some parent → Protrusion parent.slot (roomOf it) f

/-- G003. -/
def ClaimsBoxOverlap (s : scene.Scene) (f : scene.Finding) : Prop :=
  ∃ j : Usize, f.b = some j ∧ Overlap s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      Shortfall s.clearance.val it.rect other.rect f

/-- G004. -/
def ClaimsLabelOverflow (s : scene.Scene) (f : scene.Finding) : Prop :=
  Overflow s f.a.val (subjectOf f) ∧
  ∀ it, s.items.val[f.a.val]? = some it → Protrusion it.slot it.rect f

/-- G005. -/
def ClaimsLabelCollision (s : scene.Scene) (f : scene.Finding) : Prop :=
  ∃ j : Usize, f.b = some j ∧ Collide s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      Shared (roomOf it) (roomOf other) f

/-- G006. A box that holds neither end of the edge: the amounts are against the box, and what
joins it may touch it. A box that holds an end: the amounts are against the first side of its
border that the segment runs along. -/
def ClaimsThroughBox (s : scene.Scene) (f : scene.Finding) : Prop :=
  ∃ j : Usize, f.b = some j ∧ ThroughBox s f.a.val j.val (subjectOf f) ∧
    ∀ it edge other, s.items.val[f.a.val]? = some it → edgeOf s it = some edge →
      s.items.val[j.val]? = some other →
      (¬HoldsEnd s j.val edge → JoinedTo f.a.val it.role edge j.val →
        Shortfall 0 it.rect other.rect f) ∧
      (¬HoldsEnd s j.val edge → ¬JoinedTo f.a.val it.role edge j.val →
        Shortfall 1024 it.rect other.rect f) ∧
      (HoldsEnd s j.val edge →
        ∃ side, FirstSide it.rect other.rect other.slot side ∧ Shortfall 1024 it.rect side f)

/-- G007. -/
def ClaimsEdgeOverlap (s : scene.Scene) (f : scene.Finding) : Prop :=
  ∃ j : Usize, f.b = some j ∧ Overlapping s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      Shortfall 1024 it.rect other.rect f

/-- G008. -/
def ClaimsOverLabel (s : scene.Scene) (f : scene.Finding) : Prop :=
  ∃ j : Usize, f.b = some j ∧ OverLabel s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      Shortfall 1024 it.rect (roomOf other) f

/-- G009. Only a route that meets itself (or a mark overlapping its own route) has non-zero
amounts: what the two rectangles share, or zero when they only touch. -/
def ClaimsRouteBroken (s : scene.Scene) (f : scene.Finding) : Prop :=
  (∃ j : Usize, f.b = some j ∧ BrokenAt s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      (other.role = .Segment ∧ f.a.val + 1 < j.val → Shared it.rect other.rect f) ∧
      (¬(other.role = .Segment ∧ f.a.val + 1 < j.val) → NoAmount f)) ∨
  (f.b = none ∧ Hanging s f.a.val (subjectOf f) ∧ NoAmount f) ∨
  (∃ j : Usize, f.b = some j ∧ MarkBrokenAt s f.a.val j.val (subjectOf f) ∧
    ∀ it other, s.items.val[f.a.val]? = some it → s.items.val[j.val]? = some other →
      (Meet it.rect other.rect → Shared it.rect other.rect f) ∧
      (¬Meet it.rect other.rect → NoAmount f))

/-- G001 for a chart's line: `a` is the group. -/
def ClaimsStrokeOutsideCanvas (s : scene.Scene) (f : scene.Finding) : Prop :=
  StrokeOut s (subjectOf f) ∧ NoAmount f

/-- G002 for a chart's line: `a` is the group, `b` the box it belongs to. -/
def ClaimsStrokeOutsideParent (s : scene.Scene) (f : scene.Finding) : Prop :=
  StrokeLoose s (subjectOf f) ∧ NoAmount f

/-- G013: `a` is the label, `b` the group. -/
def ClaimsLabelOnStroke (s : scene.Scene) (f : scene.Finding) : Prop :=
  OnLabel s f.a.val (subjectOf f) ∧ NoAmount f

/-- G006 for a stroke: `a` is the box, `b` the group. -/
def ClaimsStrokeThroughBox (s : scene.Scene) (f : scene.Finding) : Prop :=
  OnBox s f.a.val (subjectOf f) ∧ NoAmount f

/-- G009 for an arrow stroke group: `a` is the group. -/
def ClaimsStrokeBroken (s : scene.Scene) (f : scene.Finding) : Prop :=
  (∃ k, ArrowBroken s k (subjectOf f)) ∧ NoAmount f

/-- G006, G007 or G008 for a curve: `a` is the curve's item, `b` the item it is on. -/
def ClaimsCurveOnItem (s : scene.Scene) (f : scene.Finding) : Prop :=
  CurveOnItem s f.rule (subjectOf f) ∧ NoAmount f

/-- G007 for two curves: `a` is the item of the earlier one, `b` that of the later. -/
def ClaimsCurvesMeet (s : scene.Scene) (f : scene.Finding) : Prop :=
  CurvePair s (subjectOf f) ∧ NoAmount f

/-- G009 for a route at a shaped box: `a` is the segment, `b` the box. -/
def ClaimsRouteOffOutline (s : scene.Scene) (f : scene.Finding) : Prop :=
  RouteOff s (subjectOf f) ∧ NoAmount f

/-- G009 for a curve: `a` is its item. -/
def ClaimsCurveBroken (s : scene.Scene) (f : scene.Finding) : Prop :=
  CurveOpen s (subjectOf f) ∧ NoAmount f

/-- G002 for a shaped box: `a` is the box. -/
def ClaimsShapeOverflow (s : scene.Scene) (f : scene.Finding) : Prop :=
  ShapeFull s (subjectOf f) ∧ NoAmount f

/-! ## Exceptions -/

/-- An exception names a fault: its rule and its indexes, a pair in either order. -/
def AllowNames (al : scene.Allow) (v : Subject) : Prop :=
  al.rule = v.1 ∧
    ((al.a.val = v.2.1 ∧ al.b.map (·.val) = v.2.2) ∨
      (EitherOrder v.1 ∧ al.b.map (·.val) = some v.2.1 ∧ v.2.2 = some al.a.val))

/-- A001: exception number `a` is there, and the drawing has no fault that it names. -/
def ClaimsUnusedAllow (s : scene.Scene) (f : scene.Finding) : Prop :=
  f.b = none ∧ NoAmount f ∧
  ∃ al, s.allows.val[f.a.val]? = some al ∧ ∀ v, Violates s v → ¬AllowNames al v

/-! ## The whole -/

/-- Everything that a finding asserts. A fault is reported only if no exception covers it. -/
def Faithful (s : scene.Scene) (f : scene.Finding) : Prop :=
  let unexcused := ¬Excused s f.rule f.a.val (f.b.map (·.val))
  match f.rule with
  | .OutsideCanvas => unexcused ∧ ClaimsOutsideCanvas s f
  | .OutsideParent => unexcused ∧ ClaimsOutsideParent s f
  | .BoxOverlap => unexcused ∧ ClaimsBoxOverlap s f
  | .LabelOverflow => unexcused ∧ ClaimsLabelOverflow s f
  | .LabelCollision => unexcused ∧ ClaimsLabelCollision s f
  | .EdgeThroughBox => unexcused ∧ ClaimsThroughBox s f
  | .EdgeOverlap => unexcused ∧ ClaimsEdgeOverlap s f
  | .EdgeOverLabel => unexcused ∧ ClaimsOverLabel s f
  | .RouteBroken => unexcused ∧ ClaimsRouteBroken s f
  | .StrokeOutsideCanvas => unexcused ∧ ClaimsStrokeOutsideCanvas s f
  | .StrokeOutsideParent => unexcused ∧ ClaimsStrokeOutsideParent s f
  | .LabelOnStroke => unexcused ∧ ClaimsLabelOnStroke s f
  | .StrokeThroughBox => unexcused ∧ ClaimsStrokeThroughBox s f
  | .StrokeBroken => unexcused ∧ ClaimsStrokeBroken s f
  | .CurveThroughBox | .CurveOverRoute | .CurveOverLabel => unexcused ∧ ClaimsCurveOnItem s f
  | .CurvesMeet => unexcused ∧ ClaimsCurvesMeet s f
  | .RouteOffOutline => unexcused ∧ ClaimsRouteOffOutline s f
  | .CurveBroken => unexcused ∧ ClaimsCurveBroken s f
  | .ShapeOverflow => unexcused ∧ ClaimsShapeOverflow s f
  | .UnusedAllow => ClaimsUnusedAllow s f

/-- **T1c, to be proved.** Every finding of `check` is faithful, and no fault is reported
twice. -/
def CheckExact : Prop :=
  ∀ (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding),
    scene.admit s = ok (.Ok a) → check.check a = ok v →
    (∀ f ∈ v.val, Faithful s f) ∧ (v.val.map subjectOf).Nodup

end Tympan.Kernel
