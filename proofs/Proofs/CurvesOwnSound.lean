import Proofs.CurvesSound
import Proofs.OneSide

/-!
# What a clean report says of a curve and the boxes it belongs to (G006)

`check_sound_curves_box` is about the boxes a curve has nothing to do with. Here are the others: a
box it leaves or enters from outside, a box that it goes into from its own border, and a box round
an end of it.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- Piece `n` of the curve, beyond the contacts of the curve with box `j`: neither the first
piece, if the curve starts at the box, nor the last, if it ends there. -/
def Beyond (s : scene.Scene) (line : scene.Curve) (j n : Nat) (piece : curve.CurvePiece) : Prop :=
  line.first.val ≤ n ∧ n < line.first.val + line.count.val ∧
  (j = line.«from».val → n ≠ line.first.val) ∧
  (j = line.to.val → n + 1 ≠ line.first.val + line.count.val) ∧
  s.curved.pieces.val[n]? = some piece

theorem beyond_iff {s : scene.Scene} {line : scene.Curve} {j n : Nat} {piece : curve.CurvePiece} :
    Beyond s line j n piece ↔ beyondFirst line j ≤ n ∧ n < beyondEnd line j ∧
      s.curved.pieces.val[n]? = some piece := by
  unfold Beyond beyondFirst beyondEnd
  constructor
  · rintro ⟨h1, h2, h3, h4, h5⟩
    refine ⟨?_, ?_, h5⟩ <;> split <;> first | omega | (have := h3 (by assumption); omega) |
      (have := h4 (by assumption); omega)
  · rintro ⟨h1, h2, h3⟩
    refine ⟨?_, ?_, ?_, ?_, h3⟩
    · split at h1 <;> omega
    · split at h2 <;> omega
    · intro e; rw [ite_eq_left e] at h1; omega
    · intro e; rw [ite_eq_left e] at h2; omega

/-- The points of the outline that is drawn, without the width of its line. -/
def DrawnOutline (s : scene.Scene) (outline : scene.Shape) : Set (ℝ × ℝ) :=
  {p | ∃ (n : Nat) (border : curve.CurvePiece) (t : ℝ),
    outline.envelope.first_boundary.val ≤ n ∧
    n < outline.envelope.first_boundary.val + outline.envelope.boundary_count.val ∧
    s.curved.boundaries.val[n]? = some border ∧ 0 ≤ t ∧ t ≤ 1 ∧ p = realAt border t}

/-- `R` is a region that the drawn outline goes round: open, with nothing but the outline at its
edge. -/
def InsideOf (s : scene.Scene) (outline : scene.Shape) (R : Set (ℝ × ℝ)) : Prop :=
  IsOpen R ∧ frontier R ⊆ DrawnOutline s outline

/-- The region is in the rectangle. -/
def RegionIn (r : geom.Rect) (R : Set (ℝ × ℝ)) : Prop :=
  ∀ p ∈ R, ((r.x0.val : ℤ) : ℝ) ≤ p.1 ∧ p.1 ≤ ((r.x1.val : ℤ) : ℝ) ∧
    ((r.y0.val : ℤ) : ℝ) ≤ p.2 ∧ p.2 ≤ ((r.y1.val : ℤ) : ℝ)

/-- No point of the ink of the piece is within a unit of a point of the ink of the outline. -/
def OffOutline (s : scene.Scene) (outline : scene.Shape) (piece : curve.CurvePiece) : Prop :=
  ∀ (n : Nat) (border : curve.CurvePiece), outline.envelope.first_boundary.val ≤ n →
    n < outline.envelope.first_boundary.val + outline.envelope.boundary_count.val →
    s.curved.boundaries.val[n]? = some border →
    ∀ x1 y1 x2 y2 : ℚ, BezierSweeps piece x1 y1 → BezierSweeps border x2 y2 →
      ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)

theorem off_outline {s : scene.Scene} (w : WellFormed s) {outline : scene.Shape}
    {piece : curve.CurvePiece} (hp : PieceAdmissible piece)
    (h : ¬NearOutline s outline false piece) : OffOutline s outline piece := by
  intro n border h1 h2 hn
  refine pieces_clear hp (w.curved.boundaries n border hn) (fun near => h ?_)
  exact ⟨n, h1, h2, border, hn, near, by simp⟩

