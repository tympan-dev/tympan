import Proofs.Sound

/-!
# What a clean report says of the curves (T1, T2, T3)

`check_sound` says that a scene without findings has no violation that is not excused. The
violations about curves are put as the kernel asks them, piece by piece. The theorems here say
what that means for the ink: for every rational point of a curve, its arrowheads included.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- `(x, y)` is a point of the closed rectangle. -/
def OnRect (r : geom.Rect) (x y : ℚ) : Prop :=
  (r.x0.val : ℚ) ≤ x ∧ x ≤ r.x1.val ∧ (r.y0.val : ℚ) ≤ y ∧ y ≤ r.y1.val

/-- `(x, y)` is a point of the curve's ink: of one of its pieces, or of one of its heads. -/
def CurveInk (s : scene.Scene) (line : scene.Curve) (x y : ℚ) : Prop :=
  (∃ (n : Nat) (piece : curve.CurvePiece), line.first.val ≤ n ∧
    n < line.first.val + line.count.val ∧ s.curved.pieces.val[n]? = some piece ∧
    BezierSweeps piece x y) ∨
  (∃ head, (line.head = some head ∨ line.tail = some head) ∧ OnRect head.ink x y)

/-- A question about ink that is answered no means that no point is near. -/
theorem piece_clear {piece : curve.CurvePiece} {target : geom.Rect} {gap : I32}
    (hp : PieceAdmissible piece) (ht : InRange target) (area : HasArea target)
    (g0 : 0 ≤ gap.val) (g1 : gap.val ≤ limit)
    (h : ¬curve.curve_meets_rect_gap piece target gap = ok true) :
    ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap target gap.val x y := by
  obtain ⟨m, hm, sound⟩ := returns (curve_meets_rect_gap_sound piece target gap hp ht g0 g1)
  cases m
  · exact sound rfl area.1 area.2
  · exact absurd hm h

theorem rect_clear {r target : geom.Rect} {gap : Int} (area : HasArea target)
    (h : ¬RectsNear r target gap) :
    ∀ x y : ℚ, OnRect r x y → ¬NearbyGap target gap x y := by
  rintro x y ⟨a1, a2, a3, a4⟩ ⟨b1, b2, b3, b4⟩
  apply h
  refine ⟨area, ?_⟩
  have c1 : (target.x0.val : ℚ) - gap < r.x1.val := lt_of_lt_of_le b1 a2
  have c2 : (r.x0.val : ℚ) < target.x1.val + gap := lt_of_le_of_lt a1 b2
  have c3 : (target.y0.val : ℚ) - gap < r.y1.val := lt_of_lt_of_le b3 a4
  have c4 : (r.y0.val : ℚ) < target.y1.val + gap := lt_of_le_of_lt a3 b4
  have d1 : target.x0.val - gap < r.x1.val := by exact_mod_cast c1
  have d2 : r.x0.val < target.x1.val + gap := by exact_mod_cast c2
  have d3 : target.y0.val - gap < r.y1.val := by exact_mod_cast c3
  have d4 : r.y0.val < target.y1.val + gap := by exact_mod_cast c4
  unfold Close
  constructor <;> omega

/-- A curve whose ink is not near a rectangle has no point near it. -/
theorem ink_clear {s : scene.Scene} (w : WellFormed s) {line : scene.Curve} {target : geom.Rect}
    {gap : I32} (ht : InRange target) (area : HasArea target) (g0 : 0 ≤ gap.val)
    (g1 : gap.val ≤ limit) (h : ¬InkNear s line target gap) :
    ∀ x y : ℚ, CurveInk s line x y → ¬NearbyGap target gap.val x y := by
  rintro x y (⟨n, piece, h1, h2, hn, swept⟩ | ⟨head, own, on⟩)
  · refine piece_clear (w.curved.pieces n piece hn) ht area g0 g1 (fun near => ?_) x y swept
    exact h (Or.inr (Or.inr ⟨n, h1, h2, piece, hn, near⟩))
  · refine rect_clear area (fun near => ?_) x y on
    rcases own with e | e
    · exact h (Or.inl ⟨head, e, near⟩)
    · exact h (Or.inr (Or.inl ⟨head, e, near⟩))

