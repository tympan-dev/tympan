import Proofs.Route
import Proofs.Snap
import Proofs.Stroke

/-!
# Functions that return on every input (T0)

`stroke_meets` and `snap_rect`, beyond the limits and the order that their other theorems
assume. The curve theorems build on these too.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## `stroke_meets` -/

theorem times_total (a b : I64) : snap.times a b ⦃ _ => True ⦄ := by
  unfold snap.times
  simp only [lift, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem spans_total (a b : I32) (low high : I64) : stroke.spans a b low high ⦃ _ => True ⦄ := by
  exact WP.spec_mono (spans_spec a b low high) (fun _ _ => trivial)

theorem side_total (a b : geom.Point) (x y : I64) : stroke.side a b x y ⦃ _ => True ⦄ := by
  unfold stroke.side
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  simp [WP.spec_ok]

theorem any_positive_total (a b c d : I64) : stroke.any_positive a b c d ⦃ _ => True ⦄ := by
  unfold stroke.any_positive
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  split <;> simp [WP.spec_ok]

theorem any_negative_total (a b c d : I64) : stroke.any_negative a b c d ⦃ _ => True ⦄ := by
  unfold stroke.any_negative
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  split <;> simp [WP.spec_ok]

theorem straddles_total (a b : geom.Point) (r : stroke.Wide) :
    stroke.straddles a b r ⦃ _ => True ⦄ := by
  unfold stroke.straddles
  apply WP.spec_bind (side_total _ _ _ _)
  intro p _
  apply WP.spec_bind (side_total _ _ _ _)
  intro q _
  apply WP.spec_bind (side_total _ _ _ _)
  intro t _
  apply WP.spec_bind (side_total _ _ _ _)
  intro u _
  apply WP.spec_bind (any_positive_total _ _ _ _)
  intro c _
  split
  · exact any_negative_total _ _ _ _
  · simp [WP.spec_ok]

/-- `stroke_meets` returns for every stroke and every rectangle, within the limits or not. -/
theorem stroke_meets_total (st : scene.Stroke) (r : geom.Rect) :
    stroke.stroke_meets st r ⦃ _ => True ⦄ := by
  unfold stroke.stroke_meets
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (spans_total _ _ _ _)
  intro b _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (spans_total _ _ _ _)
  intro c _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (is_point_spec st)
  intro p _
  split
  · simp [WP.spec_ok]
  · exact straddles_total _ _ _

/-! ## `snap_rect` -/

theorem floor_div_total (n d : I64) : snap.floor_div n d ⦃ _ => True ⦄ := by
  unfold snap.floor_div
  simp only [lift, Std.bind_ok]
  repeat' split
  all_goals simp [WP.spec_ok]

theorem snap_total (c : I32) (r : snap.Ratio) : snap.snap c r ⦃ _ => True ⦄ := by
  unfold snap.snap
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (floor_div_total _ _)
  intro q _
  apply WP.spec_mono (narrow_spec q)
  intro _ _
  trivial

/-- `snap_rect` returns for every rectangle, inverted or not, and every ratio. -/
theorem snap_rect_total (rect : geom.Rect) (r : snap.Ratio) :
    snap.snap_rect rect r ⦃ _ => True ⦄ := by
  unfold snap.snap_rect
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  repeat' split
  all_goals simp [WP.spec_ok]

/-- What comes of any rectangle: the near edges snapped, and each far edge snapped unless that
would put it before the near one. So the result is never inverted. -/
theorem snap_rect_any_spec (rect : geom.Rect) (r : snap.Ratio) (v : Valid r) :
    snap.snap_rect rect r ⦃ s =>
      s.x0.val = pixelOf r rect.x0 ∧ s.y0.val = pixelOf r rect.y0 ∧
      s.x1.val = max (pixelOf r rect.x0) (pixelOf r rect.x1) ∧
      s.y1.val = max (pixelOf r rect.y0) (pixelOf r rect.y1) ⦄ := by
  unfold snap.snap_rect
  apply WP.spec_bind (snap_spec rect.x0 r v)
  intro x0 h0
  apply WP.spec_bind (snap_spec rect.y0 r v)
  intro y0 h1
  apply WP.spec_bind (snap_spec rect.x1 r v)
  intro x1 h2
  apply WP.spec_bind (snap_spec rect.y1 r v)
  intro y1 h3
  unfold pixelOf
  have ix : ∀ {a b : I32}, a < b → a.val < b.val := fun h => by scalar_tac
  have iy : ∀ {a b : I32}, ¬a < b → b.val ≤ a.val := fun h => by scalar_tac
  by_cases hx : x1 < x0 <;> by_cases hy : y1 < y0
  all_goals
    simp only [hx, hy, ite_true, ite_false, Std.bind_ok, WP.spec_ok]
    first
      | have a := ix hx
      | have a := iy hx
    first
      | have b := ix hy
      | have b := iy hy
    refine ⟨h0, h1, ?_, ?_⟩ <;> omega

end Tympan.Kernel
