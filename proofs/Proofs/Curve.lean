import Proofs.CurveGeom
import Proofs.Total

/-!
# Certified curve geometry (`tympan_kernel::curve`)

Total and exact specifications plus rational soundness theorems for every public function in
`crates/tympan-kernel/src/curve.rs`:

- `quad_err_1d`, `cubic_err_1d`, `wang_err` (outward-rounded Wang-Trisection `L_∞` flatness)
- `control_hull_ink`, `curve_in_rect` (Bernstein convex-hull containment)
- `curve_meets_rect_gap`, `curve_meets_rect` (conservative swept-curve vs rectangle clearance)
- `pieces_meet_gap`, `pieces_meet` (4-axis Minkowski/Helly SAT between two swept curves)
- `transverse_crossing` (exact `i128` 30-degree transverse chord cone)
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-! ## Curve admissibility and rational lift -/

/-- All control points of `piece` lie within `COORD_LIMIT` (`2^27`) and its stroke half-width is
within `[0, 2^20]`. -/
def PieceAdmissible (piece : curve.CurvePiece) : Prop :=
  PointInRange piece.p0 ∧ PointInRange piece.p3 ∧
  0 ≤ piece.half.val ∧ piece.half.val ≤ 1048576 ∧
  match piece.kind with
  | .Line => True
  | .Quad ctrl => PointInRange ctrl
  | .Cubic c1 c2 => PointInRange c1 ∧ PointInRange c2

/-- Lift an integer `CurvePiece` to a pure rational `CurveGeom.PieceQ`. -/
def pieceToQ (piece : curve.CurvePiece) : CurveGeom.PieceQ :=
  { p0x := piece.p0.x.val
    p0y := piece.p0.y.val
    p3x := piece.p3.x.val
    p3y := piece.p3.y.val
    kind := match piece.kind with
      | .Line => .line
      | .Quad ctrl => .quad ctrl.x.val ctrl.y.val
      | .Cubic c1 c2 => .cubic c1.x.val c1.y.val c2.x.val c2.y.val
    half := piece.half.val }

/-- `(x, y)` lies in the swept half-width square of `piece` at some `t ∈ [0, 1]`. -/
def BezierSweeps (piece : curve.CurvePiece) (x y : ℚ) : Prop :=
  ∃ t : ℚ, CurveGeom.BezierSweeps (pieceToQ piece) t x y

/-- `(x, y)` is strictly within `gap` of rectangle `r` on both axes. -/
def NearbyGap (r : geom.Rect) (gap : Int) (x y : ℚ) : Prop :=
  (r.x0.val : ℚ) - gap < x ∧ x < r.x1.val + gap ∧
  (r.y0.val : ℚ) - gap < y ∧ y < r.y1.val + gap

/-- Outward-rounded integer division by 4 on non-negative inputs (`0` on non-positive inputs). -/
def ceilDiv4 (v : Int) : Int := if v ≤ 0 then 0 else (v + 3) / 4

/-- Exact 1D integer quadratic flatness bound `ceil(|2*ctrl - a - b| / 4)`. -/
def quadErr1D (a ctrl b : Int) : Int := ceilDiv4 |2 * ctrl - a - b|

/-- Exact 1D integer cubic flatness bound
`ceil(max(|3*c1 - 2*a - b|, |3*c2 - a - 2*b|) / 4)`. -/
def cubicErr1D (a c1 c2 b : Int) : Int :=
  ceilDiv4 (max |3 * c1 - 2 * a - b| |3 * c2 - a - 2 * b|)

/-- Integer control-point bounding box coordinates of `piece` (before adding `half`). -/
def pieceMinX (piece : curve.CurvePiece) : Int :=
  match piece.kind with
  | .Line => min piece.p0.x.val piece.p3.x.val
  | .Quad ctrl => min (min piece.p0.x.val piece.p3.x.val) ctrl.x.val
  | .Cubic c1 c2 => min (min piece.p0.x.val piece.p3.x.val) (min c1.x.val c2.x.val)

def pieceMaxX (piece : curve.CurvePiece) : Int :=
  match piece.kind with
  | .Line => max piece.p0.x.val piece.p3.x.val
  | .Quad ctrl => max (max piece.p0.x.val piece.p3.x.val) ctrl.x.val
  | .Cubic c1 c2 => max (max piece.p0.x.val piece.p3.x.val) (max c1.x.val c2.x.val)

def pieceMinY (piece : curve.CurvePiece) : Int :=
  match piece.kind with
  | .Line => min piece.p0.y.val piece.p3.y.val
  | .Quad ctrl => min (min piece.p0.y.val piece.p3.y.val) ctrl.y.val
  | .Cubic c1 c2 => min (min piece.p0.y.val piece.p3.y.val) (min c1.y.val c2.y.val)

def pieceMaxY (piece : curve.CurvePiece) : Int :=
  match piece.kind with
  | .Line => max piece.p0.y.val piece.p3.y.val
  | .Quad ctrl => max (max piece.p0.y.val piece.p3.y.val) ctrl.y.val
  | .Cubic c1 c2 => max (max piece.p0.y.val piece.p3.y.val) (max c1.y.val c2.y.val)

theorem ceilDiv4_ge_rat {v : Int} (hv : 0 ≤ v) : (v : ℚ) / 4 ≤ (ceilDiv4 v : ℚ) := by
  unfold ceilDiv4
  split
  · have : v = 0 := by omega
    subst this; simp
  · have hmul : v ≤ 4 * ((v + 3) / 4) := by omega
    have hq : (v : ℚ) ≤ 4 * (((v + 3) / 4 : Int) : ℚ) := by exact_mod_cast hmul
    linarith

theorem int_abs_le {x b : Int} (h1 : -b ≤ x) (h2 : x ≤ b) : |x| ≤ b :=
  abs_le.mpr ⟨h1, h2⟩

/-! ## Low-level helpers -/

theorem curve_lesser_i32_spec (a b : I32) :
    curve.lesser_i32 a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold curve.lesser_i32
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem curve_greater_i32_spec (a b : I32) :
    curve.greater_i32 a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold curve.greater_i32
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem curve_lesser_i64_spec (a b : I64) :
    curve.lesser_i64 a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold curve.lesser_i64
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem curve_greater_i64_spec (a b : I64) :
    curve.greater_i64 a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold curve.greater_i64
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem curve_abs_i64_total (v : I64) : curve.abs_i64 v ⦃ _ => True ⦄ := by
  unfold curve.abs_i64
  split <;> simp [WP.spec_ok]

