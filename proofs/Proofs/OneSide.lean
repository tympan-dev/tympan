import Proofs.Curve
import Mathlib.Topology.Connected.Basic
import Mathlib.Topology.Instances.Real.Lemmas
import Mathlib.Topology.Order.IntermediateValue
import Mathlib.Topology.Continuous
import Mathlib.Tactic.ContinuousFunctionalCalculus

/-!
# A line that never meets an outline is on one side of it

The kernel compares points of ink; the ones the theorems of `Curve.lean` are about are rational.
What is inside an outline is a matter of the whole curve, so here the pieces are curves in the
real plane. Two pieces whose rational points keep apart have no real point in common, and a curve
that has no point in common with the outline of a region is all in it or all out of it.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-- One coordinate of a piece at the real `t`. -/
noncomputable def realCoord (kind : CurveGeom.KindQ) (first : Bool) (a b : ℚ) (t : ℝ) : ℝ :=
  match kind with
  | .line => (1 - t) * a + t * b
  | .quad cx cy => (1 - t) ^ 2 * a + 2 * t * (1 - t) * (if first then cx else cy : ℚ) + t ^ 2 * b
  | .cubic c1x c1y c2x c2y =>
      (1 - t) ^ 3 * a + 3 * (1 - t) ^ 2 * t * (if first then c1x else c1y : ℚ) +
        3 * (1 - t) * t ^ 2 * (if first then c2x else c2y : ℚ) + t ^ 3 * b

/-- The point of the piece at the real `t`. -/
noncomputable def realAt (piece : curve.CurvePiece) (t : ℝ) : ℝ × ℝ :=
  let p := pieceToQ piece
  (realCoord p.kind true p.p0x p.p3x t, realCoord p.kind false p.p0y p.p3y t)

theorem realCoord_continuous (kind : CurveGeom.KindQ) (first : Bool) (a b : ℚ) :
    Continuous (realCoord kind first a b) := by
  unfold realCoord
  cases kind <;> dsimp only <;> fun_prop

theorem realAt_continuous (piece : curve.CurvePiece) : Continuous (realAt piece) :=
  (realCoord_continuous _ _ _ _).prodMk (realCoord_continuous _ _ _ _)

theorem realAt_rat (piece : curve.CurvePiece) (q : ℚ) :
    realAt piece q = (((CurveGeom.evalX (pieceToQ piece) q : ℚ) : ℝ),
      ((CurveGeom.evalY (pieceToQ piece) q : ℚ) : ℝ)) := by
  unfold realAt realCoord CurveGeom.evalX CurveGeom.evalY
  dsimp only
  cases (pieceToQ piece).kind <;>
    simp [CurveGeom.chord, CurveGeom.quadBez, CurveGeom.cubicBez]

/-- A point of the plane, as real numbers. -/
noncomputable def realPoint (p : geom.Point) : ℝ × ℝ := (((p.x.val : ℤ) : ℝ), ((p.y.val : ℤ) : ℝ))

theorem realAt_zero (piece : curve.CurvePiece) : realAt piece 0 = realPoint piece.p0 := by
  unfold realAt realCoord realPoint pieceToQ
  dsimp only
  cases piece.kind <;> simp

theorem realAt_one (piece : curve.CurvePiece) : realAt piece 1 = realPoint piece.p3 := by
  unfold realAt realCoord realPoint pieceToQ
  dsimp only
  cases piece.kind <;> simp