theorem OffOutline.off_frontier {s : scene.Scene} (w : WellFormed s) {outline : scene.Shape}
    {piece : curve.CurvePiece} (hp : PieceAdmissible piece) (h : OffOutline s outline piece)
    {R : Set (ℝ × ℝ)} (inside : InsideOf s outline R) {t : ℝ} (t0 : 0 ≤ t) (t1 : t ≤ 1) :
    realAt piece t ∉ frontier R := by
  intro on
  obtain ⟨n, border, u, h1, h2, hn, u0, u1, e⟩ := inside.2 on
  exact apart_real hp.2.2.1 (w.curved.boundaries n border hn).2.2.1 (h n border h1 h2 hn)
    t0 t1 u0 u1 e

/-- What of a curve that is one chain is beyond its contacts with box `j` and never meets the
outline is all on one side of it. -/
theorem beyond_one_side {s : scene.Scene} (w : WellFormed s) {k : Nat} {line : scene.Curve}
    (hk : s.curved.curves.val[k]? = some line) (chain : Chained s line) (j : Nat)
    {outline : scene.Shape}
    (off : ∀ n piece, Beyond s line j n piece → OffOutline s outline piece)
    {R : Set (ℝ × ℝ)} (inside : InsideOf s outline R) {n m : Nat} {a b : curve.CurvePiece}
    (hn : Beyond s line j n a) (hm : Beyond s line j m b) {t u : ℝ} (t0 : 0 ≤ t) (t1 : t ≤ 1)
    (u0 : 0 ≤ u) (u1 : u ≤ 1) (h : realAt a t ∈ R) : realAt b u ∈ R := by
  have run := (w.curved.curves k line hk).inPieces
  have low : line.first.val ≤ beyondFirst line j := by unfold beyondFirst; split <;> omega
  have high : beyondEnd line j ≤ line.first.val + line.count.val := by
    unfold beyondEnd; split <;> omega
  obtain ⟨n1, n2, hn⟩ := beyond_iff.mp hn
  obtain ⟨m1, m2, hm⟩ := beyond_iff.mp hm
  refine run_one_side (fun n => s.curved.pieces.val[n]?) (beyondFirst line j) (beyondEnd line j)
    (fun n _ h2 => ⟨_, List.getElem?_eq_getElem (by omega)⟩)
    (fun n a b h1 h2 ha hb => chain (n + 1) a b (by omega) (by omega) (by simpa using ha) hb) R
    (fun n piece h1 h2 hp t t0 t1 => ?_) n1 n2 hn m1 m2 hm t0 t1 u0 u1 h
  exact (off n piece (beyond_iff.mpr ⟨h1, h2, hp⟩)).off_frontier w (w.curved.pieces n piece hp)
    inside t0 t1

/-- The points of the piece at an end of a curve, but for the contact, are outside the closed
rectangle. -/
def OutsideFrom (r : geom.Rect) (arrival : curves.ends.Arrival) : Prop :=
  ∀ t : ℚ, 0 < t → t ≤ 1 →
    ¬OnRect r (CurveGeom.cubicBez arrival.contact.x.val arrival.next.x.val arrival.after.x.val
        arrival.far.x.val t)
      (CurveGeom.cubicBez arrival.contact.y.val arrival.next.y.val arrival.after.y.val
        arrival.far.y.val t)

/-- A curve that leaves a side of a rectangle outward has its whole piece there outside. -/
theorem leaves_side_outside {r : geom.Rect} {arrival : curves.ends.Arrival}
    (h : ∃ side ∈ sidesOf r, LeavesFrom side false arrival) :
    OutsideFrom r arrival := by
  obtain ⟨side, hs, on, out⟩ := h
  rintro t t0 t1 ⟨a, b, c, d⟩
  have out := out t t0 t1
  simp only [sidesOf, List.mem_cons, List.not_mem_nil, or_false] at hs
  obtain ⟨o1, o2, o3, o4, _⟩ := on
  rcases hs with rfl | rfl | rfl | rfl <;>
    simp only [Bool.false_eq_true, ite_false, min_self, max_self] at out o1 o2 o3 o4
  · have e : arrival.contact.y.val = r.y0.val := by omega
    rw [e] at out c; simp at out; linarith
  · have e : arrival.contact.x.val = r.x1.val := by omega
    rw [e] at out b; simp at out; linarith
  · have e : arrival.contact.y.val = r.y1.val := by omega
    rw [e] at out d; simp at out; linarith
  · have e : arrival.contact.x.val = r.x0.val := by omega
    rw [e] at out a; simp at out; linarith