theorem curve_abs_i64_spec (v : I64) (hv : -9223372036854775807 ≤ v.val) :
    curve.abs_i64 v ⦃ r => r.val = |v.val| ⦄ := by
  unfold curve.abs_i64
  have zero : (0#i64).val = 0 := by simp
  split
  · have hlt : v.val < 0 := by scalar_tac
    have htop : v.val ≤ 9223372036854775807 := by scalar_tac
    simp only [WP.spec_ok]
    rw [i64_sat_sub 0#i64 v (by omega) (by omega), zero, abs_of_neg hlt]
    omega
  · have hge : 0 ≤ v.val := by scalar_tac
    simp only [WP.spec_ok]
    rw [abs_of_nonneg hge]

theorem curve_ceil_div4_total (v : I64) : curve.ceil_div4 v ⦃ _ => True ⦄ := by
  unfold curve.ceil_div4
  split
  · simp [WP.spec_ok]
  · simp only [lift, Std.bind_ok]
    apply WP.spec_bind (floor_div_total _ _)
    intro q _
    exact WP.spec_mono (narrow_spec q) (fun _ _ => trivial)

theorem curve_ceil_div4_spec (v : I64) (hv : v.val ≤ 8000000000) :
    curve.ceil_div4 v ⦃ r => r.val = ceilDiv4 v.val ⦄ := by
  unfold curve.ceil_div4 ceilDiv4
  have three : (3#i64).val = 3 := by simp
  have four : (4#i64).val = 4 := by simp
  split
  · have hle : v.val ≤ 0 := by scalar_tac
    simp [WP.spec_ok, hle]
  · have hpos : 0 < v.val := by scalar_tac
    simp only [lift, Std.bind_ok]
    have hadd : (core.num.I64.saturating_add v 3#i64).val = v.val + 3 := by
      rw [i64_sat_add v 3#i64 (by omega) (by omega), three]
    apply WP.spec_bind (floor_div_spec _ 4#i64 (by omega))
    intro q hq
    rw [hadd, four] at hq
    apply WP.spec_mono (narrow_spec q)
    intro r hr
    rw [hr, hq, ite_eq_right_iff.mpr (fun h => absurd h (by omega))]
    unfold clamp; omega

/-! ## `quad_err_1d`, `cubic_err_1d`, and `wang_err` -/

theorem quad_err_1d_total (a ctrl b : I32) :
    curve.quad_err_1d a ctrl b ⦃ _ => True ⦄ := by
  unfold curve.quad_err_1d
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (curve_abs_i64_total _)
  intro _ _
  exact curve_ceil_div4_total _

theorem quad_err_1d_spec (a ctrl b : I32)
    (ha : Admissible a.val) (hc : Admissible ctrl.val) (hb : Admissible b.val) :
    curve.quad_err_1d a ctrl b ⦃ r => r.val = quadErr1D a.val ctrl.val b.val ∧
      0 ≤ r.val ∧ r.val ≤ limit ⦄ := by
  unfold Admissible limit at ha hc hb
  unfold curve.quad_err_1d quadErr1D
  have two : (2#i64).val = 2 := by simp
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_spec _ 2#i64 (by simp only [i64_of_i32, two]; omega)
    (by simp only [i64_of_i32, two]; omega))
  intro twice htwice
  simp only [i64_of_i32, two] at htwice
  have h1 : (core.num.I64.saturating_sub twice (core.convert.num.FromI64I32.from a)).val =
      2 * ctrl.val - a.val := by
    rw [i64_sat_sub _ _ (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega)]
    simp only [i64_of_i32]; omega
  have h2 : (core.num.I64.saturating_sub
      (core.num.I64.saturating_sub twice (core.convert.num.FromI64I32.from a))
      (core.convert.num.FromI64I32.from b)).val = 2 * ctrl.val - a.val - b.val := by
    rw [i64_sat_sub _ _ (by rw [h1, i64_of_i32]; omega) (by rw [h1, i64_of_i32]; omega),
      h1, i64_of_i32]
  apply WP.spec_bind (curve_abs_i64_spec _ (by rw [h2]; omega))
  intro ab hab
  rw [h2] at hab
  have hab_nn : 0 ≤ ab.val := by rw [hab]; exact abs_nonneg _
  have hab_le : ab.val ≤ 536870912 := by
    rw [hab]; exact int_abs_le (by omega) (by omega)
  apply WP.spec_mono (curve_ceil_div4_spec ab (by omega))
  intro r hr
  rw [hr, hab]
  refine ⟨rfl, ?_, ?_⟩
  · unfold ceilDiv4; split <;> omega
  · unfold ceilDiv4 limit; split <;> omega

theorem cubic_err_1d_total (a c1 c2 b : I32) :
    curve.cubic_err_1d a c1 c2 b ⦃ _ => True ⦄ := by
  unfold curve.cubic_err_1d
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (curve_abs_i64_total _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (curve_abs_i64_total _); intro _ _
  apply WP.spec_bind (curve_greater_i64_spec _ _); intro _ _
  exact curve_ceil_div4_total _

theorem cubic_err_1d_spec (a c1 c2 b : I32)
    (ha : Admissible a.val) (hc1 : Admissible c1.val)
    (hc2 : Admissible c2.val) (hb : Admissible b.val) :
    curve.cubic_err_1d a c1 c2 b ⦃ r => r.val = cubicErr1D a.val c1.val c2.val b.val ∧
      0 ≤ r.val ∧ r.val ≤ 201326592 ⦄ := by
  unfold Admissible limit at ha hc1 hc2 hb
  unfold curve.cubic_err_1d cubicErr1D
  have two : (2#i64).val = 2 := by simp
  have three : (3#i64).val = 3 := by simp
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_spec _ 3#i64 (by simp only [i64_of_i32, three]; omega)
    (by simp only [i64_of_i32, three]; omega))
  intro t1 ht1
  simp only [i64_of_i32, three] at ht1
  apply WP.spec_bind (times_spec _ 2#i64 (by simp only [i64_of_i32, two]; omega)
    (by simp only [i64_of_i32, two]; omega))
  intro t2 ht2
  simp only [i64_of_i32, two] at ht2
  have s1 : (core.num.I64.saturating_sub t1 t2).val = 3 * c1.val - 2 * a.val := by
    rw [i64_sat_sub _ _ (by omega) (by omega)]; omega
  have s2 : (core.num.I64.saturating_sub (core.num.I64.saturating_sub t1 t2)
      (core.convert.num.FromI64I32.from b)).val = 3 * c1.val - 2 * a.val - b.val := by
    rw [i64_sat_sub _ _ (by rw [s1, i64_of_i32]; omega) (by rw [s1, i64_of_i32]; omega),
      s1, i64_of_i32]
  apply WP.spec_bind (curve_abs_i64_spec _ (by rw [s2]; omega))
  intro v1 hv1
  rw [s2] at hv1
  apply WP.spec_bind (times_spec _ 3#i64 (by simp only [i64_of_i32, three]; omega)
    (by simp only [i64_of_i32, three]; omega))
  intro t3 ht3
  simp only [i64_of_i32, three] at ht3
  have s3 : (core.num.I64.saturating_sub t3 (core.convert.num.FromI64I32.from a)).val =
      3 * c2.val - a.val := by
    rw [i64_sat_sub _ _ (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega)]
    simp only [i64_of_i32]; omega
  apply WP.spec_bind (times_spec _ 2#i64 (by simp only [i64_of_i32, two]; omega)
    (by simp only [i64_of_i32, two]; omega))
  intro t4 ht4
  simp only [i64_of_i32, two] at ht4
  have s4 : (core.num.I64.saturating_sub
      (core.num.I64.saturating_sub t3 (core.convert.num.FromI64I32.from a)) t4).val =
      3 * c2.val - a.val - 2 * b.val := by
    rw [i64_sat_sub _ _ (by rw [s3]; omega) (by rw [s3]; omega), s3]; omega
  apply WP.spec_bind (curve_abs_i64_spec _ (by rw [s4]; omega))
  intro v2 hv2
  rw [s4] at hv2
  apply WP.spec_bind (curve_greater_i64_spec v1 v2)
  intro g hg
  have hv1_le : v1.val ≤ 805306368 := by rw [hv1]; exact int_abs_le (by omega) (by omega)
  have hv2_le : v2.val ≤ 805306368 := by rw [hv2]; exact int_abs_le (by omega) (by omega)
  have hg_le : g.val ≤ 805306368 := by rw [hg]; omega
  apply WP.spec_mono (curve_ceil_div4_spec g (by omega))
  intro r hr
  rw [hr, hg, hv1, hv2]
  refine ⟨rfl, ?_, ?_⟩
  · unfold ceilDiv4; split <;> omega
  · unfold ceilDiv4; split <;> omega

theorem wang_err_total (piece : curve.CurvePiece) :
    curve.wang_err piece ⦃ _ => True ⦄ := by
  unfold curve.wang_err
  cases piece.kind with
  | Line => simp [WP.spec_ok]
  | Quad ctrl =>
    apply WP.spec_bind (quad_err_1d_total _ _ _); intro _ _
    apply WP.spec_bind (quad_err_1d_total _ _ _); intro _ _
    simp [WP.spec_ok]
  | Cubic c1 c2 =>
    apply WP.spec_bind (cubic_err_1d_total _ _ _ _); intro _ _
    apply WP.spec_bind (cubic_err_1d_total _ _ _ _); intro _ _
    simp [WP.spec_ok]

/-- Exact integer specification and rational upper-bound property for `wang_err`. -/
theorem wang_err_spec (piece : curve.CurvePiece) (hp : PieceAdmissible piece) :
    curve.wang_err piece ⦃ e =>
      0 ≤ e.x.val ∧ e.x.val ≤ 201326592 ∧
      0 ≤ e.y.val ∧ e.y.val ≤ 201326592 ∧
      CurveGeom.errX (pieceToQ piece) ≤ (e.x.val : ℚ) ∧
      CurveGeom.errY (pieceToQ piece) ≤ (e.y.val : ℚ) ∧
      (match piece.kind with
        | .Line => e.x.val = 0 ∧ e.y.val = 0
        | .Quad ctrl =>
            e.x.val = quadErr1D piece.p0.x.val ctrl.x.val piece.p3.x.val ∧
            e.y.val = quadErr1D piece.p0.y.val ctrl.y.val piece.p3.y.val
        | .Cubic c1 c2 =>
            e.x.val = cubicErr1D piece.p0.x.val c1.x.val c2.x.val piece.p3.x.val ∧
            e.y.val = cubicErr1D piece.p0.y.val c1.y.val c2.y.val piece.p3.y.val) ⦄ := by
  obtain ⟨hp0, hp3, _, _, hk⟩ := hp
  unfold PointInRange InRange at hp0 hp3
  dsimp only at hp0 hp3
  unfold curve.wang_err
  cases hkind : piece.kind with
  | Line =>
    simp only [WP.spec_ok, pieceToQ, CurveGeom.errX, CurveGeom.errY, hkind]
    refine ⟨by simp, by simp, by simp, by simp, by simp, by simp, by simp, by simp⟩
  | Quad ctrl =>
    rw [hkind] at hk
    unfold PointInRange InRange at hk
    dsimp only at hk
    apply WP.spec_bind (quad_err_1d_spec _ _ _ hp0.1 hk.1 hp3.1)
    intro ex ⟨hex, hex0, hex1⟩
    apply WP.spec_bind (quad_err_1d_spec _ _ _ hp0.2.1 hk.2.1 hp3.2.1)
    intro ey ⟨hey, hey0, hey1⟩
    simp only [WP.spec_ok, pieceToQ, CurveGeom.errX, CurveGeom.errY, hkind]
    unfold limit at hex1 hey1
    refine ⟨hex0, by omega, hey0, by omega, ?_, ?_, hex, hey⟩
    · rw [hex]; unfold quadErr1D
      have h := ceilDiv4_ge_rat (abs_nonneg (2 * ctrl.x.val - piece.p0.x.val - piece.p3.x.val))
      exact_mod_cast h
    · rw [hey]; unfold quadErr1D
      have h := ceilDiv4_ge_rat (abs_nonneg (2 * ctrl.y.val - piece.p0.y.val - piece.p3.y.val))
      exact_mod_cast h
  | Cubic c1 c2 =>
    rw [hkind] at hk
    obtain ⟨hc1, hc2⟩ := hk
    unfold PointInRange InRange at hc1 hc2
    dsimp only at hc1 hc2
    apply WP.spec_bind (cubic_err_1d_spec _ _ _ _ hp0.1 hc1.1 hc2.1 hp3.1)
    intro ex ⟨hex, hex0, hex1⟩
    apply WP.spec_bind (cubic_err_1d_spec _ _ _ _ hp0.2.1 hc1.2.1 hc2.2.1 hp3.2.1)
    intro ey ⟨hey, hey0, hey1⟩
    simp only [WP.spec_ok, pieceToQ, CurveGeom.errX, CurveGeom.errY, hkind]
    refine ⟨hex0, hex1, hey0, hey1, ?_, ?_, hex, hey⟩
    · rw [hex]; unfold cubicErr1D
      have hnn : 0 ≤ max |3 * c1.x.val - 2 * piece.p0.x.val - piece.p3.x.val|
          |3 * c2.x.val - piece.p0.x.val - 2 * piece.p3.x.val| :=
        le_trans (abs_nonneg _) (le_max_left _ _)
      have h := ceilDiv4_ge_rat hnn
      exact_mod_cast h
    · rw [hey]; unfold cubicErr1D
      have hnn : 0 ≤ max |3 * c1.y.val - 2 * piece.p0.y.val - piece.p3.y.val|
          |3 * c2.y.val - piece.p0.y.val - 2 * piece.p3.y.val| :=
        le_trans (abs_nonneg _) (le_max_left _ _)
      have h := ceilDiv4_ge_rat hnn
      exact_mod_cast h

/-! ## `control_hull_ink` and `curve_in_rect` -/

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

theorem control_hull_ink_spec (piece : curve.CurvePiece) (hp : PieceAdmissible piece) :
    curve.control_hull_ink piece ⦃ h =>
      h.x0.val = pieceMinX piece - piece.half.val ∧
      h.y0.val = pieceMinY piece - piece.half.val ∧
      h.x1.val = pieceMaxX piece + piece.half.val ∧
      h.y1.val = pieceMaxY piece + piece.half.val ∧
      -135266304 ≤ h.x0.val ∧ h.x0.val ≤ 135266304 ∧
      -135266304 ≤ h.y0.val ∧ h.y0.val ≤ 135266304 ∧
      -135266304 ≤ h.x1.val ∧ h.x1.val ≤ 135266304 ∧
      -135266304 ≤ h.y1.val ∧ h.y1.val ≤ 135266304 ⦄ := by
  obtain ⟨hp0, hp3, hh0, hh1, hk⟩ := hp
  unfold PointInRange InRange Admissible limit at hp0 hp3
  dsimp only at hp0 hp3
  unfold curve.control_hull_ink
  apply WP.spec_bind (Pₘ := fun (q : I32 × I32 × I32 × I32) =>
    q.1.val = pieceMinX piece ∧ q.2.1.val = pieceMaxX piece ∧
    q.2.2.1.val = pieceMinY piece ∧ q.2.2.2.val = pieceMaxY piece ∧
    -134217728 ≤ q.1.val ∧ q.1.val ≤ 134217728 ∧
    -134217728 ≤ q.2.1.val ∧ q.2.1.val ≤ 134217728 ∧
    -134217728 ≤ q.2.2.1.val ∧ q.2.2.1.val ≤ 134217728 ∧
    -134217728 ≤ q.2.2.2.val ∧ q.2.2.2.val ≤ 134217728)
  · cases hkind : piece.kind with
    | Line =>
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i hi
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i1 hi1
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i2 hi2
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i3 hi3
      simp only [WP.spec_ok, pieceMinX, pieceMaxX, pieceMinY, pieceMaxY, hkind]
      omega
    | Quad ctrl =>
      rw [hkind] at hk
      unfold PointInRange InRange Admissible limit at hk; dsimp only at hk
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i hi
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i1 hi1
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i2 hi2
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i3 hi3
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i4 hi4
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i5 hi5
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i6 hi6
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i7 hi7
      simp only [WP.spec_ok, pieceMinX, pieceMaxX, pieceMinY, pieceMaxY, hkind]
      omega
    | Cubic c1 c2 =>
      rw [hkind] at hk
      obtain ⟨hc1, hc2⟩ := hk
      unfold PointInRange InRange Admissible limit at hc1 hc2; dsimp only at hc1 hc2
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i hi
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i1 hi1
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i2 hi2
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i3 hi3
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i4 hi4
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i5 hi5
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i6 hi6
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i7 hi7
      apply WP.spec_bind (curve_lesser_i32_spec _ _); intro i8 hi8
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i9 hi9
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i10 hi10
      apply WP.spec_bind (curve_greater_i32_spec _ _); intro i11 hi11
      simp only [WP.spec_ok, pieceMinX, pieceMaxX, pieceMinY, pieceMaxY, hkind]
      omega
  · rintro ⟨lo_x, hi_x, lo_y, hi_y⟩ hq
    dsimp only at hq
    simp only [lift, Std.bind_ok]
    change (ok ({ x0 := _, y0 := _, x1 := _, y1 := _ } : geom.Rect)) ⦃ _ => _ ⦄
    simp only [WP.spec_ok]
    rw [saturating_sub_val, saturating_sub_val, i32_sat_add, i32_sat_add]
    unfold clamp
    omega

theorem piece_hull_eq_rat (piece : curve.CurvePiece) :
    (pieceMinX piece : ℚ) = CurveGeom.hullMinX (pieceToQ piece) ∧
    (pieceMaxX piece : ℚ) = CurveGeom.hullMaxX (pieceToQ piece) ∧
    (pieceMinY piece : ℚ) = CurveGeom.hullMinY (pieceToQ piece) ∧
    (pieceMaxY piece : ℚ) = CurveGeom.hullMaxY (pieceToQ piece) := by
  cases h : piece.kind <;>
    simp only [pieceMinX, pieceMaxX, pieceMinY, pieceMaxY,
      CurveGeom.hullMinX, CurveGeom.hullMaxX, CurveGeom.hullMinY, CurveGeom.hullMaxY,
      pieceToQ, h, Int.cast_min, Int.cast_max, and_self]

theorem pieceToQ_fields (piece : curve.CurvePiece) :
    (pieceToQ piece).p0x = (piece.p0.x.val : ℚ) ∧
    (pieceToQ piece).p0y = (piece.p0.y.val : ℚ) ∧
    (pieceToQ piece).p3x = (piece.p3.x.val : ℚ) ∧
    (pieceToQ piece).p3y = (piece.p3.y.val : ℚ) ∧
    (pieceToQ piece).half = (piece.half.val : ℚ) :=
  ⟨rfl, rfl, rfl, rfl, rfl⟩

theorem curve_in_rect_total (piece : curve.CurvePiece) (outer : geom.Rect) :
    curve.curve_in_rect piece outer ⦃ _ => True ⦄ := by
  unfold curve.curve_in_rect
  apply WP.spec_bind (control_hull_ink_total piece)
  intro r _
  exact WP.spec_mono (contains_spec outer r) (fun _ _ => trivial)

theorem curve_in_rect_spec (piece : curve.CurvePiece) (outer : geom.Rect)
    (hp : PieceAdmissible piece) :
    curve.curve_in_rect piece outer ⦃ b =>
      b = true ↔
        outer.x0.val ≤ pieceMinX piece - piece.half.val ∧
        outer.y0.val ≤ pieceMinY piece - piece.half.val ∧
        pieceMaxX piece + piece.half.val ≤ outer.x1.val ∧
        pieceMaxY piece + piece.half.val ≤ outer.y1.val ⦄ := by
  unfold curve.curve_in_rect
  apply WP.spec_bind (control_hull_ink_spec piece hp)
  intro h hh
  apply WP.spec_mono (contains_spec outer h)
  intro b hb
  rw [hb]; unfold Within
  rw [hh.1, hh.2.1, hh.2.2.1, hh.2.2.2.1]

/-- Soundness of `curve_in_rect`: if it returns `true`, every rational point of `BezierSweeps`
lies inside `outer`. -/
theorem curve_in_rect_sound (piece : curve.CurvePiece) (outer : geom.Rect)
    (hp : PieceAdmissible piece) :
    curve.curve_in_rect piece outer ⦃ b =>
      b = true → ∀ x y : ℚ, BezierSweeps piece x y →
        (outer.x0.val : ℚ) ≤ x ∧ x ≤ outer.x1.val ∧
        (outer.y0.val : ℚ) ≤ y ∧ y ≤ outer.y1.val ⦄ := by
  apply WP.spec_mono (curve_in_rect_spec piece outer hp)
  intro b hb htrue x y ⟨t, ht⟩
  obtain ⟨hx0, hy0, hx1, hy1⟩ := hb.mp htrue
  obtain ⟨hmx0, hmx1, hmy0, hmy1⟩ := CurveGeom.bezier_in_control_hull (pieceToQ piece) t x y ht
  obtain ⟨eq_minx, eq_maxx, eq_miny, eq_maxy⟩ := piece_hull_eq_rat piece
  have hhalf : (pieceToQ piece).half = (piece.half.val : ℚ) := rfl
  rw [hhalf] at hmx0 hmx1 hmy0 hmy1
  have qx0 : (outer.x0.val : ℚ) ≤ CurveGeom.hullMinX (pieceToQ piece) - piece.half.val := by
    rw [← eq_minx]; exact_mod_cast hx0
  have qy0 : (outer.y0.val : ℚ) ≤ CurveGeom.hullMinY (pieceToQ piece) - piece.half.val := by
    rw [← eq_miny]; exact_mod_cast hy0
  have qx1 : CurveGeom.hullMaxX (pieceToQ piece) + piece.half.val ≤ (outer.x1.val : ℚ) := by
    rw [← eq_maxx]; exact_mod_cast hx1
  have qy1 : CurveGeom.hullMaxY (pieceToQ piece) + piece.half.val ≤ (outer.y1.val : ℚ) := by
    rw [← eq_maxy]; exact_mod_cast hy1
  exact ⟨by linarith, by linarith, by linarith, by linarith⟩

/-! ## `curve_meets_rect_gap` and `curve_meets_rect` -/

theorem curve_side_i64_total (a b : geom.Point) (x y : I64) :
    curve.side_i64 a b x y ⦃ _ => True ⦄ := by
  unfold curve.side_i64
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  simp [WP.spec_ok]

theorem curve_side_i64_spec (a b : geom.Point) (x y : I64)
    (ha : PointInRange a) (hb : PointInRange b)
    (hx : -1073741824 ≤ x.val ∧ x.val ≤ 1073741824)
    (hy : -1073741824 ≤ y.val ∧ y.val ≤ 1073741824) :
    curve.side_i64 a b x y ⦃ r => r.val =
      (b.x.val - a.x.val) * (y.val - a.y.val) - (b.y.val - a.y.val) * (x.val - a.x.val) ⦄ := by
  unfold PointInRange InRange Admissible limit at ha hb
  dsimp only at ha hb
  unfold curve.side_i64
  simp only [lift, Std.bind_ok]
  have hdx : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from b.x)
      (core.convert.num.FromI64I32.from a.x)).val = b.x.val - a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hdy : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from b.y)
      (core.convert.num.FromI64I32.from a.y)).val = b.y.val - a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hv : (core.num.I64.saturating_sub y (core.convert.num.FromI64I32.from a.y)).val =
      y.val - a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hu : (core.num.I64.saturating_sub x (core.convert.num.FromI64I32.from a.x)).val =
      x.val - a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have one := mul_bound (a := b.x.val - a.x.val) (b := y.val - a.y.val)
    (m := 268435456) (n := 1207959552) (by omega) (by omega) (by omega) (by omega)
  have two := mul_bound (a := b.y.val - a.y.val) (b := x.val - a.x.val)
    (m := 268435456) (n := 1207959552) (by omega) (by omega) (by omega) (by omega)
  apply WP.spec_bind (times_spec _ _ (by rw [hdx, hv]; omega) (by rw [hdx, hv]; omega))
  intro p hp
  apply WP.spec_bind (times_spec _ _ (by rw [hdy, hu]; omega) (by rw [hdy, hu]; omega))
  intro q hq
  rw [hdx, hv] at hp
  rw [hdy, hu] at hq
  simp only [WP.spec_ok]
  rw [i64_sat_sub] <;> omega

theorem curve_any_pos_spec (a b c d : I64) :
    curve.any_pos a b c d ⦃ r => (r = true ↔ 0 < a.val ∨ 0 < b.val ∨ 0 < c.val ∨ 0 < d.val) ⦄ := by
  unfold curve.any_pos
  repeat' split
  all_goals simp only [WP.spec_ok, decide_eq_true_eq, true_iff]
  all_goals scalar_tac

theorem curve_any_neg_spec (a b c d : I64) :
    curve.any_neg a b c d ⦃ r => (r = true ↔ a.val < 0 ∨ b.val < 0 ∨ c.val < 0 ∨ d.val < 0) ⦄ := by
  unfold curve.any_neg
  repeat' split
  all_goals simp only [WP.spec_ok, decide_eq_true_eq, true_iff]
  all_goals scalar_tac

theorem curve_straddles_total (a b : geom.Point) (r : curve.Wide) :
    curve.straddles a b r ⦃ _ => True ⦄ := by
  unfold curve.straddles
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_any_pos_spec _ _ _ _); intro _ _
  split
  · exact WP.spec_mono (curve_any_neg_spec _ _ _ _) (fun _ _ => trivial)
  · simp [WP.spec_ok]

theorem curve_spans_spec (a b : I32) (low high : I64) :
    curve.spans a b low high ⦃ r => (r = true ↔
      low.val < max a.val b.val ∧ min a.val b.val < high.val) ⦄ := by
  unfold curve.spans
  apply WP.spec_bind (curve_greater_i32_spec a b)
  intro g hg
  simp only [lift, Std.bind_ok]
  split
  · have h' : low.val < max a.val b.val := by
      have : low.val < (core.convert.num.FromI64I32.from g).val := by scalar_tac
      rw [i64_of_i32] at this; omega
    apply WP.spec_bind (curve_lesser_i32_spec a b)
    intro l hl
    simp only [WP.spec_ok, decide_eq_true_eq]
    have e : (core.convert.num.FromI64I32.from l).val = min a.val b.val := by
      rw [i64_of_i32, hl]
    constructor
    · intro t; exact ⟨h', by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    have : (core.convert.num.FromI64I32.from g).val ≤ low.val := by scalar_tac
    rw [i64_of_i32] at this; omega

theorem curve_is_chord_point_spec (piece : curve.CurvePiece) :
    curve.is_chord_point piece ⦃ r =>
      (r = true ↔ piece.p0.x.val = piece.p3.x.val ∧ piece.p0.y.val = piece.p3.y.val) ⦄ := by
  unfold curve.is_chord_point
  split
  · simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t; scalar_tac

theorem curve_hull_near_rect_total (hull target : geom.Rect) (gap : I64) :
    curve.hull_near_rect hull target gap ⦃ _ => True ⦄ := by
  unfold curve.hull_near_rect
  simp only [lift, Std.bind_ok]
  repeat' split
  all_goals simp [WP.spec_ok]

theorem curve_hull_near_rect_spec (hull target : geom.Rect) (gap : I64)
    (hg0 : -1073741824 ≤ gap.val) (hg1 : gap.val ≤ 1073741824) :
    curve.hull_near_rect hull target gap ⦃ b =>
      b = true ↔
        target.x0.val < hull.x1.val + gap.val ∧ hull.x0.val - gap.val < target.x1.val ∧
        target.y0.val < hull.y1.val + gap.val ∧ hull.y0.val - gap.val < target.y1.val ⦄ := by
  unfold curve.hull_near_rect
  simp only [lift, Std.bind_ok]
  have bx0 : -2147483648 ≤ hull.x0.val ∧ hull.x0.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have by0 : -2147483648 ≤ hull.y0.val ∧ hull.y0.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have bx1 : -2147483648 ≤ hull.x1.val ∧ hull.x1.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have by1 : -2147483648 ≤ hull.y1.val ∧ hull.y1.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have hx1a : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.x1) gap).val =
      hull.x1.val + gap.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hx0s : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.x0) gap).val =
      hull.x0.val - gap.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hy1a : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.y1) gap).val =
      hull.y1.val + gap.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hy0s : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.y0) gap).val =
      hull.y0.val - gap.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  split
  · split
    · split
      · simp only [WP.spec_ok, decide_eq_true_eq]
        have h1 : target.x0.val < hull.x1.val + gap.val := by
          have : (core.convert.num.FromI64I32.from target.x0).val <
            (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.x1) gap).val := by
            scalar_tac
          rw [i64_of_i32, hx1a] at this; exact this
        have h2 : hull.x0.val - gap.val < target.x1.val := by
          have : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.x0) gap).val <
            (core.convert.num.FromI64I32.from target.x1).val := by scalar_tac
          rw [i64_of_i32, hx0s] at this; exact this
        have h3 : target.y0.val < hull.y1.val + gap.val := by
          have : (core.convert.num.FromI64I32.from target.y0).val <
            (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.y1) gap).val := by
            scalar_tac
          rw [i64_of_i32, hy1a] at this; exact this
        constructor
        · intro h4
          have : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.y0) gap).val <
            (core.convert.num.FromI64I32.from target.y1).val := by scalar_tac
          rw [i64_of_i32, hy0s] at this
          exact ⟨h1, h2, h3, this⟩
        · rintro ⟨_, _, _, h4⟩
          have : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.y0) gap).val <
            (core.convert.num.FromI64I32.from target.y1).val := by rw [i64_of_i32, hy0s]; exact h4
          scalar_tac
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨_, _, h3, _⟩
        have : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.y1) gap).val ≤
          (core.convert.num.FromI64I32.from target.y0).val := by scalar_tac
        rw [i64_of_i32, hy1a] at this; omega
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨_, h2, _, _⟩
      have : (core.convert.num.FromI64I32.from target.x1).val ≤
        (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from hull.x0) gap).val := by
        scalar_tac
      rw [i64_of_i32, hx0s] at this; omega
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨h1, _, _, _⟩
    have : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from hull.x1) gap).val ≤
      (core.convert.num.FromI64I32.from target.x0).val := by scalar_tac
    rw [i64_of_i32, hx1a] at this; omega