/-- Every item of a curve has its curve, so nothing of role `Curve` is passed over. -/
theorem curve_of_item {s : scene.Scene} (w : WellFormed s) (i : Nat) (it : scene.Item)
    (hi : s.items.val[i]? = some it) (role : it.role = .Curve) :
    ∃ (k : Nat) (line : scene.Curve), s.curved.curves.val[k]? = some line ∧ line.item.val = i := by
  let marked : Finset Nat := (Finset.range s.items.val.length).filter
    (fun n => (s.items.val[n]?).any isCurveItem = true)
  let owned : Finset Nat := (s.curved.curves.val.map (fun line => line.item.val)).toFinset
  have sub : owned ⊆ marked := by
    intro n hn
    obtain ⟨line, hm, rfl⟩ := List.mem_map.mp (List.mem_toFinset.mp hn)
    obtain ⟨k, hk⟩ := List.mem_iff_getElem?.mp hm
    obtain ⟨x, hx, r, _⟩ := (w.curved.curves k line hk).item
    exact Finset.mem_filter.mpr ⟨Finset.mem_range.mpr (List.getElem?_eq_some_iff.mp hx).1,
      by simp [hx, isCurveItem, r]⟩
  have nodup : (s.curved.curves.val.map (fun line => line.item.val)).Nodup := by
    refine List.nodup_iff_getElem?_ne_getElem?.mpr (fun a b hab hb e => ?_)
    rw [List.length_map] at hb
    have ha : a < s.curved.curves.val.length := by omega
    rw [List.getElem?_map, List.getElem?_map, List.getElem?_eq_getElem ha,
      List.getElem?_eq_getElem hb] at e
    have := curve_items_rise w a b _ _ hab (List.getElem?_eq_getElem ha)
      (List.getElem?_eq_getElem hb)
    simp at e; omega
  have owned_card : owned.card = s.curved.curves.val.length := by
    rw [List.toFinset_card_of_nodup nodup, List.length_map]
  have count : ∀ l : List scene.Item, ((Finset.range l.length).filter
      (fun n => (l[n]?).any isCurveItem = true)).card = l.countP isCurveItem := by
    intro l
    induction l using List.reverseRecOn with
    | nil => simp
    | append_singleton l x ih =>
      have same : (Finset.range l.length).filter
          (fun n => ((l ++ [x])[n]?).any isCurveItem = true) =
          (Finset.range l.length).filter (fun n => (l[n]?).any isCurveItem = true) := by
        refine Finset.filter_congr (fun n hn => ?_)
        rw [List.getElem?_append_left (Finset.mem_range.mp hn)]
      rw [List.length_append, List.length_singleton, Finset.range_add_one, Finset.filter_insert,
        same, List.countP_append]
      by_cases t : isCurveItem x = true
      · rw [ite_eq_left (by simp [t]), Finset.card_insert_of_notMem (by simp), ih]
        simp [t]
      · rw [ite_eq_right (by simp [t]), ih]
        simp [t]
  have all : owned = marked := Finset.eq_of_subset_of_card_le sub (by
    rw [owned_card, ← w.curved.curveItems]; exact le_of_eq (count s.items.val))
  have : i ∈ marked := Finset.mem_filter.mpr
    ⟨Finset.mem_range.mpr (List.getElem?_eq_some_iff.mp hi).1, by simp [hi, isCurveItem, role]⟩
  rw [← all] at this
  obtain ⟨line, hm, e⟩ := List.mem_map.mp (List.mem_toFinset.mp this)
  obtain ⟨k, hk⟩ := List.mem_iff_getElem?.mp hm
  exact ⟨k, line, hk, e⟩

/-- `pieces_meet` said no: no two points of the two pieces are within a unit on both axes. -/
theorem pieces_clear {a b : curve.CurvePiece} (ha : PieceAdmissible a) (hb : PieceAdmissible b)
    (h : ¬PiecesNear a b) : ∀ x1 y1 x2 y2 : ℚ, BezierSweeps a x1 y1 → BezierSweeps b x2 y2 →
      ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap) := by
  obtain ⟨m, hm, sound⟩ := returns (pieces_meet_sound a b ha hb)
  cases m
  · exact sound rfl
  · exact absurd hm h

/-- `transverse_crossing` said yes: the pieces stand at 30 degrees or more to one another all
along. -/
theorem crosses_steep {a b : curve.CurvePiece} (ha : PieceAdmissible a) (hb : PieceAdmissible b)
    (h : Crosses a b) : SteepAllAlong a b := by
  obtain ⟨m, hm, sound⟩ := returns (transverse_crossing_sound a b ha hb)
  exact sound (by simpa using hm.symm.trans h)

theorem axis_admissible {r : geom.Rect} (h : InRange r) : PieceAdmissible (axisOf r) := by
  obtain ⟨a, b, c, d⟩ := h
  unfold axisOf PieceAdmissible PointInRange InRange
  dsimp only
  refine ⟨⟨a, b, a, b⟩, ?_, by simp, by simp, trivial⟩
  split
  · exact ⟨c, b, c, b⟩
  · exact ⟨a, d, a, d⟩