section

variable (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding)
  (ha : scene.admit s = ok (.Ok a)) (hc : check.check a = ok v) (hv : v.val = [])
include ha hc hv

omit ha hc hv in
theorem not_wrong {line : scene.Curve} {j : Nat} {box : scene.Item} (role : box.role = .Box)
    (own : IsCurveEnd line j) (h : ¬CurveOnBox s line j box) : ¬WrongAtEnd s line j box :=
  fun t => h (Or.inr (Or.inl ⟨role, own, t⟩))

/-- G006: a curve that leaves or enters a box without an outline of its own, from outside, does not
come back to it. No point of its ink beyond the contact is within a unit of the box; for the head
at its other end see `check_sound_curves_own_heads`. -/
theorem check_sound_curves_own_box (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some box)
    (role : box.role = .Box) (own : IsCurveEnd line j) (outward : ¬HoldsCurveEnd s line j)
    (plain : Plain s j) (area : HasArea box.rect) :
    (∀ n piece, Beyond s line j n piece → ∀ x y : ℚ, BezierSweeps piece x y →
      ¬NearbyGap box.rect 1024 x y) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have w := (admitted s a ha).2
  have g := ink_gap_val
  by_cases h : CurveOnBox s line j box
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inl ⟨k, line, j, box, hk, hj, h, rfl⟩))
  have back : ¬ComesBack s line j box := fun t => not_wrong s role own h (Or.inr ⟨outward, t⟩)
  refine Or.inl (fun n piece at_n => ?_)
  obtain ⟨n1, n2, hn⟩ := beyond_iff.mp at_n
  have := piece_clear (w.curved.pieces n piece hn) (w.items j box hj).rectInRange area
    (gap := INK_GAP) (by omega) (by unfold limit; omega)
    (fun near => back (Or.inr (Or.inr (Or.inr ⟨plain, n, n1, n2, piece, hn, near⟩))))
  rwa [g] at this

/-- G006: the head at the other end of a curve that leaves or enters a box from outside keeps a
unit from the box, whatever outline that has. -/
theorem check_sound_curves_own_heads (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some box)
    (role : box.role = .Box) (own : IsCurveEnd line j) (outward : ¬HoldsCurveEnd s line j)
    (area : HasArea box.rect) :
    (∀ head, (j ≠ line.to.val ∧ line.head = some head) ∨
        (j ≠ line.«from».val ∧ line.tail = some head) →
      ∀ x y : ℚ, OnRect head.ink x y → ¬NearbyGap box.rect 1024 x y) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have g := ink_gap_val
  by_cases h : CurveOnBox s line j box
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inl ⟨k, line, j, box, hk, hj, h, rfl⟩))
  have back : ¬ComesBack s line j box := fun t => not_wrong s role own h (Or.inr ⟨outward, t⟩)
  refine Or.inl (fun head hh => rect_clear area (fun near => ?_))
  rcases hh with ⟨far, e⟩ | ⟨far, e⟩
  · exact back (Or.inl ⟨far, head, e, by rwa [g]⟩)
  · exact back (Or.inr (Or.inl ⟨far, head, e, by rwa [g]⟩))