/-- Near every parameter there is a rational one, with its point near the other. -/
theorem near_rat (piece : curve.CurvePiece) {t : ℝ} (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    ∃ q : ℚ, 0 ≤ q ∧ q ≤ 1 ∧ dist (realAt piece q) (realAt piece t) < 500 := by
  obtain ⟨δ, hδ, close⟩ := Metric.continuous_iff.mp (realAt_continuous piece) t 500 (by norm_num)
  by_cases e : t = 1
  · subst e
    exact ⟨1, by norm_num, le_rfl, by simp⟩
  · have lt : t < min 1 (t + δ) := lt_min (lt_of_le_of_ne h1 e) (by linarith)
    obtain ⟨q, q1, q2⟩ := exists_rat_btwn lt
    have q3 := lt_of_lt_of_le q2 (min_le_left _ _)
    have q4 := lt_of_lt_of_le q2 (min_le_right _ _)
    refine ⟨q, ?_, ?_, close q ?_⟩
    · have : (0 : ℝ) ≤ q := by linarith
      exact_mod_cast this
    · exact_mod_cast q3.le
    · rw [Real.dist_eq, abs_lt]; constructor <;> linarith

/-- Two pieces whose rational ink keeps a unit apart have no point in common. -/
theorem apart_real {a b : curve.CurvePiece} (ha : 0 ≤ a.half.val) (hb : 0 ≤ b.half.val)
    (h : ∀ x1 y1 x2 y2 : ℚ, BezierSweeps a x1 y1 → BezierSweeps b x2 y2 →
      ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)) {t u : ℝ} (t0 : 0 ≤ t) (t1 : t ≤ 1)
    (u0 : 0 ≤ u) (u1 : u ≤ 1) : realAt a t ≠ realAt b u := by
  intro e
  obtain ⟨q, q0, q1, hq⟩ := near_rat a t0 t1
  obtain ⟨r, r0, r1, hr⟩ := near_rat b u0 u1
  have near : dist (realAt a q) (realAt b r) < 1000 := by
    calc dist (realAt a q) (realAt b r)
        ≤ dist (realAt a q) (realAt a t) + dist (realAt a t) (realAt b r) := dist_triangle _ _ _
      _ < 1000 := by rw [e] at hq ⊢; rw [dist_comm (realAt b u)]; linarith
  rw [realAt_rat, realAt_rat, Prod.dist_eq, max_lt_iff, Real.dist_eq, Real.dist_eq] at near
  obtain ⟨n1, n2⟩ := near
  dsimp only at n1 n2
  have ha' : (0 : ℚ) ≤ (pieceToQ a).half := by
    show (0 : ℚ) ≤ ((a.half.val : ℤ) : ℚ)
    exact_mod_cast ha
  have hb' : (0 : ℚ) ≤ (pieceToQ b).half := by
    show (0 : ℚ) ≤ ((b.half.val : ℤ) : ℚ)
    exact_mod_cast hb
  refine h (CurveGeom.evalX (pieceToQ a) q) (CurveGeom.evalY (pieceToQ a) q)
    (CurveGeom.evalX (pieceToQ b) r) (CurveGeom.evalY (pieceToQ b) r) ⟨q, q0, q1, by simpa using ha', by simpa using ha'⟩
    ⟨r, r0, r1, by simpa using hb', by simpa using hb'⟩ ⟨?_, ?_⟩
  · have m1 : |CurveGeom.evalX (pieceToQ a) q - CurveGeom.evalX (pieceToQ b) r| < 1000 := by
      exact_mod_cast n1
    unfold inkGap; exact lt_trans m1 (by norm_num)
  · have m2 : |CurveGeom.evalY (pieceToQ a) q - CurveGeom.evalY (pieceToQ b) r| < 1000 := by
      exact_mod_cast n2
    unfold inkGap; exact lt_trans m2 (by norm_num)

/-- A piece that has no point on the frontier of a region is all in it or all out of it. -/
theorem one_side (piece : curve.CurvePiece) (R : Set (ℝ × ℝ))
    (off : ∀ t : ℝ, 0 ≤ t → t ≤ 1 → realAt piece t ∉ frontier R) {t u : ℝ} (t0 : 0 ≤ t)
    (t1 : t ≤ 1) (u0 : 0 ≤ u) (u1 : u ≤ 1) (h : realAt piece t ∈ R) : realAt piece u ∈ R := by
  by_contra out
  have whole : IsPreconnected (realAt piece '' Set.Icc 0 1) :=
    isPreconnected_Icc.image _ (realAt_continuous piece).continuousOn
  -- off the frontier a point is inside the region or inside what is out of it
  have inner : ∀ p ∈ realAt piece '' Set.Icc 0 1, p ∈ R → p ∈ interior R := by
    rintro _ ⟨v, hv, rfl⟩ hp
    by_contra n
    exact off v hv.1 hv.2 ⟨subset_closure hp, n⟩
  have outer : ∀ p ∈ realAt piece '' Set.Icc 0 1, p ∉ R → p ∈ interior Rᶜ := by
    rintro _ ⟨v, hv, rfl⟩ hp
    rw [interior_compl]
    exact fun c => off v hv.1 hv.2 ⟨c, fun i => hp (interior_subset i)⟩
  have at_t : realAt piece t ∈ realAt piece '' Set.Icc 0 1 := ⟨t, ⟨t0, t1⟩, rfl⟩
  have at_u : realAt piece u ∈ realAt piece '' Set.Icc 0 1 := ⟨u, ⟨u0, u1⟩, rfl⟩
  obtain ⟨p, _, p1, p2⟩ := whole (interior R) (interior Rᶜ) isOpen_interior isOpen_interior
    (fun p hp => (em (p ∈ R)).imp (inner p hp) (outer p hp))
    ⟨_, at_t, inner _ at_t h⟩ ⟨_, at_u, outer _ at_u out⟩
  exact interior_subset p2 (interior_subset p1)