/-- Every point of the piece's ink is within four clearances of `p` on both axes. -/
def AllNear (s : scene.Scene) (piece : curve.CurvePiece) (p : geom.Point) : Prop :=
  ∀ x y : ℚ, BezierSweeps piece x y →
    |x - p.x.val| ≤ 4 * s.clearance.val ∧ |y - p.y.val| ≤ 4 * s.clearance.val

/-- `p` is where the curve starts or ends: the tip of its arrowhead there, if it has one. -/
def IsContact (s : scene.Scene) (line : scene.Curve) (p : geom.Point) : Prop :=
  p = startOf s line ∨ p = endOf s line

theorem joins_near {s : scene.Scene} (w : WellFormed s) {line : scene.Curve}
    {piece : curve.CurvePiece} {target : geom.Rect} (hp : PieceAdmissible piece)
    (h : JoinsThere s line piece target) :
    ∃ p, IsContact s line p ∧ PointOn target p ∧ AllNear s piece p := by
  rcases h with ⟨on, near⟩ | ⟨on, near⟩
  · exact ⟨_, Or.inl rfl, on, at_contact_near hp w.clearance near⟩
  · exact ⟨_, Or.inr rfl, on, at_contact_near hp w.clearance near⟩

theorem share_near {s : scene.Scene} (w : WellFormed s) {line other : scene.Curve}
    {a b : curve.CurvePiece} (ha : PieceAdmissible a) (hb : PieceAdmissible b)
    (h : SharePort s line a other b) :
    ∃ p, IsContact s line p ∧ IsContact s other p ∧ AllNear s a p ∧ AllNear s b p := by
  have both : ∀ {p}, BothAt s a b p → AllNear s a p ∧ AllNear s b p := fun t =>
    ⟨at_contact_near ha w.clearance t.1, at_contact_near hb w.clearance t.2⟩
  rcases h with ⟨e, _, t⟩ | ⟨_, e, t⟩ | ⟨_, _, ⟨e, _, t⟩ | ⟨_, e, t⟩⟩
  · exact ⟨_, Or.inl rfl, Or.inl e, both t⟩
  · exact ⟨_, Or.inr rfl, Or.inr e, both t⟩
  · exact ⟨_, Or.inl rfl, Or.inr e, both t⟩
  · exact ⟨_, Or.inr rfl, Or.inl e, both t⟩

/-- What a curve does at a box: it starts at a point of one port, and its whole last or first
piece stays on the outer side of that port, or on the inner side when `inward`. -/
def LeavesFrom (port : shape.PortSpan) (inward : Bool) (arrival : curves.ends.Arrival) : Prop :=
  let p := if inward then turnedPort port else port
  OnPort arrival.contact p ∧ ∀ t : ℚ, 0 < t → t ≤ 1 →
    (0 : ℚ) < (p.nx.val : ℚ) * (CurveGeom.cubicBez arrival.contact.x.val arrival.next.x.val
        arrival.after.x.val arrival.far.x.val t - arrival.contact.x.val) +
      (p.ny.val : ℚ) * (CurveGeom.cubicBez arrival.contact.y.val arrival.next.y.val
        arrival.after.y.val arrival.far.y.val t - arrival.contact.y.val)

/-- The points of an arrival are admitted. -/
structure ArrivalIn (arrival : curves.ends.Arrival) : Prop where
  contact : PointInRange arrival.contact
  next : PointInRange arrival.next
  after : PointInRange arrival.after
  far : PointInRange arrival.far