/-- G006: a curve that leaves or enters a box by its drawn outline, from outside, does not come
back to it. Beyond the contact its ink keeps a unit from that of the outline and no point of it is
in a region the outline goes round; no ink of it, that at the contact included, is in the slot. -/
theorem check_sound_curves_own_outline (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (outline : scene.Shape) (hk : s.curved.curves.val[k]? = some line)
    (hj : s.items.val[j]? = some box) (role : box.role = .Box) (own : IsCurveEnd line j)
    (outward : ¬HoldsCurveEnd s line j) (is : IsShapeOf s j outline) (chain : Chained s line) :
    ((∀ n piece, Beyond s line j n piece → OffOutline s outline piece) ∧
      (∀ R, InsideOf s outline R → RegionIn box.rect R → ∀ n piece, Beyond s line j n piece →
        ∀ t : ℝ, 0 ≤ t → t ≤ 1 → realAt piece t ∉ R) ∧
      (HasArea box.slot → ∀ (n : Nat) piece, line.first.val ≤ n →
        n < line.first.val + line.count.val → s.curved.pieces.val[n]? = some piece →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap box.slot 0 x y)) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have w := (admitted s a ha).2
  by_cases h : CurveOnBox s line j box
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inl ⟨k, line, j, box, hk, hj, h, rfl⟩))
  have back : ¬BackToOutline s line j outline box := fun t =>
    not_wrong s role own h (Or.inr ⟨outward, Or.inr (Or.inr (Or.inl ⟨outline, is, t⟩))⟩)
  unfold BackToOutline at back
  push Not at back
  obtain ⟨b1, b2, b3⟩ := back
  have off : ∀ n piece, Beyond s line j n piece → OffOutline s outline piece := by
    intro n piece at_n
    obtain ⟨n1, n2, hn⟩ := beyond_iff.mp at_n
    exact off_outline w (w.curved.pieces n piece hn) (fun t => b2 ⟨n, n1, n2, piece, hn, t⟩)
  refine Or.inl ⟨off, fun R inside within n piece at_n t t0 t1 h => ?_,
    fun area n piece n1 n2 hn => ?_⟩
  · obtain ⟨n1, n2, hn⟩ := beyond_iff.mp at_n
    obtain ⟨m, m1, m2, far, hm, out⟩ := b3 (by omega)
    have at_m := beyond_iff.mpr ⟨m1, m2, hm⟩
    have h0 := beyond_one_side w hk chain j off inside at_n at_m t0 t1 le_rfl zero_le_one h
    have h1 := beyond_one_side w hk chain j off inside at_n at_m t0 t1 zero_le_one le_rfl h
    rw [realAt_zero] at h0
    rw [realAt_one] at h1
    refine out ⟨?_, ?_⟩
    · have := open_in_rect inside.1 within h0
      unfold realPoint at this
      dsimp only at this
      unfold StrictlyOn
      exact_mod_cast this
    · have := open_in_rect inside.1 within h1
      unfold realPoint at this
      dsimp only at this
      unfold StrictlyOn
      exact_mod_cast this
  · have := piece_clear (w.curved.pieces n piece hn) (w.items j box hj).slotInRange area
      (gap := 0#i32) (by simp) (by simp [limit]) (fun near => b1 ⟨n, n1, n2, piece, hn, near⟩)
    simpa using this

/-- G006: a curve that goes from a box to something in it stays in the box. Its middle is in the
rectangle all along. Beyond the contact all of its ink is in the slot, inside the border; for a
box with an outline of its own it keeps a unit from that outline, and is on one side of it. -/
theorem check_sound_curves_inward (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some box)
    (role : box.role = .Box) (own : IsCurveEnd line j) (inward : HoldsCurveEnd s line j)
    (chain : Chained s line) :
    ((∀ (n : Nat) piece, line.first.val ≤ n → n < line.first.val + line.count.val →
        s.curved.pieces.val[n]? = some piece → ∀ t : ℚ, 0 ≤ t → t ≤ 1 →
        OnRect box.rect (pointAt piece t).1 (pointAt piece t).2) ∧
      (Plain s j → ∀ n piece, Beyond s line j n piece → ∀ x y : ℚ, BezierSweeps piece x y →
        OnRect box.slot x y) ∧
      (∀ outline, IsShapeOf s j outline →
        (∀ n piece, Beyond s line j n piece → OffOutline s outline piece) ∧
        ∀ R, InsideOf s outline R → ∀ n m a b, Beyond s line j n a → Beyond s line j m b →
          ∀ t u : ℝ, 0 ≤ t → t ≤ 1 → 0 ≤ u → u ≤ 1 → realAt a t ∈ R → realAt b u ∈ R)) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have w := (admitted s a ha).2
  by_cases h : CurveOnBox s line j box
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inl ⟨k, line, j, box, hk, hj, h, rfl⟩))
  have stays : ¬GetsOut s line j box := fun t => not_wrong s role own h (Or.inl ⟨inward, t⟩)
  unfold GetsOut at stays
  push Not at stays
  obtain ⟨g1, g2⟩ := stays
  refine Or.inl ⟨fun n piece n1 n2 hn t t0 t1 => ?_, fun plain n piece at_n x y swept => ?_,
    fun outline is => ?_⟩
  · have fits := w.curved.pieces n piece hn
    have held : curve.curve_in_rect (middleOf piece) box.rect = ok true := by
      by_contra t; exact g1 ⟨n, n1, n2, piece, hn, by simpa [PieceOut] using t⟩
    have thin : PieceAdmissible (middleOf piece) :=
      ⟨fits.1, fits.2.1, by simp [middleOf], by simp [middleOf], fits.2.2.2.2⟩
    obtain ⟨b, hb, sound⟩ := returns (curve_in_rect_sound (middleOf piece) box.rect thin)
    have : b = true := by simpa using hb.symm.trans held
    refine sound this _ _ ⟨t, t0, t1, ?_, ?_⟩ <;>
      simp [pointAt, middleOf, pieceToQ, CurveGeom.evalX, CurveGeom.evalY]
  · obtain ⟨n1, n2, hn⟩ := beyond_iff.mp at_n
    have held : curve.curve_in_rect piece box.slot = ok true := by
      by_contra t
      exact g2 (Or.inr ⟨plain, n, n1, n2, piece, hn, by simpa [PieceOut] using t⟩)
    obtain ⟨b, hb, sound⟩ := returns (curve_in_rect_sound piece box.slot
      (w.curved.pieces n piece hn))
    exact sound (by simpa using hb.symm.trans held) x y swept
  · have off : ∀ n piece, Beyond s line j n piece → OffOutline s outline piece := by
      intro n piece at_n
      obtain ⟨n1, n2, hn⟩ := beyond_iff.mp at_n
      exact off_outline w (w.curved.pieces n piece hn)
        (fun t => g2 (Or.inl ⟨outline, is, n, n1, n2, piece, hn, t⟩))
    exact ⟨off, fun R inside n m a b hn hm t u t0 t1 u0 u1 h =>
      beyond_one_side w hk chain j off inside hn hm t0 t1 u0 u1 h⟩

