import Proofs.Curve
import Mathlib.Tactic.LinearCombination

/-!
# When two pieces cross cleanly (`tympan_kernel::curve::transverse_crossing`)

The kernel compares every leg of the one control polygon with every leg of the other. The
directions at 30 to 150 degrees to one side of a given one are a convex cone, and from any point
of a Bézier piece to any later one leads a sum of its legs with weights that are not negative. So
what holds for the legs holds for every pair of chords of the two pieces, not only for the chords
between their ends: they stand at 30 degrees or more to one another all along
(`transverse_crossing_sound`), and the pieces have one point in common at most
(`crossing_once`).
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-! ## The cone -/

/-- `v` is 30 to 150 degrees from `u`, to the side that the sign `σ` names: `σ (u × v) ≥ 0` and
`sin² ≥ 1/4`. Of a vector without length it says nothing. -/
def SteepTo (σ ux uy vx vy : ℚ) : Prop :=
  0 ≤ σ * (ux * vy - uy * vx) ∧
    (ux * ux + uy * uy) * (vx * vx + vy * vy) ≤
      4 * ((ux * vy - uy * vx) * (ux * vy - uy * vx))

theorem SteepTo.swap {σ ux uy vx vy : ℚ} (h : SteepTo σ ux uy vx vy) : SteepTo (-σ) vx vy ux uy := by
  obtain ⟨h1, h2⟩ := h
  constructor
  · calc (0 : ℚ) ≤ σ * (ux * vy - uy * vx) := h1
      _ = -σ * (vx * uy - vy * ux) := by ring
  · calc (vx * vx + vy * vy) * (ux * ux + uy * uy)
        = (ux * ux + uy * uy) * (vx * vx + vy * vy) := by ring
      _ ≤ _ := h2
      _ = _ := by ring

theorem SteepTo.scale {σ ux uy vx vy : ℚ} (h : SteepTo σ ux uy vx vy) {a : ℚ} (ha : 0 ≤ a) :
    SteepTo σ (a * ux) (a * uy) vx vy := by
  obtain ⟨h1, h2⟩ := h
  constructor
  · calc (0 : ℚ) ≤ a * (σ * (ux * vy - uy * vx)) := mul_nonneg ha h1
      _ = _ := by ring
  · calc _ = a * a * ((ux * ux + uy * uy) * (vx * vx + vy * vy)) := by ring
      _ ≤ a * a * (4 * ((ux * vy - uy * vx) * (ux * vy - uy * vx))) :=
        mul_le_mul_of_nonneg_left h2 (mul_nonneg ha ha)
      _ = _ := by ring

/-- The cone is convex: this is where the angle has to be to one side for both. -/
theorem SteepTo.add {σ ax ay bx b_y vx vy : ℚ} (sign : σ = 1 ∨ σ = -1) (h : SteepTo σ ax ay vx vy)
    (k : SteepTo σ bx b_y vx vy) : SteepTo σ (ax + bx) (ay + b_y) vx vy := by
  obtain ⟨h1, h2⟩ := h
  obtain ⟨k1, k2⟩ := k
  have one : σ * σ = 1 := by rcases sign with rfl | rfl <;> norm_num
  set c := σ * (ax * vy - ay * vx) with hc
  set d := σ * (bx * vy - b_y * vx) with hd
  have ec : (ax * vy - ay * vx) * (ax * vy - ay * vx) = c * c := by
    rw [hc]; linear_combination (-(ax * vy - ay * vx) * (ax * vy - ay * vx)) * one
  have ed : (bx * vy - b_y * vx) * (bx * vy - b_y * vx) = d * d := by
    rw [hd]; linear_combination (-(bx * vy - b_y * vx) * (bx * vy - b_y * vx)) * one
  have ecd : (ax * vy - ay * vx) * (bx * vy - b_y * vx) = c * d := by
    rw [hc, hd]; linear_combination (-(ax * vy - ay * vx) * (bx * vy - b_y * vx)) * one
  rw [ec] at h2
  rw [ed] at k2
  set n := vx * vx + vy * vy with hn
  have n0 : 0 ≤ n := by rw [hn]; nlinarith [mul_self_nonneg vx, mul_self_nonneg vy]
  -- the middle term of the square, by Cauchy and Schwarz
  have dot : (ax * bx + ay * b_y) * n ≤ 4 * (c * d) := by
    have cauchy : ((ax * bx + ay * b_y) * n) * ((ax * bx + ay * b_y) * n) ≤
        (4 * (c * d)) * (4 * (c * d)) := by
      calc ((ax * bx + ay * b_y) * n) * ((ax * bx + ay * b_y) * n)
          = ((ax * bx + ay * b_y) * (ax * bx + ay * b_y)) * (n * n) := by ring
        _ ≤ ((ax * ax + ay * ay) * (bx * bx + b_y * b_y)) * (n * n) := by
            refine mul_le_mul_of_nonneg_right ?_ (mul_nonneg n0 n0)
            nlinarith [mul_self_nonneg (ax * b_y - ay * bx)]
        _ = ((ax * ax + ay * ay) * n) * ((bx * bx + b_y * b_y) * n) := by ring
        _ ≤ (4 * (c * c)) * (4 * (d * d)) := by
            refine mul_le_mul h2 k2 (mul_nonneg ?_ n0) ?_
            · nlinarith [mul_self_nonneg bx, mul_self_nonneg b_y]
            · nlinarith [mul_self_nonneg c]
        _ = _ := by ring
    have right : 0 ≤ 4 * (c * d) := by have := mul_nonneg h1 k1; linarith
    exact le_of_not_gt (fun t => absurd cauchy (not_le.mpr (mul_self_lt_mul_self right t)))
  constructor
  · calc (0 : ℚ) ≤ c + d := add_nonneg h1 k1
      _ = _ := by rw [hc, hd]; ring
  · calc ((ax + bx) * (ax + bx) + (ay + b_y) * (ay + b_y)) * n
        = (ax * ax + ay * ay) * n + (bx * bx + b_y * b_y) * n +
            2 * ((ax * bx + ay * b_y) * n) := by ring
      _ ≤ 4 * (c * c) + 4 * (d * d) + 2 * (4 * (c * d)) := by linarith
      _ = 4 * ((ax * vy - ay * vx) * (ax * vy - ay * vx)) +
            4 * ((bx * vy - b_y * vx) * (bx * vy - b_y * vx)) +
            8 * ((ax * vy - ay * vx) * (bx * vy - b_y * vx)) := by rw [ec, ed, ecd]; ring
      _ = _ := by ring