/-- What a run of pieces that follow one another has of a region at one point, it has at all, if
no piece has a point on the frontier of it. -/
theorem run_one_side (pieces : Nat → Option curve.CurvePiece) (first far : Nat)
    (all : ∀ n, first ≤ n → n < far → ∃ piece, pieces n = some piece)
    (follow : ∀ n a b, first ≤ n → n + 1 < far → pieces n = some a → pieces (n + 1) = some b →
      a.p3 = b.p0)
    (R : Set (ℝ × ℝ))
    (off : ∀ n piece, first ≤ n → n < far → pieces n = some piece → ∀ t : ℝ, 0 ≤ t → t ≤ 1 →
      realAt piece t ∉ frontier R)
    {n m : Nat} {a b : curve.CurvePiece} (n1 : first ≤ n) (n2 : n < far) (hn : pieces n = some a)
    (m1 : first ≤ m) (m2 : m < far) (hm : pieces m = some b) {t u : ℝ} (t0 : 0 ≤ t) (t1 : t ≤ 1)
    (u0 : 0 ≤ u) (u1 : u ≤ 1) (h : realAt a t ∈ R) : realAt b u ∈ R := by
  obtain ⟨start, hs⟩ := all first le_rfl (by omega)
  -- the start of every piece is on the side the run starts on
  have key : ∀ k, first ≤ k → k < far → ∀ piece, pieces k = some piece →
      (realAt piece 0 ∈ R ↔ realAt start 0 ∈ R) := by
    intro k hk
    induction k, hk using Nat.le_induction with
    | base => intro _ piece hp; rw [hs] at hp; cases hp; rfl
    | succ k hk ih =>
      intro hlt piece hp
      obtain ⟨before, hb⟩ := all k hk (by omega)
      have joined : realAt piece 0 = realAt before 1 := by
        rw [realAt_zero, realAt_one, follow k before piece hk hlt hb hp]
      rw [joined, ← ih (by omega) before hb]
      have o := off k before hk (by omega) hb
      exact ⟨one_side before R o zero_le_one le_rfl le_rfl zero_le_one,
        one_side before R o le_rfl zero_le_one zero_le_one le_rfl⟩
  have h0 := one_side a R (off n a n1 n2 hn) t0 t1 le_rfl zero_le_one h
  have h1 := (key m m1 m2 b hm).mpr ((key n n1 n2 a hn).mp h0)
  exact one_side b R (off m b m1 m2 hm) le_rfl zero_le_one u0 u1 h1

/-- No point of an open region in a closed rectangle is on the edge of the rectangle. -/
theorem open_in_rect {R : Set (ℝ × ℝ)} (open_ : IsOpen R) {x0 y0 x1 y1 : ℝ}
    (inside : ∀ p ∈ R, x0 ≤ p.1 ∧ p.1 ≤ x1 ∧ y0 ≤ p.2 ∧ p.2 ≤ y1) {p : ℝ × ℝ} (h : p ∈ R) :
    x0 < p.1 ∧ p.1 < x1 ∧ y0 < p.2 ∧ p.2 < y1 := by
  obtain ⟨ε, hε, ball⟩ := Metric.isOpen_iff.mp open_ p h
  have step : ∀ d : ℝ, |d| < ε → (p.1 + d, p.2) ∈ R ∧ (p.1, p.2 + d) ∈ R := by
    intro d hd
    constructor <;> apply ball <;> rw [Metric.mem_ball, Prod.dist_eq] <;>
      simp [Real.dist_eq, hd, hε]
  have pos : |ε / 2| < ε := by rw [abs_of_pos (by linarith)]; linarith
  have neg : |-(ε / 2)| < ε := by rw [abs_neg]; exact pos
  have a := inside _ (step _ pos).1
  have b := inside _ (step _ pos).2
  have c := inside _ (step _ neg).1
  have d := inside _ (step _ neg).2
  dsimp only at a b c d
  refine ⟨?_, ?_, ?_, ?_⟩ <;> linarith [a.2.1, b.2.2.2, c.1, d.2.2.1]

end Tympan.Kernel