/-- `curve_meets_rect_gap` returns for every piece, target rectangle, and gap. -/
theorem curve_meets_rect_gap_total (piece : curve.CurvePiece) (target : geom.Rect) (gap : I32) :
    curve.curve_meets_rect_gap piece target gap ⦃ _ => True ⦄ := by
  unfold curve.curve_meets_rect_gap
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  apply WP.spec_bind (control_hull_ink_total piece); intro hull _
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (curve_hull_near_rect_total hull target _); intro b _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (wang_err_total piece); intro err _
  apply WP.spec_bind (curve_spans_spec _ _ _ _); intro b1 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (curve_spans_spec _ _ _ _); intro b2 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (curve_is_chord_point_spec piece); intro b3 _
  split
  · simp [WP.spec_ok]
  · exact curve_straddles_total _ _ _

/-- Soundness of `curve_meets_rect_gap`: if it returns `false` on admitted inputs, no rational
point of `BezierSweeps piece` is strictly within `gap` on both axes of a non-empty `target`. -/
theorem curve_meets_rect_gap_sound (piece : curve.CurvePiece) (target : geom.Rect) (gap : I32)
    (hp : PieceAdmissible piece) (ht : InRange target)
    (hg0 : 0 ≤ gap.val) (hg1 : gap.val ≤ limit) :
    curve.curve_meets_rect_gap piece target gap ⦃ m =>
      m = false → target.x0.val < target.x1.val → target.y0.val < target.y1.val →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap target gap.val x y ⦄ := by
  have hp0 := hp.1
  have hp3 := hp.2.1
  have hh0 := hp.2.2.1
  have hh1 := hp.2.2.2.1
  unfold InRange Admissible limit at ht
  unfold limit at hg1
  unfold curve.curve_meets_rect_gap
  split
  · simp only [WP.spec_ok]
    intro _ hx; scalar_tac
  split
  · simp only [WP.spec_ok]
    intro _ _ hy; scalar_tac
  have htx : target.x0.val < target.x1.val := by scalar_tac
  have hty : target.y0.val < target.y1.val := by scalar_tac
  apply WP.spec_bind (control_hull_ink_spec piece hp)
  intro hull hhull
  simp only [lift, Std.bind_ok]
  set gap64 := core.convert.num.FromI64I32.from gap with hgap64
  have hgapv : gap64.val = gap.val := by rw [hgap64, i64_of_i32]
  apply WP.spec_bind (curve_hull_near_rect_spec hull target gap64 (by omega) (by omega))
  intro bnear hbnear
  split
  swap
  · simp only [WP.spec_ok]
    intro _ _ _ x y ⟨t, ht_sw⟩ ⟨nx0, nx1, ny0, ny1⟩
    obtain ⟨hmx0, hmx1, hmy0, hmy1⟩ := CurveGeom.bezier_in_control_hull (pieceToQ piece) t x y ht_sw
    obtain ⟨eq_minx, eq_maxx, eq_miny, eq_maxy⟩ := piece_hull_eq_rat piece
    have hhalf : (pieceToQ piece).half = (piece.half.val : ℚ) := rfl
    rw [hhalf] at hmx0 hmx1 hmy0 hmy1
    have qx0 : (hull.x0.val : ℚ) ≤ x := by
      rw [hhull.1]; push_cast; rw [eq_minx]; exact hmx0
    have qx1 : x ≤ (hull.x1.val : ℚ) := by
      rw [hhull.2.2.1]; push_cast; rw [eq_maxx]; exact hmx1
    have qy0 : (hull.y0.val : ℚ) ≤ y := by
      rw [hhull.2.1]; push_cast; rw [eq_miny]; exact hmy0
    have qy1 : y ≤ (hull.y1.val : ℚ) := by
      rw [hhull.2.2.2.1]; push_cast; rw [eq_maxy]; exact hmy1
    have hnear_int : target.x0.val < hull.x1.val + gap64.val ∧
        hull.x0.val - gap64.val < target.x1.val ∧
        target.y0.val < hull.y1.val + gap64.val ∧
        hull.y0.val - gap64.val < target.y1.val := by
      rw [hgapv]
      refine ⟨?_, ?_, ?_, ?_⟩
      · exact_mod_cast (show (target.x0.val : ℚ) < (hull.x1.val : ℚ) + (gap.val : ℚ) by linarith)
      · exact_mod_cast (show (hull.x0.val : ℚ) - (gap.val : ℚ) < (target.x1.val : ℚ) by linarith)
      · exact_mod_cast (show (target.y0.val : ℚ) < (hull.y1.val : ℚ) + (gap.val : ℚ) by linarith)
      · exact_mod_cast (show (hull.y0.val : ℚ) - (gap.val : ℚ) < (target.y1.val : ℚ) by linarith)
    exact absurd (hbnear.mpr hnear_int) (by assumption)
  apply WP.spec_bind (wang_err_spec piece hp)
  intro err ⟨hex0, hex1, hey0, hey1, herrx, herry, _⟩
  set i2 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from piece.half)
    (core.convert.num.FromI64I32.from err.x) with hi2
  set grow_x := core.num.I64.saturating_add i2 gap64 with hgx
  set i5 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from piece.half)
    (core.convert.num.FromI64I32.from err.y) with hi5
  set grow_y := core.num.I64.saturating_add i5 gap64 with hgy
  have hi2v : i2.val = piece.half.val + err.x.val := by
    rw [hi2, i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hgxv : grow_x.val = piece.half.val + err.x.val + gap.val := by
    rw [hgx, i64_sat_add] <;> omega
  have hi5v : i5.val = piece.half.val + err.y.val := by
    rw [hi5, i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hgyv : grow_y.val = piece.half.val + err.y.val + gap.val := by
    rw [hgy, i64_sat_add] <;> omega
  set X0 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from target.x0) grow_x with hX0
  set Y0 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from target.y0) grow_y with hY0
  set X1 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from target.x1) grow_x with hX1
  set Y1 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from target.y1) grow_y with hY1
  have x0v : X0.val = target.x0.val - grow_x.val := by
    rw [hX0, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have y0v : Y0.val = target.y0.val - grow_y.val := by
    rw [hY0, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have x1v : X1.val = target.x1.val + grow_x.val := by
    rw [hX1, i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have y1v : Y1.val = target.y1.val + grow_y.val := by
    rw [hY1, i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  -- If any point of `BezierSweeps piece` is within `gap` of `target`, then the chord meets `(X0, Y0)..(X1, Y1)`.
  have hit_implies_sep : ∀ x y : ℚ, BezierSweeps piece x y → NearbyGap target gap.val x y →
      (X0.val < max piece.p0.x.val piece.p3.x.val ∧ min piece.p0.x.val piece.p3.x.val < X1.val) ∧
      (Y0.val < max piece.p0.y.val piece.p3.y.val ∧ min piece.p0.y.val piece.p3.y.val < Y1.val) ∧
      ((piece.p0.x.val = piece.p3.x.val ∧ piece.p0.y.val = piece.p3.y.val) ∨
        (let side := fun u v : Int => (piece.p3.x.val - piece.p0.x.val) * (v - piece.p0.y.val) -
            (piece.p3.y.val - piece.p0.y.val) * (u - piece.p0.x.val)
         (0 < side X0.val Y0.val ∨ 0 < side X1.val Y0.val ∨ 0 < side X1.val Y1.val ∨
            0 < side X0.val Y1.val) ∧
         (side X0.val Y0.val < 0 ∨ side X1.val Y0.val < 0 ∨ side X1.val Y1.val < 0 ∨
            side X0.val Y1.val < 0))) := by
    intro x y ⟨t, ht_sw⟩ ⟨nx0, nx1, ny0, ny1⟩
    obtain ⟨hcx, hcy⟩ := CurveGeom.bezier_in_swept_chord (pieceToQ piece) t x y ht_sw
    obtain ⟨fp0x, fp0y, fp3x, fp3y, fhalf⟩ := pieceToQ_fields piece
    rw [fp0x, fp3x, fhalf, abs_le] at hcx
    rw [fp0y, fp3y, fhalf, abs_le] at hcy
    have qx0 : (X0.val : ℚ) = target.x0.val - (piece.half.val + err.x.val + gap.val) := by
      rw [x0v, hgxv]; push_cast; ring
    have qy0 : (Y0.val : ℚ) = target.y0.val - (piece.half.val + err.y.val + gap.val) := by
      rw [y0v, hgyv]; push_cast; ring
    have qx1 : (X1.val : ℚ) = target.x1.val + (piece.half.val + err.x.val + gap.val) := by
      rw [x1v, hgxv]; push_cast; ring
    have qy1 : (Y1.val : ℚ) = target.y1.val + (piece.half.val + err.y.val + gap.val) := by
      rw [y1v, hgyv]; push_cast; ring
    have hchx : CurveGeom.chord (piece.p0.x.val : ℚ) piece.p3.x.val t =
        piece.p0.x.val + t * ((piece.p3.x.val : ℚ) - piece.p0.x.val) := by
      unfold CurveGeom.chord; ring
    have hchy : CurveGeom.chord (piece.p0.y.val : ℚ) piece.p3.y.val t =
        piece.p0.y.val + t * ((piece.p3.y.val : ℚ) - piece.p0.y.val) := by
      unfold CurveGeom.chord; ring
    have hhit : Seg.Hit piece.p0.x.val piece.p0.y.val
        ((piece.p3.x.val : ℚ) - piece.p0.x.val) ((piece.p3.y.val : ℚ) - piece.p0.y.val)
        X0.val Y0.val X1.val Y1.val := by
      refine ⟨t, ht_sw.1, ht_sw.2.1, ?_, ?_, ?_, ?_⟩
      · rw [qx0, ← hchx]; linarith
      · rw [qx1, ← hchx]; linarith
      · rw [qy0, ← hchy]; linarith
      · rw [qy1, ← hchy]; linarith
    have hXlt : (X0.val : ℚ) < (X1.val : ℚ) := by exact_mod_cast (show X0.val < X1.val by omega)
    have hYlt : (Y0.val : ℚ) < (Y1.val : ℚ) := by exact_mod_cast (show Y0.val < Y1.val by omega)
    have hsep := (Seg.hit_iff _ _ _ _ _ _ _ _ hXlt hYlt).mp hhit
    have far : ∀ p q : Int, (p : ℚ) + ((q : ℚ) - p) = q := fun p q => by ring
    have zero : ∀ p q : Int, (q : ℚ) - p = 0 ↔ p = q := fun p q => by
      rw [sub_eq_zero, Int.cast_inj, eq_comm]
    unfold Seg.Separated Seg.side at hsep
    simp only [far, zero] at hsep
    exact_mod_cast hsep
  apply WP.spec_bind (curve_spans_spec piece.p0.x piece.p3.x X0 X1)
  intro b1 hb1
  split
  swap
  · simp only [WP.spec_ok]
    intro _ _ _ x y hs hn
    exact absurd (hb1.mpr (hit_implies_sep x y hs hn).1) (by assumption)
  apply WP.spec_bind (curve_spans_spec piece.p0.y piece.p3.y Y0 Y1)
  intro b2 hb2
  split
  swap
  · simp only [WP.spec_ok]
    intro _ _ _ x y hs hn
    exact absurd (hb2.mpr (hit_implies_sep x y hs hn).2.1) (by assumption)
  apply WP.spec_bind (curve_is_chord_point_spec piece)
  intro b3 hb3
  split
  · simp [WP.spec_ok]
  have notpt : ¬(piece.p0.x.val = piece.p3.x.val ∧ piece.p0.y.val = piece.p3.y.val) :=
    fun h => absurd (hb3.mpr h) (by assumption)
  unfold curve.straddles
  have bX0 : -1073741824 ≤ X0.val ∧ X0.val ≤ 1073741824 := by omega
  have bX1 : -1073741824 ≤ X1.val ∧ X1.val ≤ 1073741824 := by omega
  have bY0 : -1073741824 ≤ Y0.val ∧ Y0.val ≤ 1073741824 := by omega
  have bY1 : -1073741824 ≤ Y1.val ∧ Y1.val ≤ 1073741824 := by omega
  apply WP.spec_bind (curve_side_i64_spec _ _ _ _ hp0 hp3 bX0 bY0); intro s0 es0
  apply WP.spec_bind (curve_side_i64_spec _ _ _ _ hp0 hp3 bX1 bY0); intro s1 es1
  apply WP.spec_bind (curve_side_i64_spec _ _ _ _ hp0 hp3 bX1 bY1); intro s2 es2
  apply WP.spec_bind (curve_side_i64_spec _ _ _ _ hp0 hp3 bX0 bY1); intro s3 es3
  apply WP.spec_bind (curve_any_pos_spec s0 s1 s2 s3); intro bpos hbpos
  split
  swap
  · simp only [WP.spec_ok]
    intro _ _ _ x y hs hn
    rcases (hit_implies_sep x y hs hn).2.2 with hpt | ⟨hpos, _⟩
    · exact notpt hpt
    · dsimp only at hpos
      rw [← es0, ← es1, ← es2, ← es3] at hpos
      exact absurd (hbpos.mpr hpos) (by assumption)
  apply WP.spec_mono (curve_any_neg_spec s0 s1 s2 s3)
  intro bneg hbneg hfalse _ _ x y hs hn
  rcases (hit_implies_sep x y hs hn).2.2 with hpt | ⟨_, hneg⟩
  · exact notpt hpt
  · dsimp only at hneg
    rw [← es0, ← es1, ← es2, ← es3] at hneg
    have := hbneg.mpr hneg
    rw [hfalse] at this
    cases this

theorem curve_meets_rect_total (piece : curve.CurvePiece) (target : geom.Rect) :
    curve.curve_meets_rect piece target ⦃ _ => True ⦄ := by
  unfold curve.curve_meets_rect
  exact curve_meets_rect_gap_total piece target INK_GAP

theorem curve_meets_rect_sound (piece : curve.CurvePiece) (target : geom.Rect)
    (hp : PieceAdmissible piece) (ht : InRange target) :
    curve.curve_meets_rect piece target ⦃ m =>
      m = false → target.x0.val < target.x1.val → target.y0.val < target.y1.val →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap target inkGap x y ⦄ := by
  unfold curve.curve_meets_rect
  have hgap : INK_GAP.val = 1024 := by simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]
  apply WP.spec_mono (curve_meets_rect_gap_sound piece target INK_GAP hp ht
    (by omega) (by unfold limit; omega))
  intro m hm hfalse hx hy x y hs
  simpa only [inkGap, hgap] using hm hfalse hx hy x y hs

/-! ## `pieces_meet_gap` and `pieces_meet` -/

theorem curve_axis_overlap_total (a0 a1 b0 b1 : I32) (h : I64) :
    curve.axis_overlap a0 a1 b0 b1 h ⦃ _ => True ⦄ := by
  unfold curve.axis_overlap
  apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
  apply WP.spec_bind (curve_lesser_i32_spec _ _); intro _ _
  apply WP.spec_bind (curve_greater_i32_spec _ _); intro _ _
  split <;> simp [WP.spec_ok]

theorem curve_axis_overlap_spec (a0 a1 b0 b1 : I32) (h : I64)
    (hh0 : 0 ≤ h.val) (hh1 : h.val ≤ 1073741824) :
    curve.axis_overlap a0 a1 b0 b1 h ⦃ r =>
      r = true ↔ min b0.val b1.val < max a0.val a1.val + h.val ∧
        min a0.val a1.val < max b0.val b1.val + h.val ⦄ := by
  unfold curve.axis_overlap
  apply WP.spec_bind (curve_lesser_i32_spec a0 a1); intro ia hia
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (curve_greater_i32_spec a0 a1); intro ja hja
  apply WP.spec_bind (curve_lesser_i32_spec b0 b1); intro ib hib
  apply WP.spec_bind (curve_greater_i32_spec b0 b1); intro jb hjb
  have ba : -2147483648 ≤ ja.val ∧ ja.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have bb : -2147483648 ≤ jb.val ∧ jb.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
  have ha_add : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from ja) h).val =
      max a0.val a1.val + h.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32, hja] <;> omega
  have hb_add : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from jb) h).val =
      max b0.val b1.val + h.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32, hjb] <;> omega
  split
  · have h1 : min b0.val b1.val < max a0.val a1.val + h.val := by
      have : (core.convert.num.FromI64I32.from ib).val <
        (core.num.I64.saturating_add (core.convert.num.FromI64I32.from ja) h).val := by scalar_tac
      rw [i64_of_i32, hib, ha_add] at this; exact this
    simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro h2
      have : (core.convert.num.FromI64I32.from ia).val <
        (core.num.I64.saturating_add (core.convert.num.FromI64I32.from jb) h).val := by scalar_tac
      rw [i64_of_i32, hia, hb_add] at this
      exact ⟨h1, this⟩
    · rintro ⟨_, h2⟩
      have : (core.convert.num.FromI64I32.from ia).val <
        (core.num.I64.saturating_add (core.convert.num.FromI64I32.from jb) h).val := by
        rw [i64_of_i32, hia, hb_add]; exact h2
      scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨h1, _⟩
    have : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from ja) h).val ≤
      (core.convert.num.FromI64I32.from ib).val := by scalar_tac
    rw [i64_of_i32, hib, ha_add] at this; omega