/-- G006: a curve does not run along the border of a box that holds an end of it: where a piece of
it is within a unit of a side of the border, or of the drawn outline, it stands at 30 degrees or
more to it all along. -/
theorem check_sound_curves_border (k j : Nat) (line : scene.Curve) (box : scene.Item)
    (hk : s.curved.curves.val[k]? = some line) (hj : s.items.val[j]? = some box)
    (role : box.role = .Box) (other : ¬IsCurveEnd line j) (holds : HoldsCurveEnd s line j) :
    (∀ (n : Nat) piece, line.first.val ≤ n → n < line.first.val + line.count.val →
      s.curved.pieces.val[n]? = some piece →
      (Plain s j → ∀ side ∈ borderOf box.rect box.slot, HasArea side →
        (∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap side 1024 x y) ∨
          SteepAllAlong piece (axisOf side)) ∧
      (∀ outline, IsShapeOf s j outline → ∀ (m : Nat) border,
        outline.envelope.first_boundary.val ≤ m →
        m < outline.envelope.first_boundary.val + outline.envelope.boundary_count.val →
        s.curved.boundaries.val[m]? = some border →
        (∀ x1 y1 x2 y2 : ℚ, BezierSweeps piece x1 y1 → BezierSweeps border x2 y2 →
          ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)) ∨ SteepAllAlong piece border)) ∨
    Excused s .CurveThroughBox line.item.val (some j) := by
  have w := (admitted s a ha).2
  have g := ink_gap_val
  by_cases h : CurveOnBox s line j box
  · exact Or.inr (curve_excused s a v ha hc hv _ _ _ (Or.inl ⟨k, line, j, box, hk, hj, h, rfl⟩))
  have clear : ¬RunsAlongBorder s line j box := fun t => h (Or.inr (Or.inr ⟨role, other, holds, t⟩))
  have nf : j ≠ line.«from».val := fun e => other (Or.inl e)
  have nt : j ≠ line.to.val := fun e => other (Or.inr e)
  refine Or.inl (fun n piece n1 n2 hn => ⟨fun plain side hs area => ?_,
    fun outline is m border m1 m2 hm => ?_⟩)
  · have fits := w.curved.pieces n piece hn
    have held := w.items j box hj
    have wide := border_inRange held.rectInRange held.slotInRange side hs
    by_cases near : curve.curve_meets_rect_gap piece side INK_GAP = ok true
    · refine Or.inr (crosses_steep fits (axis_admissible wide) ?_)
      by_contra c
      exact clear (Or.inr ⟨plain, side, hs, n, n1, n2, piece, hn, near, c⟩)
    · have := piece_clear fits wide area (by omega) (by unfold limit; omega) near
      rw [g] at this
      exact Or.inl this
  · have f1 := w.curved.pieces n piece hn
    have f2 := w.curved.boundaries m border hm
    by_cases near : PiecesNear piece border
    · refine Or.inr (crosses_steep f1 f2 ?_)
      by_contra c
      have b1 : beyondFirst line j ≤ n := by unfold beyondFirst; rw [ite_eq_right nf]; exact n1
      have b2 : n < beyondEnd line j := by unfold beyondEnd; rw [ite_eq_right nt]; exact n2
      exact clear (Or.inl ⟨outline, is, n, b1, b2, piece, hn, m, m1, m2, border, hm, near,
        fun t => c t.2⟩)
    · exact Or.inl (pieces_clear f1 f2 near)