/-! ## The legs of a piece -/

/-- Leg `i` of the control polygon: `(0, 0)` where the piece has fewer. -/
def legOf (piece : curve.CurvePiece) (i : Nat) : Int × Int :=
  let way := fun (a b : geom.Point) => (b.x.val - a.x.val, b.y.val - a.y.val)
  match piece.kind, i with
  | .Line, 0 => way piece.p0 piece.p3
  | .Line, _ => (0, 0)
  | .Quad c, 0 => way piece.p0 c
  | .Quad c, 1 => way c piece.p3
  | .Quad _, _ => (0, 0)
  | .Cubic c1 _, 0 => way piece.p0 c1
  | .Cubic c1 c2, 1 => way c1 c2
  | .Cubic _ c2, _ => way c2 piece.p3

/-- The point of the piece at `t`. -/
def pointAt (piece : curve.CurvePiece) (t : ℚ) : ℚ × ℚ :=
  (CurveGeom.evalX (pieceToQ piece) t, CurveGeom.evalY (pieceToQ piece) t)

/-- From one point of a piece to a later one leads a sum of its legs with weights that are not
negative. -/
theorem way_of_legs (piece : curve.CurvePiece) {s t : ℚ} (s0 : 0 ≤ s) (st : s ≤ t) (t1 : t ≤ 1) :
    ∃ a b c : ℚ, 0 ≤ a ∧ 0 ≤ b ∧ 0 ≤ c ∧
      (pointAt piece t).1 - (pointAt piece s).1 = a * ((legOf piece 0).1 : ℚ) +
        b * ((legOf piece 1).1 : ℚ) + c * ((legOf piece 2).1 : ℚ) ∧
      (pointAt piece t).2 - (pointAt piece s).2 = a * ((legOf piece 0).2 : ℚ) +
        b * ((legOf piece 1).2 : ℚ) + c * ((legOf piece 2).2 : ℚ) := by
  have d0 : 0 ≤ t - s := by linarith
  have s1 : 0 ≤ 1 - s := by linarith
  have t2 : 0 ≤ 1 - t := by linarith
  have t0 : 0 ≤ t := by linarith
  cases hk : piece.kind with
  | Line =>
    refine ⟨t - s, 0, 0, d0, le_refl _, le_refl _, ?_, ?_⟩ <;>
      simp only [pointAt, CurveGeom.evalX, CurveGeom.evalY, pieceToQ, hk, legOf, CurveGeom.chord] <;>
      push_cast <;> ring
  | Quad c =>
    refine ⟨(t - s) * ((1 - s) + (1 - t)), (t - s) * (s + t), 0,
      mul_nonneg d0 (by linarith), mul_nonneg d0 (by linarith), le_refl _, ?_, ?_⟩ <;>
      simp only [pointAt, CurveGeom.evalX, CurveGeom.evalY, pieceToQ, hk, legOf,
        CurveGeom.quadBez] <;>
      push_cast <;> ring
  | Cubic c1 c2 =>
    refine ⟨(t - s) * ((1 - s) * (1 - s) + (1 - s) * (1 - t) + (1 - t) * (1 - t)),
      (t - s) * (2 * (s * (1 - s)) + 2 * (t * (1 - t)) + s * (1 - t) + t * (1 - s)),
      (t - s) * (s * s + s * t + t * t), mul_nonneg d0 ?_, mul_nonneg d0 ?_, mul_nonneg d0 ?_,
      ?_, ?_⟩
    · have := mul_nonneg s1 s1; have := mul_nonneg s1 t2; have := mul_nonneg t2 t2; linarith
    · have := mul_nonneg s0 s1; have := mul_nonneg t0 t2; have := mul_nonneg s0 t2
      have := mul_nonneg t0 s1; linarith
    · have := mul_nonneg s0 s0; have := mul_nonneg s0 t0; have := mul_nonneg t0 t0; linarith
    all_goals
      simp only [pointAt, CurveGeom.evalX, CurveGeom.evalY, pieceToQ, hk, legOf,
        CurveGeom.cubicBez]
      push_cast
      ring