theorem turned_admissible {port : shape.PortSpan} (h : PortAdmissible port) :
    PortAdmissible (turnedPort port) := by
  obtain ⟨a, b, c, d, e, f⟩ := h
  have hx := saturating_sub_val 0#i32 port.nx
  have hy := saturating_sub_val 0#i32 port.ny
  unfold clamp at hx hy
  simp only [turnedPort, PortAdmissible]
  have zero : (0#i32).val = 0 := by simp
  refine ⟨a, b, ?_, ?_, ?_, ?_⟩ <;> omega

theorem leaves_from {port : shape.PortSpan} {inward : Bool} {arrival : curves.ends.Arrival}
    (hp : PortAdmissible port) (ha : ArrivalIn arrival) (h : LeavesPort port inward arrival) :
    LeavesFrom port inward arrival := by
  unfold LeavesFrom
  have hp' : PortAdmissible (if inward then turnedPort port else port) := by
    cases inward
    · exact hp
    · exact turned_admissible hp
  obtain ⟨b, hb, sound⟩ := returns (port_departure_ok_sound arrival.contact arrival.next
    arrival.after arrival.far _ ha.contact ha.next ha.after ha.far hp')
  have := h.2
  rw [hb] at this
  exact sound (by simpa using this)

theorem controls_inRange {piece : curve.CurvePiece} (h : PieceAdmissible piece) :
    PointInRange (controlsOf piece).1 ∧ PointInRange (controlsOf piece).2 := by
  obtain ⟨h0, h3, _, _, inner⟩ := h
  unfold controlsOf
  cases hk : piece.kind with
  | Line => exact ⟨h0, h3⟩
  | Quad c => rw [hk] at inner; exact ⟨inner, inner⟩
  | Cubic c1 c2 => rw [hk] at inner; exact inner

theorem sides_admissible {r : geom.Rect} (h : InRange r) :
    ∀ side ∈ sidesOf r, PortAdmissible side := by
  obtain ⟨a, b, c, d⟩ := h
  intro side hs
  simp only [sidesOf, List.mem_cons, List.not_mem_nil, or_false] at hs
  rcases hs with rfl | rfl | rfl | rfl <;>
    simp [PortAdmissible, PointInRange, InRange, a, b, c, d]

/-- Where a curve joins box `e`: a port of its outline that lies on what is drawn, or, for a box
without an outline of its own, a side of its rectangle. -/
def JoinsBox (s : scene.Scene) (e other : Nat) (box : scene.Item) (arrival : curves.ends.Arrival) :
    Prop :=
  ∃ inward : Bool, (inward = true ↔ Anc s e other) ∧
    ((∃ outline port, IsShapeOf s e outline ∧ port ∈ s.curved.ports.val ∧
        OnOutline s outline port ∧ LeavesFrom port inward arrival) ∨
      ((∀ outline : scene.Shape, outline ∈ s.curved.shapes.val → outline.item.val ≠ e) ∧
        ∃ side ∈ sidesOf box.rect, LeavesFrom side inward arrival))

theorem joins_box {s : scene.Scene} (w : WellFormed s) {e other : Nat} {box : scene.Item}
    {arrival : curves.ends.Arrival} (hb : s.items.val[e]? = some box) (role : box.role = .Box)
    (ha : ArrivalIn arrival) (h : Reaches s e other arrival) : JoinsBox s e other box arrival := by
  obtain ⟨it, hi, h⟩ := h
  cases hb.symm.trans hi
  rw [role] at h
  obtain ⟨inward, side, departs⟩ := h
  refine ⟨inward, side, ?_⟩
  rcases departs with ⟨outline, is, k, _, _, port, hk, on, leaves⟩ | ⟨no, port, hm, leaves⟩
  · exact Or.inl ⟨outline, port, is, List.mem_iff_getElem?.mpr ⟨k, hk⟩, on,
      leaves_from (w.curved.ports k port hk) ha leaves⟩
  · exact Or.inr ⟨no, port, hm,
      leaves_from (sides_admissible (w.items e box hb).rectInRange port hm) ha leaves⟩

section

variable (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding)
  (ha : scene.admit s = ok (.Ok a)) (hc : check.check a = ok v) (hv : v.val = [])
include ha hc hv

/-- G001: every point of a curve's ink, its heads included, is in the canvas. -/
theorem check_sound_curves_canvas (k : Nat) (line : scene.Curve)
    (hk : s.curved.curves.val[k]? = some line) :
    (∀ x y : ℚ, CurveInk s line x y → OnRect s.canvas x y) ∨
    Excused s .OutsideCanvas line.item.val none := by
  have w := (admitted s a ha).2
  obtain ⟨it, hi, _, head, tail, held⟩ := (w.curved.curves k line hk).item
  refine (check_sound_canvas s a v ha hc hv line.item.val it hi).imp_left ?_
  rintro ⟨⟨c1, c2, c3, c4⟩, _⟩
  -- what the item's rectangle holds, the canvas holds
  have widen : ∀ x y : ℚ, OnRect it.rect x y → OnRect s.canvas x y := by
    rintro x y ⟨h1, h2, h3, h4⟩
    have q1 : (s.canvas.x0.val : ℚ) ≤ it.rect.x0.val := by exact_mod_cast c1
    have q2 : (s.canvas.y0.val : ℚ) ≤ it.rect.y0.val := by exact_mod_cast c2
    have q3 : (it.rect.x1.val : ℚ) ≤ s.canvas.x1.val := by exact_mod_cast c3
    have q4 : (it.rect.y1.val : ℚ) ≤ s.canvas.y1.val := by exact_mod_cast c4
    exact ⟨le_trans q1 h1, le_trans h2 q3, le_trans q2 h3, le_trans h4 q4⟩
  rintro x y (⟨n, piece, h1, h2, hn, swept⟩ | ⟨h, own, h1, h2, h3, h4⟩)
  · obtain ⟨b, hb, sound⟩ := returns (curve_in_rect_sound piece it.rect
      (w.curved.pieces n piece hn))
    have : b = true := by simpa using hb.symm.trans (held n piece h1 h2 hn)
    obtain ⟨p1, p2, p3, p4⟩ := sound this x y swept
    exact widen x y ⟨p1, p2, p3, p4⟩
  · have inside : Within it.rect h.ink := by
      rcases own with e | e
      · exact (head h e).2.2.1
      · exact (tail h e).2.2.1
    obtain ⟨w1, w2, w3, w4⟩ := inside
    have q1 : (it.rect.x0.val : ℚ) ≤ h.ink.x0.val := by exact_mod_cast w1
    have q2 : (it.rect.y0.val : ℚ) ≤ h.ink.y0.val := by exact_mod_cast w2
    have q3 : (h.ink.x1.val : ℚ) ≤ it.rect.x1.val := by exact_mod_cast w3
    have q4 : (h.ink.y1.val : ℚ) ≤ it.rect.y1.val := by exact_mod_cast w4
    exact widen x y ⟨le_trans q1 h1, le_trans h2 q3, le_trans q2 h3, le_trans h4 q4⟩

/-- G006: no point of a curve's ink, its heads included, is within a unit of a box that neither
is nor holds an end of the curve. -/
theorem check_sound_curves_box (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some box)
    (role : box.role = .Box) (area : HasArea box.rect) (nf : ¬Around s j line.«from».val)
    (nt : ¬Around s j line.to.val) :
    (∀ x y : ℚ, CurveInk s line x y → ¬NearbyGap box.rect 1024 x y) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have w := (admitted s a ha).2
  have g := ink_gap_val
  by_cases h : InkNear s line box.rect INK_GAP
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _
      (Or.inl ⟨k, line, j, box, hk, hj, Or.inl ⟨role, nf, nt, h⟩, rfl⟩))
  · have := ink_clear w (w.items j box hj).rectInRange area (by omega) (by unfold limit; omega) h
    rw [g] at this
    exact Or.inl this

/-- G008: no point of a curve's ink is within a unit of the room of a label, nor in the room of
a label that the curve points at or that stands in a box it leaves outward. -/
theorem check_sound_curves_label (k j : Nat) (line : scene.Curve) (label : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some label)
    (role : label.role = .Label) (area : HasArea (roomOf label)) :
    (∀ x y : ℚ, CurveInk s line x y → ¬NearbyGap (roomOf label) 0 x y) ∧
      (¬(OwnWords s line.«from».val line.to.val j ∨ OwnWords s line.to.val line.«from».val j) →
        ∀ x y : ℚ, CurveInk s line x y → ¬NearbyGap (roomOf label) 1024 x y) ∨
    Excused s .CurveOverLabel line.item.val (some j) := by
  have w := (admitted s a ha).2
  have ok := w.items j label hj
  have g := ink_gap_val
  have wide := roomOf_inRange ok.rectInRange ok.slotInRange
  by_cases own : OwnWords s line.«from».val line.to.val j ∨ OwnWords s line.to.val line.«from».val j
  · by_cases h : InkNear s line (roomOf label) 0#i32
    · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inl
        ⟨k, line, j, label, hk, hj, ⟨role, 0#i32, ⟨fun _ => rfl, fun n => absurd own n⟩, h⟩, rfl⟩))))
    · have := ink_clear w wide area (by simp) (by simp [limit]) h
      exact Or.inl ⟨by simpa using this, fun n => absurd own n⟩
  · by_cases h : InkNear s line (roomOf label) INK_GAP
    · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inl
        ⟨k, line, j, label, hk, hj, ⟨role, INK_GAP, ⟨fun o => absurd o own, fun _ => rfl⟩, h⟩,
          rfl⟩))))
    · have := ink_clear w wide area (by omega) (by unfold limit; omega) h
      rw [g] at this
      refine Or.inl ⟨fun x y on near => this x y on ?_, fun _ => this⟩
      obtain ⟨n1, n2, n3, n4⟩ := near
      simp only [Int.cast_zero, sub_zero, add_zero] at n1 n2 n3 n4
      unfold NearbyGap
      refine ⟨?_, ?_, ?_, ?_⟩ <;> push_cast <;> linarith