/-- Integer normal-strip predicate matching `curve.normal_overlap`. -/
def NormalOverlapInt (a0 a1 b0 b1 : geom.Point) (hx hy : Int) : Prop :=
  (a1.x.val = a0.x.val ∧ a1.y.val = a0.y.val) ∨
  (min ((a1.x.val - a0.x.val) * (b0.y.val - a0.y.val) -
          (a1.y.val - a0.y.val) * (b0.x.val - a0.x.val))
       ((a1.x.val - a0.x.val) * (b1.y.val - a0.y.val) -
          (a1.y.val - a0.y.val) * (b1.x.val - a0.x.val)) <
      |a1.x.val - a0.x.val| * hy + |a1.y.val - a0.y.val| * hx ∧
   -(|a1.x.val - a0.x.val| * hy + |a1.y.val - a0.y.val| * hx) <
    max ((a1.x.val - a0.x.val) * (b0.y.val - a0.y.val) -
          (a1.y.val - a0.y.val) * (b0.x.val - a0.x.val))
        ((a1.x.val - a0.x.val) * (b1.y.val - a0.y.val) -
          (a1.y.val - a0.y.val) * (b1.x.val - a0.x.val)))

theorem curve_normal_overlap_body_total (a0 a1 b0 b1 : geom.Point) (dx dy hx hy : I64) :
    (do
      let i4 ← curve.abs_i64 dx
      let i5 ← snap.times i4 hy
      let i6 ← curve.abs_i64 dy
      let i7 ← snap.times i6 hx
      let s0 ← curve.side_i64 a0 a1 (core.convert.num.FromI64I32.from b0.x)
        (core.convert.num.FromI64I32.from b0.y)
      let s1 ← curve.side_i64 a0 a1 (core.convert.num.FromI64I32.from b1.x)
        (core.convert.num.FromI64I32.from b1.y)
      let lo ← curve.lesser_i64 s0 s1
      let hi ← curve.greater_i64 s0 s1
      if lo < core.num.I64.saturating_add i5 i7
      then ok (decide (hi > core.num.I64.saturating_sub 0#i64
        (core.num.I64.saturating_add i5 i7)))
      else ok false) ⦃ _ => True ⦄ := by
  apply WP.spec_bind (curve_abs_i64_total _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (curve_abs_i64_total _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_side_i64_total _ _ _ _); intro _ _
  apply WP.spec_bind (curve_lesser_i64_spec _ _); intro _ _
  apply WP.spec_bind (curve_greater_i64_spec _ _); intro _ _
  split <;> simp [WP.spec_ok]

theorem curve_normal_overlap_total (a0 a1 b0 b1 : geom.Point) (hx hy : I64) :
    curve.normal_overlap a0 a1 b0 b1 hx hy ⦃ _ => True ⦄ := by
  unfold curve.normal_overlap
  simp only [lift, Std.bind_ok]
  split
  · split
    · simp [WP.spec_ok]
    · exact curve_normal_overlap_body_total a0 a1 b0 b1 _ _ hx hy
  · exact curve_normal_overlap_body_total a0 a1 b0 b1 _ _ hx hy

theorem curve_normal_overlap_body_spec (a0 a1 b0 b1 : geom.Point) (dx dy hx hy : I64)
    (ha0 : PointInRange a0) (ha1 : PointInRange a1)
    (hb0 : PointInRange b0) (hb1 : PointInRange b1)
    (hdx : dx.val = a1.x.val - a0.x.val) (hdy : dy.val = a1.y.val - a0.y.val)
    (hhx0 : 0 ≤ hx.val) (hhx1 : hx.val ≤ 1073741824)
    (hhy0 : 0 ≤ hy.val) (hhy1 : hy.val ≤ 1073741824) :
    (do
      let i4 ← curve.abs_i64 dx
      let i5 ← snap.times i4 hy
      let i6 ← curve.abs_i64 dy
      let i7 ← snap.times i6 hx
      let s0 ← curve.side_i64 a0 a1 (core.convert.num.FromI64I32.from b0.x)
        (core.convert.num.FromI64I32.from b0.y)
      let s1 ← curve.side_i64 a0 a1 (core.convert.num.FromI64I32.from b1.x)
        (core.convert.num.FromI64I32.from b1.y)
      let lo ← curve.lesser_i64 s0 s1
      let hi ← curve.greater_i64 s0 s1
      if lo < core.num.I64.saturating_add i5 i7
      then ok (decide (hi > core.num.I64.saturating_sub 0#i64
        (core.num.I64.saturating_add i5 i7)))
      else ok false) ⦃ r =>
      r = true ↔
        min ((a1.x.val - a0.x.val) * (b0.y.val - a0.y.val) -
              (a1.y.val - a0.y.val) * (b0.x.val - a0.x.val))
            ((a1.x.val - a0.x.val) * (b1.y.val - a0.y.val) -
              (a1.y.val - a0.y.val) * (b1.x.val - a0.x.val)) <
          |a1.x.val - a0.x.val| * hy.val + |a1.y.val - a0.y.val| * hx.val ∧
        -(|a1.x.val - a0.x.val| * hy.val + |a1.y.val - a0.y.val| * hx.val) <
        max ((a1.x.val - a0.x.val) * (b0.y.val - a0.y.val) -
              (a1.y.val - a0.y.val) * (b0.x.val - a0.x.val))
            ((a1.x.val - a0.x.val) * (b1.y.val - a0.y.val) -
              (a1.y.val - a0.y.val) * (b1.x.val - a0.x.val)) ⦄ := by
  have ha0' := ha0; have ha1' := ha1; have hb0' := hb0; have hb1' := hb1
  unfold PointInRange InRange Admissible limit at ha0' ha1' hb0' hb1'
  dsimp only at ha0' ha1' hb0' hb1'
  have adx_nn : 0 ≤ |dx.val| := abs_nonneg _
  have ady_nn : 0 ≤ |dy.val| := abs_nonneg _
  have adx_b : |dx.val| ≤ 268435456 := by rw [hdx]; exact int_abs_le (by omega) (by omega)
  have ady_b : |dy.val| ≤ 268435456 := by rw [hdy]; exact int_abs_le (by omega) (by omega)
  have p1 := mul_bound (a := |dx.val|) (b := hy.val) (m := 268435456) (n := 1073741824)
    (by omega) adx_b (by omega) hhy1
  have p2 := mul_bound (a := |dy.val|) (b := hx.val) (m := 268435456) (n := 1073741824)
    (by omega) ady_b (by omega) hhx1
  apply WP.spec_bind (curve_abs_i64_spec dx (by omega)); intro adx hadx
  apply WP.spec_bind (times_spec adx hy (by rw [hadx]; omega) (by rw [hadx]; omega)); intro t1 ht1
  apply WP.spec_bind (curve_abs_i64_spec dy (by omega)); intro ady hady
  apply WP.spec_bind (times_spec ady hx (by rw [hady]; omega) (by rw [hady]; omega)); intro t2 ht2
  set rad := core.num.I64.saturating_add t1 t2 with hrad
  have hradv : rad.val = |a1.x.val - a0.x.val| * hy.val + |a1.y.val - a0.y.val| * hx.val := by
    rw [hrad, i64_sat_add]
    · rw [ht1, ht2, hadx, hady, hdx, hdy]
    · rw [ht1, ht2, hadx, hady]; omega
    · rw [ht1, ht2, hadx, hady]; omega
  have hrad_b : -1000000000000000000 ≤ rad.val ∧ rad.val ≤ 1000000000000000000 := by
    rw [hradv, ← hdx, ← hdy]; omega
  apply WP.spec_bind (curve_side_i64_spec a0 a1 _ _ ha0 ha1
    (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega)); intro s0 hs0
  simp only [i64_of_i32] at hs0
  apply WP.spec_bind (curve_side_i64_spec a0 a1 _ _ ha0 ha1
    (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega)); intro s1 hs1
  simp only [i64_of_i32] at hs1
  apply WP.spec_bind (curve_lesser_i64_spec s0 s1); intro lo hlo
  apply WP.spec_bind (curve_greater_i64_spec s0 s1); intro hi hhi
  have zero : (0#i64).val = 0 := by simp
  split
  · have hlt : lo.val < rad.val := by scalar_tac
    have hneg : (core.num.I64.saturating_sub 0#i64 rad).val = -rad.val := by
      rw [i64_sat_sub 0#i64 rad (by omega) (by omega), zero]; omega
    simp only [WP.spec_ok, decide_eq_true_eq]
    rw [← hradv, ← hs0, ← hs1, ← hlo, ← hhi]
    constructor
    · intro hgt
      have : (core.num.I64.saturating_sub 0#i64 rad).val < hi.val := by scalar_tac
      exact ⟨hlt, by omega⟩
    · rintro ⟨_, hgt⟩
      have : (core.num.I64.saturating_sub 0#i64 rad).val < hi.val := by omega
      scalar_tac
  · have hge : rad.val ≤ lo.val := by scalar_tac
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rw [← hradv, ← hs0, ← hs1, ← hlo]
    intro h; omega

theorem curve_normal_overlap_spec (a0 a1 b0 b1 : geom.Point) (hx hy : I64)
    (ha0 : PointInRange a0) (ha1 : PointInRange a1)
    (hb0 : PointInRange b0) (hb1 : PointInRange b1)
    (hhx0 : 0 ≤ hx.val) (hhx1 : hx.val ≤ 1073741824)
    (hhy0 : 0 ≤ hy.val) (hhy1 : hy.val ≤ 1073741824) :
    curve.normal_overlap a0 a1 b0 b1 hx hy ⦃ r =>
      r = true ↔ NormalOverlapInt a0 a1 b0 b1 hx.val hy.val ⦄ := by
  have ha0' := ha0; have ha1' := ha1
  unfold PointInRange InRange Admissible limit at ha0' ha1'
  dsimp only at ha0' ha1'
  unfold curve.normal_overlap NormalOverlapInt
  simp only [lift, Std.bind_ok]
  set dx := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from a1.x)
    (core.convert.num.FromI64I32.from a0.x) with hdx_def
  set dy := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from a1.y)
    (core.convert.num.FromI64I32.from a0.y) with hdy_def
  have hdx : dx.val = a1.x.val - a0.x.val := by
    rw [hdx_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hdy : dy.val = a1.y.val - a0.y.val := by
    rw [hdy_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have zero : (0#i64).val = 0 := by simp
  split
  · have edx : a1.x.val = a0.x.val := by
      have : dx.val = 0 := by scalar_tac
      omega
    split
    · have edy : a1.y.val = a0.y.val := by
        have : dy.val = 0 := by scalar_tac
        omega
      simp [WP.spec_ok, edx, edy]
    · have nedy : a1.y.val ≠ a0.y.val := by
        intro h; apply ‹¬dy = 0#i64›; apply IScalar.eq_of_val_eq; omega
      apply WP.spec_mono (curve_normal_overlap_body_spec a0 a1 b0 b1 dx dy hx hy
        ha0 ha1 hb0 hb1 hdx hdy hhx0 hhx1 hhy0 hhy1)
      intro r hr
      rw [hr]
      exact ⟨Or.inr, fun h => h.elim (fun h' => absurd h'.2 nedy) id⟩
  · have nedx : a1.x.val ≠ a0.x.val := by
      intro h; apply ‹¬dx = 0#i64›; apply IScalar.eq_of_val_eq; omega
    apply WP.spec_mono (curve_normal_overlap_body_spec a0 a1 b0 b1 dx dy hx hy
      ha0 ha1 hb0 hb1 hdx hdy hhx0 hhx1 hhy0 hhy1)
    intro r hr
    rw [hr]
    exact ⟨Or.inr, fun h => h.elim (fun h' => absurd h'.1 nedx) id⟩

/-- Helper connecting close rational chord points to `NormalOverlapInt`. -/
theorem normal_overlap_of_close_chords (a0 a1 b0 b1 : geom.Point) (hx hy : Int) (t1 t2 : ℚ)
    (ht20 : 0 ≤ t2) (ht21 : t2 ≤ 1)
    (hcx : |CurveGeom.chord a0.x.val a1.x.val t1 - CurveGeom.chord b0.x.val b1.x.val t2| < hx)
    (hcy : |CurveGeom.chord a0.y.val a1.y.val t1 - CurveGeom.chord b0.y.val b1.y.val t2| < hy) :
    NormalOverlapInt a0 a1 b0 b1 hx hy := by
  unfold NormalOverlapInt
  by_cases hdeg : a1.x.val = a0.x.val ∧ a1.y.val = a0.y.val
  · exact Or.inl hdeg
  · right
    have hnd : ¬((a1.x.val : ℚ) - a0.x.val = 0 ∧ (a1.y.val : ℚ) - a0.y.val = 0) := by
      rintro ⟨ex, ey⟩
      apply hdeg
      exact ⟨by exact_mod_cast sub_eq_zero.mp ex, by exact_mod_cast sub_eq_zero.mp ey⟩
    have hstrip := CurveGeom.normal_strip_hit
      a0.x.val a0.y.val a1.x.val a1.y.val b0.x.val b0.y.val b1.x.val b1.y.val
      hx hy t1 t2 ht20 ht21 hnd hcx hcy
    dsimp only at hstrip
    exact_mod_cast hstrip

/-- `pieces_meet_gap` returns for every pair of pieces and every gap. -/
theorem pieces_meet_gap_total (first second : curve.CurvePiece) (gap : I32) :
    curve.pieces_meet_gap first second gap ⦃ _ => True ⦄ := by
  unfold curve.pieces_meet_gap
  apply WP.spec_bind (control_hull_ink_total first); intro h1 _
  apply WP.spec_bind (control_hull_ink_total second); intro h2 _
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (curve_hull_near_rect_total h1 h2 _); intro b _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (wang_err_total first); intro _ _
  apply WP.spec_bind (wang_err_total second); intro _ _
  apply WP.spec_bind (curve_axis_overlap_total _ _ _ _ _); intro b1 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (curve_axis_overlap_total _ _ _ _ _); intro b2 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (curve_normal_overlap_total _ _ _ _ _ _); intro b3 _
  split
  · exact curve_normal_overlap_total _ _ _ _ _ _
  · simp [WP.spec_ok]

/-- Helper: if two swept curves have points within `gap`, their control hulls are within `gap`. -/
private theorem pieces_hull_near_of_close (first second : curve.CurvePiece)
    (hull1 hull2 : geom.Rect) (gap : Int)
    (hh1x0 : hull1.x0.val = pieceMinX first - first.half.val)
    (hh1y0 : hull1.y0.val = pieceMinY first - first.half.val)
    (hh1x1 : hull1.x1.val = pieceMaxX first + first.half.val)
    (hh1y1 : hull1.y1.val = pieceMaxY first + first.half.val)
    (hh2x0 : hull2.x0.val = pieceMinX second - second.half.val)
    (hh2y0 : hull2.y0.val = pieceMinY second - second.half.val)
    (hh2x1 : hull2.x1.val = pieceMaxX second + second.half.val)
    (hh2y1 : hull2.y1.val = pieceMaxY second + second.half.val)
    {x1 y1 x2 y2 : ℚ}
    (hs1 : BezierSweeps first x1 y1) (hs2 : BezierSweeps second x2 y2)
    (hdx : |x1 - x2| < gap) (hdy : |y1 - y2| < gap) :
    hull2.x0.val < hull1.x1.val + gap ∧ hull1.x0.val - gap < hull2.x1.val ∧
    hull2.y0.val < hull1.y1.val + gap ∧ hull1.y0.val - gap < hull2.y1.val := by
  obtain ⟨t1, ht1⟩ := hs1
  obtain ⟨t2, ht2⟩ := hs2
  rw [abs_lt] at hdx hdy
  obtain ⟨a0x, a1x, a0y, a1y⟩ := CurveGeom.bezier_in_control_hull (pieceToQ first) t1 x1 y1 ht1
  obtain ⟨b0x, b1x, b0y, b1y⟩ := CurveGeom.bezier_in_control_hull (pieceToQ second) t2 x2 y2 ht2
  obtain ⟨e1mx, e1Mx, e1my, e1My⟩ := piece_hull_eq_rat first
  obtain ⟨e2mx, e2Mx, e2my, e2My⟩ := piece_hull_eq_rat second
  have fh : (pieceToQ first).half = (first.half.val : ℚ) := rfl
  have sh : (pieceToQ second).half = (second.half.val : ℚ) := rfl
  rw [fh] at a0x a1x a0y a1y
  rw [sh] at b0x b1x b0y b1y
  have qa0x : (hull1.x0.val : ℚ) ≤ x1 := by rw [hh1x0]; push_cast; rw [e1mx]; exact a0x
  have qa1x : x1 ≤ (hull1.x1.val : ℚ) := by rw [hh1x1]; push_cast; rw [e1Mx]; exact a1x
  have qa0y : (hull1.y0.val : ℚ) ≤ y1 := by rw [hh1y0]; push_cast; rw [e1my]; exact a0y
  have qa1y : y1 ≤ (hull1.y1.val : ℚ) := by rw [hh1y1]; push_cast; rw [e1My]; exact a1y
  have qb0x : (hull2.x0.val : ℚ) ≤ x2 := by rw [hh2x0]; push_cast; rw [e2mx]; exact b0x
  have qb1x : x2 ≤ (hull2.x1.val : ℚ) := by rw [hh2x1]; push_cast; rw [e2Mx]; exact b1x
  have qb0y : (hull2.y0.val : ℚ) ≤ y2 := by rw [hh2y0]; push_cast; rw [e2my]; exact b0y
  have qb1y : y2 ≤ (hull2.y1.val : ℚ) := by rw [hh2y1]; push_cast; rw [e2My]; exact b1y
  refine ⟨?_, ?_, ?_, ?_⟩
  · exact_mod_cast (show (hull2.x0.val : ℚ) < (hull1.x1.val : ℚ) + (gap : ℚ) by linarith)
  · exact_mod_cast (show (hull1.x0.val : ℚ) - (gap : ℚ) < (hull2.x1.val : ℚ) by linarith)
  · exact_mod_cast (show (hull2.y0.val : ℚ) < (hull1.y1.val : ℚ) + (gap : ℚ) by linarith)
  · exact_mod_cast (show (hull1.y0.val : ℚ) - (gap : ℚ) < (hull2.y1.val : ℚ) by linarith)

/-- Helper: if two swept curves have points within `gap`, their chords have points within
`(hx, hy)`. -/
private theorem pieces_chords_close_of_sweeps (first second : curve.CurvePiece)
    (e1x e1y e2x e2y gap hx hy : Int)
    (her1x : CurveGeom.errX (pieceToQ first) ≤ e1x)
    (her1y : CurveGeom.errY (pieceToQ first) ≤ e1y)
    (her2x : CurveGeom.errX (pieceToQ second) ≤ e2x)
    (her2y : CurveGeom.errY (pieceToQ second) ≤ e2y)
    (hhx : hx = first.half.val + e1x + second.half.val + e2x + gap)
    (hhy : hy = first.half.val + e1y + second.half.val + e2y + gap)
    {x1 y1 x2 y2 : ℚ}
    (hs1 : BezierSweeps first x1 y1) (hs2 : BezierSweeps second x2 y2)
    (hdx : |x1 - x2| < gap) (hdy : |y1 - y2| < gap) :
    ∃ t1 t2 : ℚ, 0 ≤ t1 ∧ t1 ≤ 1 ∧ 0 ≤ t2 ∧ t2 ≤ 1 ∧
      |CurveGeom.chord first.p0.x.val first.p3.x.val t1 -
        CurveGeom.chord second.p0.x.val second.p3.x.val t2| < hx ∧
      |CurveGeom.chord first.p0.y.val first.p3.y.val t1 -
        CurveGeom.chord second.p0.y.val second.p3.y.val t2| < hy := by
  obtain ⟨t1, ht1⟩ := hs1
  obtain ⟨t2, ht2⟩ := hs2
  obtain ⟨c1x, c1y⟩ := CurveGeom.bezier_in_swept_chord (pieceToQ first) t1 x1 y1 ht1
  obtain ⟨c2x, c2y⟩ := CurveGeom.bezier_in_swept_chord (pieceToQ second) t2 x2 y2 ht2
  obtain ⟨f0x, f0y, f3x, f3y, fh⟩ := pieceToQ_fields first
  obtain ⟨s0x, s0y, s3x, s3y, sh⟩ := pieceToQ_fields second
  rw [f0x, f3x, fh] at c1x; rw [f0y, f3y, fh] at c1y
  rw [s0x, s3x, sh] at c2x; rw [s0y, s3y, sh] at c2y
  refine ⟨t1, t2, ht1.1, ht1.2.1, ht2.1, ht2.2.1, ?_, ?_⟩
  · have htri : |CurveGeom.chord first.p0.x.val first.p3.x.val t1 -
        CurveGeom.chord second.p0.x.val second.p3.x.val t2| ≤
        |x1 - CurveGeom.chord first.p0.x.val first.p3.x.val t1| +
        |x1 - x2| +
        |x2 - CurveGeom.chord second.p0.x.val second.p3.x.val t2| := by
      have eq : CurveGeom.chord first.p0.x.val first.p3.x.val t1 -
          CurveGeom.chord second.p0.x.val second.p3.x.val t2 =
          (-(x1 - CurveGeom.chord first.p0.x.val first.p3.x.val t1) + (x1 - x2)) +
          (x2 - CurveGeom.chord second.p0.x.val second.p3.x.val t2) := by ring
      rw [eq]
      have s1 := abs_add_le (-(x1 - CurveGeom.chord first.p0.x.val first.p3.x.val t1) + (x1 - x2))
        (x2 - CurveGeom.chord second.p0.x.val second.p3.x.val t2)
      have s2 := abs_add_le (-(x1 - CurveGeom.chord first.p0.x.val first.p3.x.val t1)) (x1 - x2)
      rw [abs_neg] at s2
      linarith
    have qhx : (hx : ℚ) = first.half.val + e1x + second.half.val + e2x + gap := by
      rw [hhx]; push_cast; ring
    linarith
  · have htri : |CurveGeom.chord first.p0.y.val first.p3.y.val t1 -
        CurveGeom.chord second.p0.y.val second.p3.y.val t2| ≤
        |y1 - CurveGeom.chord first.p0.y.val first.p3.y.val t1| +
        |y1 - y2| +
        |y2 - CurveGeom.chord second.p0.y.val second.p3.y.val t2| := by
      have eq : CurveGeom.chord first.p0.y.val first.p3.y.val t1 -
          CurveGeom.chord second.p0.y.val second.p3.y.val t2 =
          (-(y1 - CurveGeom.chord first.p0.y.val first.p3.y.val t1) + (y1 - y2)) +
          (y2 - CurveGeom.chord second.p0.y.val second.p3.y.val t2) := by ring
      rw [eq]
      have s1 := abs_add_le (-(y1 - CurveGeom.chord first.p0.y.val first.p3.y.val t1) + (y1 - y2))
        (y2 - CurveGeom.chord second.p0.y.val second.p3.y.val t2)
      have s2 := abs_add_le (-(y1 - CurveGeom.chord first.p0.y.val first.p3.y.val t1)) (y1 - y2)
      rw [abs_neg] at s2
      linarith
    have qhy : (hy : ℚ) = first.half.val + e1y + second.half.val + e2y + gap := by
      rw [hhy]; push_cast; ring
    linarith

/-- Helper: 1D chord closeness implies integer axis-interval overlap. -/
private theorem axis_overlap_of_close_chords (a0 a1 b0 b1 h : Int) (t1 t2 : ℚ)
    (ht10 : 0 ≤ t1) (ht11 : t1 ≤ 1) (ht20 : 0 ≤ t2) (ht21 : t2 ≤ 1)
    (hc : |CurveGeom.chord a0 a1 t1 - CurveGeom.chord b0 b1 t2| < h) :
    min b0 b1 < max a0 a1 + h ∧ min a0 a1 < max b0 b1 + h := by
  rw [abs_lt] at hc
  obtain ⟨l1, u1⟩ := CurveGeom.chord_in_hull (a0 : ℚ) a1 t1 ht10 ht11
  obtain ⟨l2, u2⟩ := CurveGeom.chord_in_hull (b0 : ℚ) b1 t2 ht20 ht21
  constructor
  · exact_mod_cast (show min (b0 : ℚ) b1 < max (a0 : ℚ) a1 + h by linarith)
  · exact_mod_cast (show min (a0 : ℚ) a1 < max (b0 : ℚ) b1 + h by linarith)

set_option maxHeartbeats 400000 in
/-- Soundness of `pieces_meet_gap`: if it returns `false` on admitted curve pieces and gap, no
two rational points of `BezierSweeps first` and `BezierSweeps second` are strictly within `gap`
on both axes. -/
theorem pieces_meet_gap_sound (first second : curve.CurvePiece) (gap : I32)
    (h1 : PieceAdmissible first) (h2 : PieceAdmissible second)
    (hg0 : 0 ≤ gap.val) (hg1 : gap.val ≤ limit) :
    curve.pieces_meet_gap first second gap ⦃ m =>
      m = false → ∀ x1 y1 x2 y2 : ℚ,
        BezierSweeps first x1 y1 → BezierSweeps second x2 y2 →
        ¬(|x1 - x2| < gap.val ∧ |y1 - y2| < gap.val) ⦄ := by
  have f_p0 := h1.1; have f_p3 := h1.2.1; have f_h0 := h1.2.2.1; have f_h1 := h1.2.2.2.1
  have s_p0 := h2.1; have s_p3 := h2.2.1; have s_h0 := h2.2.2.1; have s_h1 := h2.2.2.2.1
  unfold limit at hg1
  unfold curve.pieces_meet_gap
  apply WP.spec_bind (control_hull_ink_spec first h1); intro hull1 hhull1
  apply WP.spec_bind (control_hull_ink_spec second h2); intro hull2 hhull2
  simp only [lift, Std.bind_ok]
  have hgapv : (core.convert.num.FromI64I32.from gap).val = gap.val := i64_of_i32 gap
  apply WP.spec_bind (curve_hull_near_rect_spec hull1 hull2 (core.convert.num.FromI64I32.from gap)
    (by omega) (by omega))
  intro bnear hbnear
  split
  swap
  · simp only [WP.spec_ok]
    intro _ x1 y1 x2 y2 hs1 hs2 ⟨hdx, hdy⟩
    have hnear := pieces_hull_near_of_close first second hull1 hull2 gap.val
      hhull1.1 hhull1.2.1 hhull1.2.2.1 hhull1.2.2.2.1
      hhull2.1 hhull2.2.1 hhull2.2.2.1 hhull2.2.2.2.1 hs1 hs2 hdx hdy
    rw [← hgapv] at hnear
    exact absurd (hbnear.mpr hnear) (by assumption)
  apply WP.spec_bind (wang_err_spec first h1)
  intro e1 ⟨he1x0, he1x1, he1y0, he1y1, her1x, her1y, _⟩
  apply WP.spec_bind (wang_err_spec second h2)
  intro e2 ⟨he2x0, he2x1, he2y0, he2y1, her2x, her2y, _⟩
  have hix1v : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
      (core.convert.num.FromI64I32.from e1.x)).val = first.half.val + e1.x.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hix2v : (core.num.I64.saturating_add
      (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
        (core.convert.num.FromI64I32.from e1.x))
      (core.convert.num.FromI64I32.from second.half)).val =
      first.half.val + e1.x.val + second.half.val := by
    rw [i64_sat_add] <;> simp only [hix1v, i64_of_i32] <;> omega
  have hix3v : (core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
          (core.convert.num.FromI64I32.from e1.x))
        (core.convert.num.FromI64I32.from second.half))
      (core.convert.num.FromI64I32.from e2.x)).val =
      first.half.val + e1.x.val + second.half.val + e2.x.val := by
    rw [i64_sat_add] <;> simp only [hix2v, i64_of_i32] <;> omega
  have hhxv : (core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add
          (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
            (core.convert.num.FromI64I32.from e1.x))
          (core.convert.num.FromI64I32.from second.half))
        (core.convert.num.FromI64I32.from e2.x))
      (core.convert.num.FromI64I32.from gap)).val =
      first.half.val + e1.x.val + second.half.val + e2.x.val + gap.val := by
    rw [i64_sat_add] <;> simp only [hix3v, i64_of_i32] <;> omega
  have hiy1v : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
      (core.convert.num.FromI64I32.from e1.y)).val = first.half.val + e1.y.val := by
    rw [i64_sat_add] <;> simp only [i64_of_i32] <;> omega
  have hiy2v : (core.num.I64.saturating_add
      (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
        (core.convert.num.FromI64I32.from e1.y))
      (core.convert.num.FromI64I32.from second.half)).val =
      first.half.val + e1.y.val + second.half.val := by
    rw [i64_sat_add] <;> simp only [hiy1v, i64_of_i32] <;> omega
  have hiy3v : (core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
          (core.convert.num.FromI64I32.from e1.y))
        (core.convert.num.FromI64I32.from second.half))
      (core.convert.num.FromI64I32.from e2.y)).val =
      first.half.val + e1.y.val + second.half.val + e2.y.val := by
    rw [i64_sat_add] <;> simp only [hiy2v, i64_of_i32] <;> omega
  have hhyv : (core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add
          (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
            (core.convert.num.FromI64I32.from e1.y))
          (core.convert.num.FromI64I32.from second.half))
        (core.convert.num.FromI64I32.from e2.y))
      (core.convert.num.FromI64I32.from gap)).val =
      first.half.val + e1.y.val + second.half.val + e2.y.val + gap.val := by
    rw [i64_sat_add] <;> simp only [hiy3v, i64_of_i32] <;> omega
  generalize hx_def : core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add
          (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
            (core.convert.num.FromI64I32.from e1.x))
          (core.convert.num.FromI64I32.from second.half))
        (core.convert.num.FromI64I32.from e2.x))
      (core.convert.num.FromI64I32.from gap) = hx at hhxv ⊢
  generalize hy_def : core.num.I64.saturating_add
      (core.num.I64.saturating_add
        (core.num.I64.saturating_add
          (core.num.I64.saturating_add (core.convert.num.FromI64I32.from first.half)
            (core.convert.num.FromI64I32.from e1.y))
          (core.convert.num.FromI64I32.from second.half))
        (core.convert.num.FromI64I32.from e2.y))
      (core.convert.num.FromI64I32.from gap) = hy at hhyv ⊢
  clear hx_def hy_def hix1v hix2v hix3v hiy1v hiy2v hiy3v
  apply WP.spec_bind (curve_axis_overlap_spec first.p0.x first.p3.x second.p0.x second.p3.x hx
    (by omega) (by omega))
  intro b1 hb1
  split
  swap
  · simp only [WP.spec_ok]
    intro _ x1 y1 x2 y2 hs1 hs2 ⟨hdx, hdy⟩
    obtain ⟨t1, t2, ht10, ht11, ht20, ht21, hcx, _⟩ :=
      pieces_chords_close_of_sweeps first second e1.x.val e1.y.val e2.x.val e2.y.val
        gap.val hx.val hy.val her1x her1y her2x her2y hhxv hhyv hs1 hs2 hdx hdy
    exact absurd (hb1.mpr (axis_overlap_of_close_chords
      first.p0.x.val first.p3.x.val second.p0.x.val second.p3.x.val hx.val t1 t2
      ht10 ht11 ht20 ht21 hcx)) (by assumption)
  apply WP.spec_bind (curve_axis_overlap_spec first.p0.y first.p3.y second.p0.y second.p3.y hy
    (by omega) (by omega))
  intro b2 hb2
  split
  swap
  · simp only [WP.spec_ok]
    intro _ x1 y1 x2 y2 hs1 hs2 ⟨hdx, hdy⟩
    obtain ⟨t1, t2, ht10, ht11, ht20, ht21, _, hcy⟩ :=
      pieces_chords_close_of_sweeps first second e1.x.val e1.y.val e2.x.val e2.y.val
        gap.val hx.val hy.val her1x her1y her2x her2y hhxv hhyv hs1 hs2 hdx hdy
    exact absurd (hb2.mpr (axis_overlap_of_close_chords
      first.p0.y.val first.p3.y.val second.p0.y.val second.p3.y.val hy.val t1 t2
      ht10 ht11 ht20 ht21 hcy)) (by assumption)
  apply WP.spec_bind (curve_normal_overlap_spec first.p0 first.p3 second.p0 second.p3 hx hy
    f_p0 f_p3 s_p0 s_p3 (by omega) (by omega) (by omega) (by omega))
  intro b3 hb3
  split
  swap
  · simp only [WP.spec_ok]
    intro _ x1 y1 x2 y2 hs1 hs2 ⟨hdx, hdy⟩
    obtain ⟨t1, t2, _, _, ht20, ht21, hcx, hcy⟩ :=
      pieces_chords_close_of_sweeps first second e1.x.val e1.y.val e2.x.val e2.y.val
        gap.val hx.val hy.val her1x her1y her2x her2y hhxv hhyv hs1 hs2 hdx hdy
    have hno := normal_overlap_of_close_chords first.p0 first.p3 second.p0 second.p3
      hx.val hy.val t1 t2 ht20 ht21 hcx hcy
    exact absurd (hb3.mpr hno) (by assumption)
  apply WP.spec_mono (curve_normal_overlap_spec second.p0 second.p3 first.p0 first.p3 hx hy
    s_p0 s_p3 f_p0 f_p3 (by omega) (by omega) (by omega) (by omega))
  intro b4 hb4 hfalse x1 y1 x2 y2 hs1 hs2 ⟨hdx, hdy⟩
  obtain ⟨t1, t2, ht10, ht11, _, _, hcx, hcy⟩ :=
    pieces_chords_close_of_sweeps first second e1.x.val e1.y.val e2.x.val e2.y.val
      gap.val hx.val hy.val her1x her1y her2x her2y hhxv hhyv hs1 hs2 hdx hdy
  have hcx' : |CurveGeom.chord second.p0.x.val second.p3.x.val t2 -
      CurveGeom.chord first.p0.x.val first.p3.x.val t1| < hx.val := by rwa [abs_sub_comm]
  have hcy' : |CurveGeom.chord second.p0.y.val second.p3.y.val t2 -
      CurveGeom.chord first.p0.y.val first.p3.y.val t1| < hy.val := by rwa [abs_sub_comm]
  have hno := normal_overlap_of_close_chords second.p0 second.p3 first.p0 first.p3
    hx.val hy.val t2 t1 ht10 ht11 hcx' hcy'
  have := hb4.mpr hno
  rw [hfalse] at this; cases this

