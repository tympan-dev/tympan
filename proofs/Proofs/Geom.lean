import Aeneas
import Extracted.TympanKernel

/-!
# The geometry of `tympan-kernel`

Theorems about the translation of `crates/tympan-kernel/src/geom.rs`. A rectangle is half-open,
so its points are those of `Mem`; `Meet`, `Within`, `Ordered` and `InRange` are stated here
without reference to the code.

Every `_spec` holds for every input, with no hypothesis: the function returns, and the
postcondition says what. `gap_x`, `gap_y`, `width` and `height` saturate in `i32`, so their
`_spec` gives the clamped difference and their `_exact` theorem the plain difference for
rectangles whose coordinates are within the limit.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-- The point `(x, y)` is in the half-open rectangle. -/
def Mem (r : geom.Rect) (x y : Int) : Prop :=
  r.x0.val ≤ x ∧ x < r.x1.val ∧ r.y0.val ≤ y ∧ y < r.y1.val

/-- Some point is in both. -/
def Meet (a b : geom.Rect) : Prop := ∃ x y, Mem a x y ∧ Mem b x y

/-- Every side of `inner` is within `outer`. -/
def Within (outer inner : geom.Rect) : Prop :=
  outer.x0.val ≤ inner.x0.val ∧ outer.y0.val ≤ inner.y0.val ∧
  inner.x1.val ≤ outer.x1.val ∧ inner.y1.val ≤ outer.y1.val

/-- The sides are in order. -/
def Ordered (r : geom.Rect) : Prop := r.x0.val ≤ r.x1.val ∧ r.y0.val ≤ r.y1.val

/-- The coordinate limit of the kernel RFC, `2^27` sub-units. -/
def limit : Int := 134217728

def Admissible (v : Int) : Prop := -limit ≤ v ∧ v ≤ limit

/-- All four coordinates are within the limit. -/
def InRange (r : geom.Rect) : Prop :=
  Admissible r.x0.val ∧ Admissible r.y0.val ∧ Admissible r.x1.val ∧ Admissible r.y1.val

/-- The nearest `i32` to an integer. -/
def clamp (v : Int) : Int := max (-2147483648) (min 2147483647 v)

/-! ## Helpers -/

/-- A function that satisfies a specification returns a value that does. -/
theorem returns {α : Type} {m : Result α} {p : α → Prop} (h : m ⦃ v => p v ⦄) :
    ∃ v, m = ok v ∧ p v := by
  cases h' : m <;> simp_all [WP.spec_ok, WP.spec_div]

theorem lesser_spec (a b : I32) : geom.lesser a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold geom.lesser
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem greater_spec (a b : I32) : geom.greater a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold geom.greater
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem saturating_sub_val (x y : I32) :
    (core.num.I32.saturating_sub x y).val = clamp (x.val - y.val) := by
  unfold core.num.I32.saturating_sub IScalar.saturating_sub clamp
  show (BitVec.ofInt 32
    (max (IScalar.min .I32) (min (IScalar.max .I32) (x.val - y.val)))).toInt = _
  have hmin : IScalar.min .I32 = -2147483648 := by scalar_tac
  have hmax : IScalar.max .I32 = 2147483647 := by scalar_tac
  rw [hmin, hmax, BitVec.toInt_ofInt]
  apply Int.bmod_eq_of_le <;> omega

theorem coord_limit_val : COORD_LIMIT ⦃ v => v.val = limit ⦄ := by
  unfold COORD_LIMIT CANVAS_LIMIT_UNITS SUBUNITS_PER_UNIT limit
  step*

theorem coord_in_range_spec (v : I32) :
    geom.coord_in_range v ⦃ r => (r = true ↔ Admissible v.val) ⦄ := by
  unfold geom.coord_in_range Admissible
  have h := coord_limit_val
  unfold limit at h ⊢
  step*

/-! ## The predicates -/

theorem in_range_spec (r : geom.Rect) :
    geom.in_range r ⦃ b => (b = true ↔ InRange r) ⦄ := by
  unfold geom.in_range InRange
  have h := coord_in_range_spec
  step*

theorem ordered_spec (r : geom.Rect) :
    geom.ordered r ⦃ b => (b = true ↔ Ordered r) ⦄ := by
  unfold geom.ordered Ordered
  split <;> simp only [WP.spec_ok, decide_eq_true_eq] <;> scalar_tac

theorem new_spec (x0 y0 x1 y1 : I32) :
    geom.Rect.new x0 y0 x1 y1 ⦃ o =>
      match o with
      | some r => r = ⟨x0, y0, x1, y1⟩ ∧ InRange r ∧ Ordered r
      | none => ¬(InRange ⟨x0, y0, x1, y1⟩ ∧ Ordered ⟨x0, y0, x1, y1⟩) ⦄ := by
  unfold geom.Rect.new
  have h := in_range_spec
  have h' := ordered_spec
  step*

theorem width_spec (r : geom.Rect) :
    geom.width r ⦃ w => w.val = clamp (r.x1.val - r.x0.val) ⦄ := by
  unfold geom.width
  simp only [WP.spec_ok, saturating_sub_val]

theorem height_spec (r : geom.Rect) :
    geom.height r ⦃ h => h.val = clamp (r.y1.val - r.y0.val) ⦄ := by
  unfold geom.height
  simp only [WP.spec_ok, saturating_sub_val]

theorem width_exact (r : geom.Rect) (h : InRange r) :
    geom.width r ⦃ w => w.val = r.x1.val - r.x0.val ⦄ := by
  unfold geom.width
  simp only [WP.spec_ok, saturating_sub_val]
  unfold InRange Admissible limit at h
  unfold clamp; omega