/-- G007: a piece of a curve and a segment or a mark of a route have no points within a unit of
one another, unless it is a segment that the piece stands at 30 degrees or more to all along, or
the piece is within four clearances of a contact of the curve that is on the item. -/
theorem check_sound_curves_route (k j n : Nat) (line : scene.Curve) (other : scene.Item)
    (piece : curve.CurvePiece) (hk : s.curved.curves.val[k]? = some line)
    (hj : s.items.val[j]? = some other) (role : other.role = .Segment ∨ other.role = .Mark)
    (nf : j ≠ line.«from».val) (nt : j ≠ line.to.val) (area : HasArea other.rect)
    (low : line.first.val ≤ n) (high : n < line.first.val + line.count.val)
    (hn : s.curved.pieces.val[n]? = some piece) :
    (∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap other.rect 1024 x y) ∨
    (other.role = .Segment ∧ SteepAllAlong piece (axisOf other.rect)) ∨
    (∃ p, IsContact s line p ∧ PointOn other.rect p ∧ AllNear s piece p) ∨
    Excused s .CurveOverRoute line.item.val (some j) := by
  have w := (admitted s a ha).2
  have g := ink_gap_val
  by_cases near : curve.curve_meets_rect_gap piece other.rect INK_GAP = ok true
  swap
  · have := piece_clear (w.curved.pieces n piece hn) (w.items j other hj).rectInRange area
      (by omega) (by unfold limit; omega) near
    rw [g] at this
    exact Or.inl this
  refine Or.inr ?_
  by_cases c : other.role = .Segment ∧ Crosses piece (axisOf other.rect)
  · exact Or.inl ⟨c.1, crosses_steep (w.curved.pieces n piece hn)
      (axis_admissible (w.items j other hj).rectInRange) c.2⟩
  refine Or.inr ?_
  by_cases t : JoinsThere s line piece other.rect
  · exact Or.inl (joins_near w (w.curved.pieces n piece hn) t)
  exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inl
    ⟨k, line, j, other, hk, hj, ⟨role, nf, nt, Or.inr (Or.inr ⟨n, low, high, piece, hn,
      ⟨near, fun r x => c ⟨r, x⟩⟩, t⟩)⟩, rfl⟩)))