theorem pieces_meet_total (first second : curve.CurvePiece) :
    curve.pieces_meet first second ⦃ _ => True ⦄ := by
  unfold curve.pieces_meet
  exact pieces_meet_gap_total first second INK_GAP

theorem pieces_meet_sound (first second : curve.CurvePiece)
    (h1 : PieceAdmissible first) (h2 : PieceAdmissible second) :
    curve.pieces_meet first second ⦃ m =>
      m = false → ∀ x1 y1 x2 y2 : ℚ,
        BezierSweeps first x1 y1 → BezierSweeps second x2 y2 →
        ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap) ⦄ := by
  unfold curve.pieces_meet
  have hgap : INK_GAP.val = 1024 := by simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]
  apply WP.spec_mono (pieces_meet_gap_sound first second INK_GAP h1 h2
    (by omega) (by unfold limit; omega))
  intro m hm hfalse x1 y1 x2 y2 hs1 hs2
  simpa only [inkGap, hgap] using hm hfalse x1 y1 x2 y2 hs1 hs2

/-! ## `transverse_crossing` -/

theorem i128_from_i64 (x : I64) : (core.convert.num.FromI128I64.from x).val = x.val := by
  show (x.bv.signExtend 128).toInt = x.bv.toInt
  exact BitVec.toInt_signExtend_of_le (by decide)