theorem height_exact (r : geom.Rect) (h : InRange r) :
    geom.height r ⦃ v => v.val = r.y1.val - r.y0.val ⦄ := by
  unfold geom.height
  simp only [WP.spec_ok, saturating_sub_val]
  unfold InRange Admissible limit at h
  unfold clamp; omega

theorem contains_spec (outer inner : geom.Rect) :
    geom.contains outer inner ⦃ b => (b = true ↔ Within outer inner) ⦄ := by
  unfold geom.contains Within
  split
  · split
    · split <;> simp only [WP.spec_ok, decide_eq_true_eq, Bool.false_eq_true, false_iff] <;> scalar_tac
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; scalar_tac

/-- `contains` answers `true` exactly for `Within`. -/
theorem contains_eq_true (outer inner : geom.Rect) :
    geom.contains outer inner = ok true ↔ Within outer inner := by
  obtain ⟨b, hb, h⟩ := returns (contains_spec outer inner)
  simp [hb, h]

theorem contains_trans (a b c : geom.Rect)
    (hab : geom.contains a b = ok true) (hbc : geom.contains b c = ok true) :
    geom.contains a c = ok true := by
  rw [contains_eq_true] at *
  unfold Within at *
  omega

/-- Every point of a contained rectangle is a point of the outer one. -/
theorem contains_mem (outer inner : geom.Rect) (x y : Int)
    (h : geom.contains outer inner = ok true) (hm : Mem inner x y) : Mem outer x y := by
  rw [contains_eq_true] at h
  unfold Within at h
  unfold Mem at *
  omega

/-- Two rectangles meet exactly when the larger left and top edges are before the smaller
right and bottom ones. -/
theorem meet_iff (a b : geom.Rect) :
    Meet a b ↔ max a.x0.val b.x0.val < min a.x1.val b.x1.val ∧
      max a.y0.val b.y0.val < min a.y1.val b.y1.val := by
  unfold Meet Mem
  constructor
  · rintro ⟨x, y, h1, h2⟩
    omega
  · intro h
    refine ⟨max a.x0.val b.x0.val, max a.y0.val b.y0.val, ?_, ?_⟩ <;> omega

theorem intersects_iff (a b : geom.Rect) :
    geom.intersects a b ⦃ r => (r = true ↔ Meet a b) ⦄ := by
  unfold geom.intersects
  rw [meet_iff]
  have hg := greater_spec
  have hl := lesser_spec
  step*

theorem intersects_symm (a b : geom.Rect) :
    geom.intersects a b = geom.intersects b a := by
  have hs : Meet a b ↔ Meet b a := by
    unfold Meet; simp only [and_comm]
  obtain ⟨r, hr, h1⟩ := returns (intersects_iff a b)
  obtain ⟨t, ht, h2⟩ := returns (intersects_iff b a)
  rw [hr, ht]
  congr 1
  rw [Bool.eq_iff_iff, h1, h2, hs]

/-- Rectangles that only share a border do not intersect. -/
theorem not_intersects_of_touching (a b : geom.Rect)
    (h : a.x1.val = b.x0.val ∨ b.x1.val = a.x0.val ∨ a.y1.val = b.y0.val ∨ b.y1.val = a.y0.val) :
    geom.intersects a b ⦃ r => r = false ⦄ := by
  apply WP.spec_mono (intersects_iff a b)
  intro r hr
  have : ¬Meet a b := by rw [meet_iff]; omega
  simpa [this] using hr

theorem intersection_spec (a b : geom.Rect) :
    geom.intersection a b ⦃ o =>
      match o with
      | some c => Meet a b ∧ ∀ x y, Mem c x y ↔ Mem a x y ∧ Mem b x y
      | none => ¬Meet a b ⦄ := by
  unfold geom.intersection
  rw [meet_iff]
  have hg := greater_spec
  have hl := lesser_spec
  step*
  refine ⟨by scalar_tac, by scalar_tac, fun x y => ?_⟩
  unfold Mem
  simp only
  omega

theorem gap_x_spec (a b : geom.Rect) :
    geom.gap_x a b ⦃ g =>
      g.val = max (clamp (b.x0.val - a.x1.val)) (clamp (a.x0.val - b.x1.val)) ⦄ := by
  unfold geom.gap_x
  simp only [lift, Std.bind_ok]
  apply WP.spec_mono (greater_spec _ _)
  intro g hg
  simpa only [saturating_sub_val] using hg

theorem gap_y_spec (a b : geom.Rect) :
    geom.gap_y a b ⦃ g =>
      g.val = max (clamp (b.y0.val - a.y1.val)) (clamp (a.y0.val - b.y1.val)) ⦄ := by
  unfold geom.gap_y
  simp only [lift, Std.bind_ok]
  apply WP.spec_mono (greater_spec _ _)
  intro g hg
  simpa only [saturating_sub_val] using hg

theorem gap_x_exact (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    geom.gap_x a b ⦃ g => g.val = max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val) ⦄ := by
  apply WP.spec_mono (gap_x_spec a b)
  intro g hg
  unfold InRange Admissible limit at ha hb
  unfold clamp at hg
  omega

theorem gap_y_exact (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    geom.gap_y a b ⦃ g => g.val = max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val) ⦄ := by
  apply WP.spec_mono (gap_y_spec a b)
  intro g hg
  unfold InRange Admissible limit at ha hb
  unfold clamp at hg
  omega

end Tympan.Kernel