/-- G007: two pieces of two curves have no points within a unit of one another on both axes,
unless they stand at 30 degrees or more to one another all along, or are both within four
clearances of a contact that the two curves share. -/
theorem check_sound_curves_pair (k n p q : Nat) (line other : scene.Curve)
    (first second : curve.CurvePiece) (order : k < n)
    (hk : s.curved.curves.val[k]? = some line) (hn : s.curved.curves.val[n]? = some other)
    (p1 : line.first.val ≤ p) (p2 : p < line.first.val + line.count.val)
    (q1 : other.first.val ≤ q) (q2 : q < other.first.val + other.count.val)
    (hp : s.curved.pieces.val[p]? = some first) (hq : s.curved.pieces.val[q]? = some second) :
    (∀ x1 y1 x2 y2 : ℚ, BezierSweeps first x1 y1 → BezierSweeps second x2 y2 →
      ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)) ∨
    SteepAllAlong first second ∨
    (∃ c, IsContact s line c ∧ IsContact s other c ∧ AllNear s first c ∧ AllNear s second c) ∨
    Excused s .CurvesMeet line.item.val (some other.item.val) := by
  have w := (admitted s a ha).2
  have f1 := w.curved.pieces p first hp
  have f2 := w.curved.pieces q second hq
  by_cases near : PiecesNear first second
  swap
  · exact Or.inl (pieces_clear f1 f2 near)
  refine Or.inr ?_
  by_cases c : Crosses first second
  · exact Or.inl (crosses_steep f1 f2 c)
  refine Or.inr ?_
  by_cases d : SharePort s line first other second
  · exact Or.inl (share_near w f1 f2 d)
  exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨k, n, line, other, order, hk, hn, Or.inr (Or.inr ⟨p, p1, p2, first, hp, q, q1, q2, second, hq,
      near, c, d⟩), rfl⟩)))))

/-- Two curves that have both contacts in common are not excused anywhere: no two of their pieces
come within a unit but where they stand at 30 degrees or more to one another. -/
theorem check_sound_curves_twins (k n p q : Nat) (line other : scene.Curve)
    (first second : curve.CurvePiece) (order : k < n)
    (hk : s.curved.curves.val[k]? = some line) (hn : s.curved.curves.val[n]? = some other)
    (p1 : line.first.val ≤ p) (p2 : p < line.first.val + line.count.val)
    (q1 : other.first.val ≤ q) (q2 : q < other.first.val + other.count.val)
    (hp : s.curved.pieces.val[p]? = some first) (hq : s.curved.pieces.val[q]? = some second)
    (starts : startOf s line = startOf s other) (ends : endOf s line = endOf s other) :
    (∀ x1 y1 x2 y2 : ℚ, BezierSweeps first x1 y1 → BezierSweeps second x2 y2 →
      ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)) ∨
    SteepAllAlong first second ∨
    Excused s .CurvesMeet line.item.val (some other.item.val) := by
  have w := (admitted s a ha).2
  have f1 := w.curved.pieces p first hp
  have f2 := w.curved.pieces q second hq
  by_cases near : PiecesNear first second
  swap
  · exact Or.inl (pieces_clear f1 f2 near)
  refine Or.inr ?_
  by_cases c : Crosses first second
  · exact Or.inl (crosses_steep f1 f2 c)
  have d : ¬SharePort s line first other second := by
    rintro (⟨_, t, _⟩ | ⟨t, _⟩ | ⟨t, _⟩)
    · exact t ends
    · exact t starts
    · exact t starts
  exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨k, n, line, other, order, hk, hn, Or.inr (Or.inr ⟨p, p1, p2, first, hp, q, q1, q2, second, hq,
      near, c, d⟩), rfl⟩)))))