theorem curve_times_i128_total (a b : I128) : curve.times_i128 a b ⦃ _ => True ⦄ := by
  unfold curve.times_i128
  simp only [lift, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem curve_times_i128_spec (a b : I128)
    (low : -170141183460469231731687303715884105728 ≤ a.val * b.val)
    (high : a.val * b.val ≤ 170141183460469231731687303715884105727) :
    curve.times_i128 a b ⦃ p => p.val = a.val * b.val ⦄ := by
  unfold curve.times_i128
  have h := I128.checked_mul_bv_spec a b
  cases e : core.num.checked_mul_IScalar a b with
  | none =>
    rw [e] at h
    exact absurd ⟨by scalar_tac, by scalar_tac⟩ h
  | some z =>
    rw [e] at h
    have e' : I128.checked_mul a b = some z := e
    simp only [lift, Std.bind_ok, e', WP.spec_ok]
    exact h.2.2.1

theorem transverse_body_total (dx1 dy1 dx2 dy2 : I64) :
    (do
      let i8 ← snap.times dx1 dy2
      let i9 ← snap.times dy1 dx2
      let i11 ← snap.times dx1 dx1
      let i12 ← snap.times dy1 dy1
      let i14 ← snap.times dx2 dx2
      let i15 ← snap.times dy2 dy2
      let i17 ← curve.times_i128 (core.convert.num.FromI128I64.from (core.num.I64.saturating_sub i8 i9))
        (core.convert.num.FromI128I64.from (core.num.I64.saturating_sub i8 i9))
      let lhs ← curve.times_i128 i17 4#i128
      let rhs ← curve.times_i128 (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i11 i12))
        (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i14 i15))
      ok (decide (lhs >= rhs))) ⦃ _ => True ⦄ := by
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
  apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
  apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
  simp [WP.spec_ok]