/-! ## What the kernel decides -/

/-- [`SteepTo`] over whole numbers, as the kernel asks it of two legs. -/
def LegApart (turned : Bool) (u v : Int × Int) : Prop :=
  (if turned then u.1 * v.2 - u.2 * v.1 ≤ 0 else 0 ≤ u.1 * v.2 - u.2 * v.1) ∧
    (u.1 * u.1 + u.2 * u.2) * (v.1 * v.1 + v.2 * v.2) ≤
      4 * ((u.1 * v.2 - u.2 * v.1) * (u.1 * v.2 - u.2 * v.1))

/-- The two pieces cross cleanly: neither ends where it starts, and every leg of the one stands
at 30 degrees or more to every leg of the other, all to one side. -/
def CrossesWell (a b : curve.CurvePiece) : Prop :=
  ¬(a.p3.x.val - a.p0.x.val = 0 ∧ a.p3.y.val - a.p0.y.val = 0) ∧
  ¬(b.p3.x.val - b.p0.x.val = 0 ∧ b.p3.y.val - b.p0.y.val = 0) ∧
  ∃ turned : Bool, ∀ i j : Nat, i < 3 → j < 3 → LegApart turned (legOf a i) (legOf b j)

/-- A difference of two admitted points. -/
def StepIn (v : geom.Point) : Prop :=
  (-268435456 ≤ v.x.val ∧ v.x.val ≤ 268435456) ∧ (-268435456 ≤ v.y.val ∧ v.y.val ≤ 268435456)

theorem step_total (a b : geom.Point) : curve.step a b ⦃ _ => True ⦄ := by
  unfold curve.step; simp [lift, WP.spec_ok]

theorem step_spec (a b : geom.Point) (ha : PointInRange a) (hb : PointInRange b) :
    curve.step a b ⦃ v => (v.x.val, v.y.val) = (b.x.val - a.x.val, b.y.val - a.y.val) ∧
      StepIn v ⦄ := by
  unfold PointInRange InRange Admissible limit at ha hb
  dsimp only at ha hb
  unfold curve.step StepIn
  simp only [lift, Std.bind_ok, WP.spec_ok, Prod.mk.injEq]
  have ex : (core.num.I32.saturating_sub b.x a.x).val = b.x.val - a.x.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have ey : (core.num.I32.saturating_sub b.y a.y).val = b.y.val - a.y.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  rw [ex, ey]; refine ⟨⟨rfl, rfl⟩, ⟨?_, ?_⟩, ?_, ?_⟩ <;> omega

theorem is_still_spec (v : geom.Point) :
    curve.is_still v ⦃ b => (b = true ↔ v.x.val = 0 ∧ v.y.val = 0) ⦄ := by
  unfold curve.is_still
  split
  · simp only [WP.spec_ok, decide_eq_true_eq]; constructor
    · intro h; constructor <;> scalar_tac
    · rintro ⟨_, h⟩; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; rintro ⟨h, _⟩; scalar_tac

theorem piece_leg_total (piece : curve.CurvePiece) (i : Usize) : curve.leg piece i ⦃ _ => True ⦄ := by
  unfold curve.leg
  split <;> split <;> first | exact step_total _ _ | simp [WP.spec_ok]