/-- What is clear of a head of another curve: every head that does not point at the same place,
and every piece but those within four clearances of the tip where the tip is a contact of their
curve. -/
def ClearOfHead (s : scene.Scene) (line : scene.Curve) (head : scene.Head) : Prop :=
  (∀ h, line.head = some h ∨ line.tail = some h → h.tip ≠ head.tip →
    ∀ x y : ℚ, OnRect h.ink x y → ¬NearbyGap head.ink 1024 x y) ∧
  ∀ (n : Nat) (piece : curve.CurvePiece), line.first.val ≤ n →
    n < line.first.val + line.count.val → s.curved.pieces.val[n]? = some piece →
      (∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap head.ink 1024 x y) ∨
        (IsContact s line head.tip ∧ AllNear s piece head.tip)

omit ha hc hv in
theorem clear_of_head (w : WellFormed s) (line : scene.Curve) (head : scene.Head)
    (range : InRange head.ink) (area : HasArea head.ink) (h : ¬MeetsHead s line head) :
    ClearOfHead s line head := by
  have g := ink_gap_val
  unfold MeetsHead at h
  push_neg at h
  obtain ⟨h1, h2, h3⟩ := h
  constructor
  · intro o own other
    have apart : ¬RectsNear o.ink head.ink INK_GAP.val := by
      intro near
      rcases own with e | e
      · exact h1 ⟨o, e, near, other⟩
      · exact h2 ⟨o, e, near, other⟩
    rw [g] at apart
    exact rect_clear area apart
  · intro n piece low high hn
    have fits := w.curved.pieces n piece hn
    by_cases near : curve.curve_meets_rect_gap piece head.ink INK_GAP = ok true
    · by_cases j : JoinsThere s line piece (spot head.tip)
      · obtain ⟨p, own, on, close⟩ := joins_near w fits j
        rw [(on_spot head.tip p).mp on] at own close
        exact Or.inr ⟨own, close⟩
      · exact absurd ⟨n, low, high, piece, hn, near, j⟩ h3
    · have := piece_clear fits range area (by omega) (by unfold limit; omega) near
      rw [g] at this
      exact Or.inl this

/-- G007: two curves are clear of one another's heads, also where they share the port at their
other ends. -/
theorem check_sound_curves_heads (k n : Nat) (line other : scene.Curve) (order : k < n)
    (hk : s.curved.curves.val[k]? = some line) (hn : s.curved.curves.val[n]? = some other) :
    ((∀ head, line.head = some head ∨ line.tail = some head → HasArea head.ink →
        ClearOfHead s other head) ∧
      (∀ head, other.head = some head ∨ other.tail = some head → HasArea head.ink →
        ClearOfHead s line head)) ∨
    Excused s .CurvesMeet line.item.val (some other.item.val) := by
  have w := (admitted s a ha).2
  by_cases clash : LinesClash s line other
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
      ⟨k, n, line, other, order, hk, hn, clash, rfl⟩)))))
  have range : ∀ {m : Nat} {l : scene.Curve}, s.curved.curves.val[m]? = some l →
      ∀ head, l.head = some head ∨ l.tail = some head → InRange head.ink := by
    intro m l hm head own
    have ok := line_ok w hm
    rcases own with e | e
    · exact ok.head head e
    · exact ok.tail head e
  exact Or.inl ⟨fun head own area => clear_of_head s w other head (range hk head own) area
      (fun near => clash (Or.inl ⟨head, own, near⟩)),
    fun head own area => clear_of_head s w line head (range hn head own) area
      (fun near => clash (Or.inr (Or.inl ⟨head, own, near⟩)))⟩

/-- G009: a curve is one chain, from a point of what it starts at to a point of what it ends at,
and clear of its own heads. -/
theorem check_sound_curves_joined (k : Nat) (line : scene.Curve)
    (hk : s.curved.curves.val[k]? = some line) :
    Joined s line ∨ Excused s .CurveBroken line.item.val none := by
  by_cases h : Joined s line
  · exact Or.inl h
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _
      (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨k, line, hk, h, rfl⟩)))))))