/-- G009: where a curve leaves a box without an outline of its own outward, its whole first piece,
however long, is outside the box; and so its last piece where it enters one. -/
theorem check_sound_curves_first_piece (k : Nat) (line : scene.Curve)
    (hk : s.curved.curves.val[k]? = some line) :
    ((∀ box, s.items.val[line.«from».val]? = some box → box.role = .Box →
        Plain s line.«from».val → ¬Anc s line.«from».val line.to.val →
        ∃ piece, s.curved.pieces.val[line.first.val]? = some piece ∧
          OutsideFrom box.rect (arrivalStart s line piece)) ∧
      (∀ box, s.items.val[line.to.val]? = some box → box.role = .Box →
        Plain s line.to.val → ¬Anc s line.to.val line.«from».val →
        ∃ piece, s.curved.pieces.val[line.first.val + line.count.val - 1]? = some piece ∧
          OutsideFrom box.rect (arrivalEnd s line piece))) ∨
    Excused s .CurveBroken line.item.val none := by
  refine (check_sound_shape_departures s a v ha hc hv k line hk).imp_left ?_
  rintro ⟨starts, ends⟩
  have plain_side : ∀ {e other : Nat} {box : scene.Item} {arrival : curves.ends.Arrival}, Plain s e →
      ¬Anc s e other → JoinsBox s e other box arrival →
      OutsideFrom box.rect arrival := by
    rintro e other box arrival plain out ⟨inward, side, h⟩
    have : inward = false := by
      cases inward
      · rfl
      · exact absurd (side.mp rfl) out
    subst this
    rcases h with ⟨outline, _, ⟨n, hn, e', _⟩, _⟩ | ⟨_, h⟩
    · exact absurd e' (plain outline (List.mem_iff_getElem?.mpr ⟨n, hn⟩))
    · exact leaves_side_outside h
  refine ⟨fun box hb role plain out => ?_, fun box hb role plain out => ?_⟩
  · obtain ⟨piece, hp, j⟩ := starts box hb role
    exact ⟨piece, hp, plain_side plain out j⟩
  · obtain ⟨piece, hp, j⟩ := ends box hb role
    exact ⟨piece, hp, plain_side plain out j⟩

end

end Tympan.Kernel
