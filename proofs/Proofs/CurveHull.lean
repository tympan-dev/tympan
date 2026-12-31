import Aeneas
import Extracted.TympanKernel
import Proofs.Geom
import Proofs.Std

/-!
# The hull of a piece returns

What admission needs to know of `control_hull_ink` and `curve_in_rect`, before anything is known
of the piece: that they return. What they say is in `Curve.lean`.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

theorem curve_lesser_i32_spec (a b : I32) :
    curve.lesser_i32 a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold curve.lesser_i32
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem curve_greater_i32_spec (a b : I32) :
    curve.greater_i32 a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold curve.greater_i32
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem control_hull_ink_total (piece : curve.CurvePiece) :
    curve.control_hull_ink piece ⦃ _ => True ⦄ := by
  unfold curve.control_hull_ink
  apply WP.spec_bind (Pₘ := fun _ => True)
  · cases piece.kind with
    | Line =>
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      simp [WP.spec_ok]
    | Quad ctrl =>
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      simp [WP.spec_ok]
    | Cubic c1 c2 =>
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
      simp [WP.spec_ok]
  · rintro ⟨_, _, _, _⟩ _
    simp [lift, Std.bind_ok, WP.spec_ok]

theorem curve_in_rect_total (piece : curve.CurvePiece) (outer : geom.Rect) :
    curve.curve_in_rect piece outer ⦃ _ => True ⦄ := by
  unfold curve.curve_in_rect
  apply WP.spec_bind (control_hull_ink_total piece)
  intro r _
  exact WP.spec_mono (contains_spec outer r) (fun _ _ => trivial)

end Tympan.Kernel