theorem piece_leg_spec (piece : curve.CurvePiece) (i : Usize) (h : PieceAdmissible piece) :
    curve.leg piece i ⦃ v => (v.x.val, v.y.val) = legOf piece i.val ∧ StepIn v ⦄ := by
  obtain ⟨h0, h3, _, _, inner⟩ := h
  have none : StepIn { x := 0#i32, y := 0#i32 } := by unfold StepIn; simp
  unfold curve.leg
  cases hk : piece.kind with
  | Line =>
    dsimp only
    split
    · rename_i e; rw [e]; simpa only [legOf, hk] using step_spec _ _ h0 h3
    · rename_i n e
      rw [WP.spec_ok]; refine ⟨?_, none⟩
      cases hi : i.val with
      | zero => exact absurd hi (by simpa using e)
      | succ m => simp [legOf, hk]
  | Quad c =>
    rw [hk] at inner
    dsimp only
    split
    · rename_i e; rw [e]; simpa only [legOf, hk] using step_spec _ _ h0 inner
    · rename_i e; rw [e]; simpa only [legOf, hk] using step_spec _ _ inner h3
    · rename_i e1 e2
      rw [WP.spec_ok]; refine ⟨?_, none⟩
      match hi : i.val with
      | 0 => exact absurd hi (by simpa using e1)
      | 1 => exact absurd hi (by simpa using e2)
      | m + 2 => simp [legOf, hk]
  | Cubic c1 c2 =>
    rw [hk] at inner
    dsimp only
    split
    · rename_i e; rw [e]; simpa only [legOf, hk] using step_spec _ _ h0 inner.1
    · rename_i e; rw [e]; simpa only [legOf, hk] using step_spec _ _ inner.1 inner.2
    · rename_i e1 e2
      match hi : i.val with
      | 0 => exact absurd hi (by simpa using e1)
      | 1 => exact absurd hi (by simpa using e2)
      | m + 2 => simpa only [legOf, hk] using step_spec _ _ inner.2 h3

theorem is_apart_total (u v : geom.Point) (turned : Bool) :
    curve.is_apart u v turned ⦃ _ => True ⦄ := by
  unfold curve.is_apart
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  split <;> split
  all_goals first
    | simp only [WP.spec_ok]
    | (apply WP.spec_bind (times_total _ _); intro _ _
       apply WP.spec_bind (times_total _ _); intro _ _
       apply WP.spec_bind (times_total _ _); intro _ _
       apply WP.spec_bind (times_total _ _); intro _ _
       apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
       apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
       apply WP.spec_bind (curve_times_i128_total _ _); intro _ _
       simp only [WP.spec_ok])

/-- The part of `is_apart` after the side is known. -/
theorem wide_enough_spec (cross : I64) (ux uy vx vy : I64)
    (hx1 : -268435456 ≤ ux.val ∧ ux.val ≤ 268435456)
    (hy1 : -268435456 ≤ uy.val ∧ uy.val ≤ 268435456)
    (hx2 : -268435456 ≤ vx.val ∧ vx.val ≤ 268435456)
    (hy2 : -268435456 ≤ vy.val ∧ vy.val ≤ 268435456)
    (hc : cross.val = ux.val * vy.val - uy.val * vx.val) :
    (do
      let i2 ← snap.times ux ux
      let i3 ← snap.times uy uy
      let i5 ← snap.times vx vx
      let i6 ← snap.times vy vy
      let i8 ← curve.times_i128 (core.convert.num.FromI128I64.from cross)
        (core.convert.num.FromI128I64.from cross)
      let lhs ← curve.times_i128 i8 4#i128
      let rhs ← curve.times_i128 (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i2 i3))
        (core.convert.num.FromI128I64.from (core.num.I64.saturating_add i5 i6))
      ok (decide (lhs >= rhs))) ⦃ b => (b = true ↔
        (ux.val * ux.val + uy.val * uy.val) * (vx.val * vx.val + vy.val * vy.val) ≤
        4 * ((ux.val * vy.val - uy.val * vx.val) * (ux.val * vy.val - uy.val * vx.val))) ⦄ := by
  have b1 := mul_bound hx1.1 hx1.2 hy2.1 hy2.2
  have b2 := mul_bound hy1.1 hy1.2 hx2.1 hx2.2
  have b3 := mul_bound hx1.1 hx1.2 hx1.1 hx1.2
  have b4 := mul_bound hy1.1 hy1.2 hy1.1 hy1.2
  have b5 := mul_bound hx2.1 hx2.2 hx2.1 hx2.2
  have b6 := mul_bound hy2.1 hy2.2 hy2.1 hy2.2
  apply WP.spec_bind (times_spec ux ux (by omega) (by omega)); intro p3 hp3
  apply WP.spec_bind (times_spec uy uy (by omega) (by omega)); intro p4 hp4
  apply WP.spec_bind (times_spec vx vx (by omega) (by omega)); intro p5 hp5
  apply WP.spec_bind (times_spec vy vy (by omega) (by omega)); intro p6 hp6
  set c := core.convert.num.FromI128I64.from cross with hcross
  have hcrossv : c.val = ux.val * vy.val - uy.val * vx.val := by
    rw [hcross, i128_from_i64, hc]
  set n1_64 := core.num.I64.saturating_add p3 p4 with hn1_64
  have hn1_64v : n1_64.val = ux.val * ux.val + uy.val * uy.val := by
    rw [hn1_64, i64_sat_add] <;> omega
  set n1 := core.convert.num.FromI128I64.from n1_64 with hn1
  have hn1v : n1.val = ux.val * ux.val + uy.val * uy.val := by rw [hn1, i128_from_i64, hn1_64v]
  set n2_64 := core.num.I64.saturating_add p5 p6 with hn2_64
  have hn2_64v : n2_64.val = vx.val * vx.val + vy.val * vy.val := by
    rw [hn2_64, i64_sat_add] <;> omega
  set n2 := core.convert.num.FromI128I64.from n2_64 with hn2
  have hn2v : n2.val = vx.val * vx.val + vy.val * vy.val := by rw [hn2, i128_from_i64, hn2_64v]
  have bc := mul_bound (a := c.val) (b := c.val)
    (m := 144115188075855872) (n := 144115188075855872)
    (by omega) (by omega) (by omega) (by omega)
  have bn := mul_bound (a := n1.val) (b := n2.val)
    (m := 144115188075855872) (n := 144115188075855872)
    (by omega) (by omega) (by omega) (by omega)
  have k4 : (4#i128).val = 4 := by simp
  apply WP.spec_bind (curve_times_i128_spec c c (by omega) (by omega)); intro csq hcsq
  apply WP.spec_bind (curve_times_i128_spec csq 4#i128 (by rw [hcsq, k4]; omega)
    (by rw [hcsq, k4]; omega)); intro lhs hlhs
  apply WP.spec_bind (curve_times_i128_spec n1 n2 (by omega) (by omega)); intro rhs hrhs
  simp only [WP.spec_ok, decide_eq_true_eq, ge_iff_le, IScalar.le_equiv]
  rw [hlhs, hcsq, k4, hrhs, hcrossv, hn1v, hn2v, mul_comm _ (4 : Int)]

theorem is_apart_spec (u v : geom.Point) (turned : Bool) (hu : StepIn u) (hv : StepIn v) :
    curve.is_apart u v turned
      ⦃ b => (b = true ↔ LegApart turned (u.x.val, u.y.val) (v.x.val, v.y.val)) ⦄ := by
  obtain ⟨hx1, hy1⟩ := hu
  obtain ⟨hx2, hy2⟩ := hv
  have b1 := mul_bound hx1.1 hx1.2 hy2.1 hy2.2
  have b2 := mul_bound hy1.1 hy1.2 hx2.1 hx2.2
  unfold curve.is_apart LegApart
  simp only [lift, Std.bind_ok]
  have eux := i64_of_i32 u.x
  have euy := i64_of_i32 u.y
  have evx := i64_of_i32 v.x
  have evy := i64_of_i32 v.y
  apply WP.spec_bind (times_spec _ _ (by rw [eux, evy]; omega) (by rw [eux, evy]; omega))
  intro p1 hp1
  apply WP.spec_bind (times_spec _ _ (by rw [euy, evx]; omega) (by rw [euy, evx]; omega))
  intro p2 hp2
  rw [eux, evy] at hp1
  rw [euy, evx] at hp2
  have hc : (core.num.I64.saturating_sub p1 p2).val =
      u.x.val * v.y.val - u.y.val * v.x.val := by rw [i64_sat_sub] <;> omega
  have rest := wide_enough_spec (core.num.I64.saturating_sub p1 p2) _ _ _ _
    (by rw [eux]; exact hx1) (by rw [euy]; exact hy1) (by rw [evx]; exact hx2)
    (by rw [evy]; exact hy2) (by rw [hc, eux, euy, evx, evy])
  rw [eux, euy, evx, evy] at rest
  cases turned
  · simp only [Bool.false_eq_true, ite_false]
    split
    · rename_i t
      have : ¬ 0 ≤ u.x.val * v.y.val - u.y.val * v.x.val := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; exact fun h => this h.1
    · rename_i t
      have : 0 ≤ u.x.val * v.y.val - u.y.val * v.x.val := by scalar_tac
      refine WP.spec_mono rest (fun r hr => ?_); rw [hr]; simp only [this, true_and]
  · simp only [ite_true]
    split
    · rename_i t
      have : ¬ u.x.val * v.y.val - u.y.val * v.x.val ≤ 0 := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; exact fun h => this h.1
    · rename_i t
      have : u.x.val * v.y.val - u.y.val * v.x.val ≤ 0 := by scalar_tac
      refine WP.spec_mono rest (fun r hr => ?_); rw [hr]; simp only [this, true_and]

/-- One question asked of three points, one after another. -/
theorem three_spec {l m n : Result geom.Point} {q : geom.Point → Result Bool} {P Q R : Prop}
    (hl : l ⦃ p => q p ⦃ b => (b = true ↔ P) ⦄ ⦄) (hm : m ⦃ p => q p ⦃ b => (b = true ↔ Q) ⦄ ⦄)
    (hn : n ⦃ p => q p ⦃ b => (b = true ↔ R) ⦄ ⦄) :
    (do
      let p ← l
      let b ← q p
      if b = true then do
        let p1 ← m
        let c ← q p1
        if c = true then do
          let p2 ← n
          q p2
        else ok false
      else ok false) ⦃ b => (b = true ↔ P ∧ Q ∧ R) ⦄ := by
  apply WP.spec_bind hl; intro p hp
  apply WP.spec_bind hp; intro b hb
  cases b
  · simp only [Bool.false_eq_true, false_iff] at hb; simp [WP.spec_ok, hb]
  simp only [true_iff] at hb
  apply WP.spec_bind hm; intro p1 hp1
  apply WP.spec_bind hp1; intro c hc
  cases c
  · simp only [Bool.false_eq_true, false_iff] at hc; simp [WP.spec_ok, hc]
  simp only [true_iff] at hc
  apply WP.spec_bind hn; intro p2 hp2
  refine WP.spec_mono hp2 (fun r hr => ?_); rw [hr]; simp [hb, hc]

theorem leg_apart_total (a : curve.CurvePiece) (v : geom.Point) (turned : Bool) :
    curve.leg_apart a v turned ⦃ _ => True ⦄ := by
  unfold curve.leg_apart
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  apply WP.spec_bind (is_apart_total _ _ _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · simp [WP.spec_ok]
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  apply WP.spec_bind (is_apart_total _ _ _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · simp [WP.spec_ok]
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  exact is_apart_total _ _ _

theorem legs_apart_total (a b : curve.CurvePiece) (turned : Bool) :
    curve.legs_apart a b turned ⦃ _ => True ⦄ := by
  unfold curve.legs_apart
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  apply WP.spec_bind (leg_apart_total _ _ _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · simp [WP.spec_ok]
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  apply WP.spec_bind (leg_apart_total _ _ _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · simp [WP.spec_ok]
  apply WP.spec_bind (piece_leg_total _ _); intro _ _
  exact leg_apart_total _ _ _

theorem transverse_crossing_total (first second : curve.CurvePiece) :
    curve.transverse_crossing first second ⦃ _ => True ⦄ := by
  unfold curve.transverse_crossing
  apply WP.spec_bind (step_total _ _); intro _ _
  apply WP.spec_bind (is_still_spec _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (step_total _ _); intro _ _
  apply WP.spec_bind (is_still_spec _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (legs_apart_total _ _ _); intro b _
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · exact legs_apart_total _ _ _
  · simp [WP.spec_ok]

theorem leg_apart_spec (a : curve.CurvePiece) (v : geom.Point) (turned : Bool)
    (ha : PieceAdmissible a) (hv : StepIn v) :
    curve.leg_apart a v turned ⦃ b => (b = true ↔
      ∀ i : Nat, i < 3 → LegApart turned (legOf a i) (v.x.val, v.y.val)) ⦄ := by
  have one : ∀ i : Usize, curve.leg a i ⦃ p => curve.is_apart p v turned
      ⦃ b => (b = true ↔ LegApart turned (legOf a i.val) (v.x.val, v.y.val)) ⦄ ⦄ := by
    intro i
    refine WP.spec_mono (piece_leg_spec a i ha) ?_; rintro p ⟨e, inside⟩
    rw [← e]; exact is_apart_spec p v turned inside hv
  unfold curve.leg_apart
  refine WP.spec_mono (three_spec (q := fun p => curve.is_apart p v turned)
    (one 0#usize) (one 1#usize) (one 2#usize)) (fun r hr => ?_)
  rw [hr]
  constructor
  · rintro ⟨h0, h1, h2⟩ i hi
    match i, hi with
    | 0, _ => exact h0
    | 1, _ => exact h1
    | 2, _ => exact h2
  · intro h; exact ⟨h 0 (by omega), h 1 (by omega), h 2 (by omega)⟩

theorem legs_apart_spec (a b : curve.CurvePiece) (turned : Bool)
    (ha : PieceAdmissible a) (hb : PieceAdmissible b) :
    curve.legs_apart a b turned ⦃ r => (r = true ↔
      ∀ i j : Nat, i < 3 → j < 3 → LegApart turned (legOf a i) (legOf b j)) ⦄ := by
  have one : ∀ j : Usize, curve.leg b j ⦃ p => curve.leg_apart a p turned
      ⦃ r => (r = true ↔ ∀ i : Nat, i < 3 → LegApart turned (legOf a i) (legOf b j.val)) ⦄ ⦄ := by
    intro j
    refine WP.spec_mono (piece_leg_spec b j hb) ?_; rintro p ⟨e, inside⟩
    rw [← e]; exact leg_apart_spec a p turned ha inside
  unfold curve.legs_apart
  refine WP.spec_mono (three_spec (q := fun p => curve.leg_apart a p turned)
    (one 0#usize) (one 1#usize) (one 2#usize)) (fun r hr => ?_)
  rw [hr]
  constructor
  · rintro ⟨h0, h1, h2⟩ i j hi hj
    match j, hj with
    | 0, _ => exact h0 i hi
    | 1, _ => exact h1 i hi
    | 2, _ => exact h2 i hi
  · intro h; exact ⟨fun i hi => h i 0 hi (by omega), fun i hi => h i 1 hi (by omega),
      fun i hi => h i 2 hi (by omega)⟩

/-- `transverse_crossing` decides [`CrossesWell`] on admitted pieces. -/
theorem transverse_crossing_spec (first second : curve.CurvePiece)
    (h1 : PieceAdmissible first) (h2 : PieceAdmissible second) :
    curve.transverse_crossing first second ⦃ b => (b = true ↔ CrossesWell first second) ⦄ := by
  unfold curve.transverse_crossing CrossesWell
  apply WP.spec_bind (step_spec _ _ h1.1 h1.2.1); rintro d ⟨ed, _⟩
  obtain ⟨dx, dy⟩ := Prod.mk.inj ed
  apply WP.spec_bind (is_still_spec d); intro b hb
  rw [dx, dy] at hb
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hb ⊢
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; exact fun h => h.1 hb
  apply WP.spec_bind (step_spec _ _ h2.1 h2.2.1); rintro e ⟨ee, _⟩
  obtain ⟨ex, ey⟩ := Prod.mk.inj ee
  apply WP.spec_bind (is_still_spec e); intro c hc
  rw [ex, ey] at hc
  cases c <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hc ⊢
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]; exact fun h => h.2.1 hc
  apply WP.spec_bind (legs_apart_spec first second false h1 h2); intro l hl
  cases l <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hl ⊢
  · refine WP.spec_mono (legs_apart_spec first second true h1 h2) (fun r hr => ?_)
    rw [hr]
    constructor
    · intro h; exact ⟨hb, hc, true, h⟩
    · rintro ⟨_, _, t, h⟩
      cases t
      · exact absurd h hl
      · exact h
  · simp only [WP.spec_ok, true_iff]; exact ⟨hb, hc, false, hl⟩

/-! ## What it means for the curves -/

/-- Any way along the one piece stands at 30 degrees or more to any way along the other, all to
the side `σ` names. -/
def SteepAllAlong (a b : curve.CurvePiece) : Prop :=
  ∃ σ : ℚ, (σ = 1 ∨ σ = -1) ∧ ∀ s t s' t' : ℚ, 0 ≤ s → s ≤ t → t ≤ 1 → 0 ≤ s' → s' ≤ t' → t' ≤ 1 →
    SteepTo σ ((pointAt a t).1 - (pointAt a s).1) ((pointAt a t).2 - (pointAt a s).2)
      ((pointAt b t').1 - (pointAt b s').1) ((pointAt b t').2 - (pointAt b s').2)

theorem LegApart.toSteep {turned : Bool} {u v : Int × Int} (h : LegApart turned u v) :
    SteepTo (if turned then -1 else 1) u.1 u.2 v.1 v.2 := by
  obtain ⟨h1, h2⟩ := h
  constructor
  · cases turned
    · simp only [Bool.false_eq_true, ite_false] at h1 ⊢
      have : (0 : ℚ) ≤ ((u.1 * v.2 - u.2 * v.1 : Int) : ℚ) := by exact_mod_cast h1
      push_cast at this; linarith
    · simp only [ite_true] at h1 ⊢
      have : ((u.1 * v.2 - u.2 * v.1 : Int) : ℚ) ≤ 0 := by exact_mod_cast h1
      push_cast at this; linarith
  · exact_mod_cast h2

theorem steep_of_legs {a b : curve.CurvePiece} (h : CrossesWell a b) : SteepAllAlong a b := by
  obtain ⟨_, _, turned, legs⟩ := h
  have sign : (if turned then -1 else 1 : ℚ) = 1 ∨ (if turned then -1 else 1 : ℚ) = -1 := by
    cases turned <;> simp
  refine ⟨_, sign, fun s t s' t' s0 st t1 s0' st' t1' => ?_⟩
  obtain ⟨x, y, z, x0, y0, z0, e1, e2⟩ := way_of_legs a s0 st t1
  obtain ⟨x', y', z', x0', y0', z0', e1', e2'⟩ := way_of_legs b s0' st' t1'
  -- first the way along `a` against one leg of `b`, then against the way along `b`
  have row : ∀ j < 3, SteepTo (if turned then -1 else 1)
      ((pointAt a t).1 - (pointAt a s).1) ((pointAt a t).2 - (pointAt a s).2)
      ((legOf b j).1 : ℚ) ((legOf b j).2 : ℚ) := by
    intro j hj
    rw [e1, e2]
    exact (((legs 0 j (by omega) hj).toSteep.scale x0).add sign
      ((legs 1 j (by omega) hj).toSteep.scale y0)).add sign
      ((legs 2 j (by omega) hj).toSteep.scale z0)
  have sign' : -(if turned then -1 else 1 : ℚ) = 1 ∨ -(if turned then -1 else 1 : ℚ) = -1 := by
    cases turned <;> simp
  have := ((((row 0 (by omega)).swap.scale x0').add sign' ((row 1 (by omega)).swap.scale y0')).add
    sign' ((row 2 (by omega)).swap.scale z0')).swap
  rw [neg_neg] at this
  rw [e1', e2']; exact this

/-- `transverse_crossing` said yes: the two pieces stand at 30 degrees or more to one another all
along, and not only between their ends. -/
theorem transverse_crossing_sound (first second : curve.CurvePiece)
    (h1 : PieceAdmissible first) (h2 : PieceAdmissible second) :
    curve.transverse_crossing first second ⦃ b => b = true → SteepAllAlong first second ⦄ :=
  WP.spec_mono (transverse_crossing_spec first second h1 h2)
    (fun _ hr yes => steep_of_legs (hr.mp yes))

/-- Two pieces that cross cleanly have one point in common at most. -/
theorem crossing_once {a b : curve.CurvePiece} (h : SteepAllAlong a b) {s t s' t' : ℚ}
    (s0 : 0 ≤ s) (s1 : s ≤ 1) (t0 : 0 ≤ t) (t1 : t ≤ 1) (s0' : 0 ≤ s') (s1' : s' ≤ 1)
    (t0' : 0 ≤ t') (t1' : t' ≤ 1) (one : pointAt a s = pointAt b s')
    (two : pointAt a t = pointAt b t') : pointAt a s = pointAt a t := by
  obtain ⟨σ, _, steep⟩ := h
  -- a way that is along both, there or back, has no length
  have none : ∀ {x y : ℚ}, (x * x + y * y) * (x * x + y * y) ≤ 0 → x = 0 ∧ y = 0 := by
    intro x y e
    have : x * x + y * y = 0 := mul_self_eq_zero.mp (le_antisymm e (mul_self_nonneg _))
    constructor <;> nlinarith [mul_self_nonneg x, mul_self_nonneg y]
  have both : ∀ {x y u v : ℚ}, SteepTo σ x y u v → (u = x ∧ v = y ∨ u = -x ∧ v = -y) →
      x = 0 ∧ y = 0 := by
    rintro x y u v ⟨_, e⟩ (⟨rfl, rfl⟩ | ⟨rfl, rfl⟩) <;> apply none <;> nlinarith [e]
  have x1 := congrArg Prod.fst one
  have y1 := congrArg Prod.snd one
  have x2 := congrArg Prod.fst two
  have y2 := congrArg Prod.snd two
  rcases le_total s t with l | l <;> rcases le_total s' t' with l' | l'
  · obtain ⟨p, q⟩ := both (steep s t s' t' s0 l t1 s0' l' t1')
      (Or.inl ⟨by linarith, by linarith⟩)
    ext <;> linarith
  · obtain ⟨p, q⟩ := both (steep s t t' s' s0 l t1 t0' l' s1')
      (Or.inr ⟨by linarith, by linarith⟩)
    ext <;> linarith
  · obtain ⟨p, q⟩ := both (steep t s s' t' t0 l s1 s0' l' t1')
      (Or.inr ⟨by linarith, by linarith⟩)
    ext <;> linarith
  · obtain ⟨p, q⟩ := both (steep t s t' s' t0 l s1 t0' l' s1')
      (Or.inl ⟨by linarith, by linarith⟩)
    ext <;> linarith

end Tympan.Kernel