theorem transverse_crossing_total (first second : curve.CurvePiece) :
    curve.transverse_crossing first second ⦃ _ => True ⦄ := by
  unfold curve.transverse_crossing
  simp only [lift, Std.bind_ok]
  split
  · split
    · simp [WP.spec_ok]
    · split
      · split
        · simp [WP.spec_ok]
        · exact transverse_body_total _ _ _ _
      · exact transverse_body_total _ _ _ _
  · split
    · split
      · simp [WP.spec_ok]
      · exact transverse_body_total _ _ _ _
    · exact transverse_body_total _ _ _ _

theorem transverse_body_spec (dx1 dy1 dx2 dy2 : I64)
    (hx1 : -268435456 ≤ dx1.val ∧ dx1.val ≤ 268435456)
    (hy1 : -268435456 ≤ dy1.val ∧ dy1.val ≤ 268435456)
    (hx2 : -268435456 ≤ dx2.val ∧ dx2.val ≤ 268435456)
    (hy2 : -268435456 ≤ dy2.val ∧ dy2.val ≤ 268435456) :
    (do
      let i8 ← snap.times dx1 dy2
      let i9 ← snap.times dy1 dx2
      let i11 ← snap.times dx1 dx1
      let i12 ← snap.times dy1 dy1
      let i14 ← snap.times dx2 dx2
      let i15 ← snap.times dy2 dy2
      let i17 ← curve.times_i128 (core.convert.num.FromI128I64.from (core.num.I64.saturating_sub i8 i9))
        (core.convert.num.FromI128I64.from (core.num.I64.saturating_sub i8 i9))
      let lhs ← curve.times_i128 i17 4#i128
      let rhs ← curve.times_i128 (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i11 i12))
        (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i14 i15))
      ok (decide (lhs >= rhs))) ⦃ b =>
      b = true ↔
        4 * ((dx1.val * dy2.val - dy1.val * dx2.val) * (dx1.val * dy2.val - dy1.val * dx2.val)) ≥
          (dx1.val * dx1.val + dy1.val * dy1.val) * (dx2.val * dx2.val + dy2.val * dy2.val) ⦄ := by
  have b1 := mul_bound hx1.1 hx1.2 hy2.1 hy2.2
  have b2 := mul_bound hy1.1 hy1.2 hx2.1 hx2.2
  have b3 := mul_bound hx1.1 hx1.2 hx1.1 hx1.2
  have b4 := mul_bound hy1.1 hy1.2 hy1.1 hy1.2
  have b5 := mul_bound hx2.1 hx2.2 hx2.1 hx2.2
  have b6 := mul_bound hy2.1 hy2.2 hy2.1 hy2.2
  apply WP.spec_bind (times_spec dx1 dy2 (by omega) (by omega)); intro p1 hp1
  apply WP.spec_bind (times_spec dy1 dx2 (by omega) (by omega)); intro p2 hp2
  apply WP.spec_bind (times_spec dx1 dx1 (by omega) (by omega)); intro p3 hp3
  apply WP.spec_bind (times_spec dy1 dy1 (by omega) (by omega)); intro p4 hp4
  apply WP.spec_bind (times_spec dx2 dx2 (by omega) (by omega)); intro p5 hp5
  apply WP.spec_bind (times_spec dy2 dy2 (by omega) (by omega)); intro p6 hp6
  set c64 := core.num.I64.saturating_sub p1 p2 with hc64
  have hc64v : c64.val = dx1.val * dy2.val - dy1.val * dx2.val := by
    rw [hc64, i64_sat_sub] <;> omega
  set cross := core.convert.num.FromI128I64.from c64 with hcross
  have hcrossv : cross.val = dx1.val * dy2.val - dy1.val * dx2.val := by
    rw [hcross, i128_from_i64, hc64v]
  set n1_64 := core.num.I64.saturating_add p3 p4 with hn1_64
  have hn1_64v : n1_64.val = dx1.val * dx1.val + dy1.val * dy1.val := by
    rw [hn1_64, i64_sat_add] <;> omega
  set n1 := core.convert.num.FromI128I64.from n1_64 with hn1
  have hn1v : n1.val = dx1.val * dx1.val + dy1.val * dy1.val := by
    rw [hn1, i128_from_i64, hn1_64v]
  set n2_64 := core.num.I64.saturating_add p5 p6 with hn2_64
  have hn2_64v : n2_64.val = dx2.val * dx2.val + dy2.val * dy2.val := by
    rw [hn2_64, i64_sat_add] <;> omega
  set n2 := core.convert.num.FromI128I64.from n2_64 with hn2
  have hn2v : n2.val = dx2.val * dx2.val + dy2.val * dy2.val := by
    rw [hn2, i128_from_i64, hn2_64v]
  have bc := mul_bound (a := cross.val) (b := cross.val)
    (m := 144115188075855872) (n := 144115188075855872)
    (by omega) (by omega) (by omega) (by omega)
  have bn := mul_bound (a := n1.val) (b := n2.val)
    (m := 144115188075855872) (n := 144115188075855872)
    (by omega) (by omega) (by omega) (by omega)
  have k4 : (4#i128).val = 4 := by simp
  apply WP.spec_bind (curve_times_i128_spec cross cross (by omega) (by omega)); intro csq hcsq
  apply WP.spec_bind (curve_times_i128_spec csq 4#i128 (by rw [hcsq, k4]; omega)
    (by rw [hcsq, k4]; omega)); intro lhs hlhs
  apply WP.spec_bind (curve_times_i128_spec n1 n2 (by omega) (by omega)); intro rhs hrhs
  simp only [WP.spec_ok, decide_eq_true_eq, ge_iff_le, IScalar.le_equiv]
  rw [hlhs, hcsq, k4, hrhs, hcrossv, hn1v, hn2v]
  have e : (dx1.val * dy2.val - dy1.val * dx2.val) * (dx1.val * dy2.val - dy1.val * dx2.val) * 4 =
      4 * ((dx1.val * dy2.val - dy1.val * dx2.val) * (dx1.val * dy2.val - dy1.val * dx2.val)) := by
    ring
  rw [e]

/-- Exact specification of `transverse_crossing` on admitted chord endpoints: returns `true` iff
both chords are non-degenerate and `4 * (d1 × d2)^2 ≥ ||d1||^2 * ||d2||^2`. -/
theorem transverse_crossing_spec (first second : curve.CurvePiece)
    (h1 : PointInRange first.p0) (h2 : PointInRange first.p3)
    (h3 : PointInRange second.p0) (h4 : PointInRange second.p3) :
    curve.transverse_crossing first second ⦃ b =>
      let dx1 := first.p3.x.val - first.p0.x.val
      let dy1 := first.p3.y.val - first.p0.y.val
      let dx2 := second.p3.x.val - second.p0.x.val
      let dy2 := second.p3.y.val - second.p0.y.val
      let cross := dx1 * dy2 - dy1 * dx2
      let n1 := dx1 * dx1 + dy1 * dy1
      let n2 := dx2 * dx2 + dy2 * dy2
      b = true ↔ ¬(dx1 = 0 ∧ dy1 = 0) ∧ ¬(dx2 = 0 ∧ dy2 = 0) ∧
        4 * (cross * cross) ≥ n1 * n2 ⦄ := by
  unfold PointInRange InRange Admissible limit at h1 h2 h3 h4
  dsimp only at h1 h2 h3 h4
  unfold curve.transverse_crossing
  simp only [lift, Std.bind_ok]
  set dx1 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from first.p3.x)
    (core.convert.num.FromI64I32.from first.p0.x) with hdx1_def
  set dy1 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from first.p3.y)
    (core.convert.num.FromI64I32.from first.p0.y) with hdy1_def
  set dx2 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from second.p3.x)
    (core.convert.num.FromI64I32.from second.p0.x) with hdx2_def
  set dy2 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from second.p3.y)
    (core.convert.num.FromI64I32.from second.p0.y) with hdy2_def
  have ex1 : dx1.val = first.p3.x.val - first.p0.x.val := by
    rw [hdx1_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have ey1 : dy1.val = first.p3.y.val - first.p0.y.val := by
    rw [hdy1_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have ex2 : dx2.val = second.p3.x.val - second.p0.x.val := by
    rw [hdx2_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have ey2 : dy2.val = second.p3.y.val - second.p0.y.val := by
    rw [hdy2_def, i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have zero : (0#i64).val = 0 := by simp
  have body := transverse_body_spec dx1 dy1 dx2 dy2
    (by omega) (by omega) (by omega) (by omega)
  split
  · have hx10 : dx1.val = 0 := by scalar_tac
    split
    · have hy10 : dy1.val = 0 := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨hnd1, _⟩
      exact hnd1 ⟨by omega, by omega⟩
    · have hy1ne : dy1.val ≠ 0 := by
        intro h; apply ‹¬dy1 = 0#i64›; apply IScalar.eq_of_val_eq; omega
      split
      · have hx20 : dx2.val = 0 := by scalar_tac
        split
        · have hy20 : dy2.val = 0 := by scalar_tac
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          rintro ⟨_, hnd2, _⟩
          exact hnd2 ⟨by omega, by omega⟩
        · have hy2ne : dy2.val ≠ 0 := by
            intro h; apply ‹¬dy2 = 0#i64›; apply IScalar.eq_of_val_eq; omega
          apply WP.spec_mono body
          intro b hb
          rw [hb, ex1, ey1, ex2, ey2]
          constructor
          · intro h; exact ⟨fun ⟨_, h'⟩ => hy1ne (by omega), fun ⟨_, h'⟩ => hy2ne (by omega), h⟩
          · rintro ⟨_, _, h⟩; exact h
      · have hx2ne : dx2.val ≠ 0 := by
          intro h; apply ‹¬dx2 = 0#i64›; apply IScalar.eq_of_val_eq; omega
        apply WP.spec_mono body
        intro b hb
        rw [hb, ex1, ey1, ex2, ey2]
        constructor
        · intro h; exact ⟨fun ⟨_, h'⟩ => hy1ne (by omega), fun ⟨h', _⟩ => hx2ne (by omega), h⟩
        · rintro ⟨_, _, h⟩; exact h
  · have hx1ne : dx1.val ≠ 0 := by
      intro h; apply ‹¬dx1 = 0#i64›; apply IScalar.eq_of_val_eq; omega
    split
    · have hx20 : dx2.val = 0 := by scalar_tac
      split
      · have hy20 : dy2.val = 0 := by scalar_tac
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        rintro ⟨_, hnd2, _⟩
        exact hnd2 ⟨by omega, by omega⟩
      · have hy2ne : dy2.val ≠ 0 := by
          intro h; apply ‹¬dy2 = 0#i64›; apply IScalar.eq_of_val_eq; omega
        apply WP.spec_mono body
        intro b hb
        rw [hb, ex1, ey1, ex2, ey2]
        constructor
        · intro h; exact ⟨fun ⟨h', _⟩ => hx1ne (by omega), fun ⟨_, h'⟩ => hy2ne (by omega), h⟩
        · rintro ⟨_, _, h⟩; exact h
    · have hx2ne : dx2.val ≠ 0 := by
        intro h; apply ‹¬dx2 = 0#i64›; apply IScalar.eq_of_val_eq; omega
      apply WP.spec_mono body
      intro b hb
      rw [hb, ex1, ey1, ex2, ey2]
      constructor
      · intro h; exact ⟨fun ⟨h', _⟩ => hx1ne (by omega), fun ⟨h', _⟩ => hx2ne (by omega), h⟩
      · rintro ⟨_, _, h⟩; exact h

end Tympan.Kernel