/-- G009: at each end that is a box, a curve joins the outline that is drawn, and its piece there
stays on the outer side of the place it leaves from. -/
theorem check_sound_shape_departures (k : Nat) (line : scene.Curve)
    (hk : s.curved.curves.val[k]? = some line) :
    ((∀ box, s.items.val[line.«from».val]? = some box → box.role = .Box →
        ∃ piece, s.curved.pieces.val[line.first.val]? = some piece ∧
          JoinsBox s line.«from».val line.to.val box (arrivalStart s line piece)) ∧
      (∀ box, s.items.val[line.to.val]? = some box → box.role = .Box →
        ∃ piece, s.curved.pieces.val[line.first.val + line.count.val - 1]? = some piece ∧
          JoinsBox s line.to.val line.«from».val box (arrivalEnd s line piece))) ∨
    Excused s .CurveBroken line.item.val none := by
  have w := (admitted s a ha).2
  refine (check_sound_curves_joined s a v ha hc hv k line hk).imp_left ?_
  rintro ⟨_, ⟨p, hp, _, starts⟩, ⟨q, hq, _, ends⟩, _⟩
  refine ⟨fun box hb role => ⟨p, hp, ?_⟩, fun box hb role => ⟨q, hq, ?_⟩⟩
  · have ok := w.curved.pieces _ p hp
    have inner := controls_inRange ok
    exact joins_box w hb role ⟨startOf_inRange w hk, inner.1, inner.2, ok.2.1⟩ starts
  · have ok := w.curved.pieces _ q hq
    have inner := controls_inRange ok
    exact joins_box w hb role ⟨endOf_inRange w hk, inner.2, inner.1, ok.1⟩ ends

/-- G009: a route that ends at a shaped box ends on the outline that is drawn, or a curve takes it
on from there. -/
theorem check_sound_route_outline (i j : Nat) (it box : scene.Item) (e : Usize)
    (edge : scene.Edge) (outline : scene.Shape) (hi : s.items.val[i]? = some it)
    (role : it.role = .Segment) (own : it.edge = some e) (he : s.edges.val[e.val]? = some edge)
    (hj : s.items.val[j]? = some box) (joined : JoinedTo i .Segment edge j)
    (is : IsShapeOf s j outline) :
    EndsOnOutline s outline it.rect box.rect ∨ GoesOn s i j ∨
    Excused s .RouteOffOutline i (some j) := by
  by_cases on : EndsOnOutline s outline it.rect box.rect
  · exact Or.inl on
  by_cases goes : GoesOn s i j
  · exact Or.inr (Or.inl goes)
  exact Or.inr (Or.inr (curve_excused s a v ha hc hv _ _ _
    (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨i, j, it, box, e, edge, hi, role, own, he, hj, joined,
      ⟨outline, is, goes, on⟩, rfl⟩)))))))

/-- G002: no point of the ink of a shaped box's outline is inside the box's slot. -/
theorem check_sound_shape_slot (k n : Nat) (outline : scene.Shape) (box : scene.Item)
    (piece : curve.CurvePiece) (hk : s.curved.shapes.val[k]? = some outline)
    (hb : s.items.val[outline.item.val]? = some box)
    (low : outline.envelope.first_boundary.val ≤ n)
    (high : n < outline.envelope.first_boundary.val + outline.envelope.boundary_count.val)
    (hn : s.curved.boundaries.val[n]? = some piece) :
    (∀ x y : ℚ, BezierSweeps piece x y → ¬OpenMemQ box.slot x y) ∨
    Excused s .ShapeOverflow outline.item.val none := by
  have w := (admitted s a ha).2
  by_cases fits : SlotFits s outline box.slot
  swap
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
      ⟨k, outline, box, hk, hb, fits, rfl⟩)))))))
  refine Or.inl ?_
  have few := w.curved.boundaryCount
  have hmax : (65537 : Nat) ≤ Usize.max := by scalar_tac
  have none := (w.curved.shapes k outline hk).noParts
  obtain ⟨m, hm, sound⟩ := returns (slot_clears_boundaries_sound box.slot outline.envelope
    (alloc.vec.Vec.deref s.curved.boundaries) (w.items _ box hb).slotInRange
    (by rw [vec_deref_val]; omega)
    (fun x p _ _ hx => w.curved.boundaries x p (by rwa [vec_deref_val] at hx)))
  have : m = true := by
    unfold SlotFits shape.slot_in_shape at fits
    have zero : ¬ outline.envelope.part_count > 0#usize := by scalar_tac
    rw [ite_eq_right zero, hm] at fits
    simpa using fits
  exact (sound this).2 n piece low high (by rwa [vec_deref_val])

end

end Tympan.Kernel
