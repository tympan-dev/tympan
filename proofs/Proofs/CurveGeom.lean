import Mathlib.Algebra.Order.Field.Basic
import Mathlib.Algebra.Order.Field.Rat
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

/-!
# Pure rational geometry for curves and convex half-plane shapes

The mathematics under `tympan_kernel::curve` and `tympan_kernel::shape`, over `ℚ` with nothing of
the extracted kernel in it:

- Quadratic and cubic Wang-Trisection `L_∞` flatness bounds (`quad_flatness_bound`,
  `cubic_flatness_bound`).
- Bernstein convex-hull containment (`bezier_in_control_hull`) and anisotropic swept-chord
  containment (`bezier_in_swept_chord`).
- Strict outward half-space departure for cubic Béziers (`outward_halfplane_cubic`).
- Convexity of rectangles under linear half-planes (`rect_in_halfplane_convex`).
- Normal-axis strip overlap for two swept chords (`normal_strip_hit`).
-/

namespace Tympan.Kernel.CurveGeom

/-- Linear chord between `p0` and `p3` at parameter `t`. -/
def chord (p0 p3 t : ℚ) : ℚ := (1 - t) * p0 + t * p3

/-- Quadratic Bézier curve `p0 -> ctrl -> p3` at parameter `t`. -/
def quadBez (p0 ctrl p3 t : ℚ) : ℚ :=
  (1 - t) ^ 2 * p0 + 2 * t * (1 - t) * ctrl + t ^ 2 * p3

/-- Cubic Bézier curve `p0 -> c1 -> c2 -> p3` at parameter `t`. -/
def cubicBez (p0 c1 c2 p3 t : ℚ) : ℚ :=
  (1 - t) ^ 3 * p0 + 3 * (1 - t) ^ 2 * t * c1 + 3 * (1 - t) * t ^ 2 * c2 + t ^ 3 * p3

/-- For `t ∈ [0, 1]`, `0 ≤ t * (1 - t) ≤ 1 / 4`. -/
theorem mul_one_sub_bounds {t : ℚ} (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    0 ≤ t * (1 - t) ∧ t * (1 - t) ≤ 1 / 4 := by
  constructor
  · exact mul_nonneg h0 (by linarith)
  · have sq : 0 ≤ (t - 1 / 2) ^ 2 := sq_nonneg _
    linarith

/-- Quadratic flatness bound: for `0 ≤ t ≤ 1`,
`|Q(t) - L(t)| ≤ |2 * ctrl - p0 - p3| / 4`. -/
theorem quad_flatness_bound (p0 ctrl p3 t : ℚ) (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    |quadBez p0 ctrl p3 t - chord p0 p3 t| ≤ |2 * ctrl - p0 - p3| / 4 := by
  have id : quadBez p0 ctrl p3 t - chord p0 p3 t = t * (1 - t) * (2 * ctrl - p0 - p3) := by
    unfold quadBez chord; ring
  rw [id, abs_mul]
  obtain ⟨hlo, hhi⟩ := mul_one_sub_bounds h0 h1
  rw [abs_of_nonneg hlo]
  have h := mul_le_mul_of_nonneg_right hhi (abs_nonneg (2 * ctrl - p0 - p3))
  linarith

/-- Cubic Wang-Trisection flatness bound: for `0 ≤ t ≤ 1`,
`|C(t) - L(t)| ≤ max(|3*c1 - 2*p0 - p3|, |3*c2 - p0 - 2*p3|) / 4`. -/
theorem cubic_flatness_bound (p0 c1 c2 p3 t : ℚ) (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    |cubicBez p0 c1 c2 p3 t - chord p0 p3 t| ≤
      max |3 * c1 - 2 * p0 - p3| |3 * c2 - p0 - 2 * p3| / 4 := by
  set u := 3 * c1 - 2 * p0 - p3
  set v := 3 * c2 - p0 - 2 * p3
  have id : cubicBez p0 c1 c2 p3 t - chord p0 p3 t =
      t * (1 - t) * ((1 - t) * u + t * v) := by
    unfold cubicBez chord; dsimp only [u, v]; ring
  rw [id, abs_mul]
  obtain ⟨hlo, hhi⟩ := mul_one_sub_bounds h0 h1
  rw [abs_of_nonneg hlo]
  have h1t : 0 ≤ 1 - t := by linarith
  have hcomb : |(1 - t) * u + t * v| ≤ max |u| |v| := by
    have tri := abs_add_le ((1 - t) * u) (t * v)
    rw [abs_mul, abs_mul, abs_of_nonneg h1t, abs_of_nonneg h0] at tri
    have hu := mul_le_mul_of_nonneg_left (le_max_left |u| |v|) h1t
    have hv := mul_le_mul_of_nonneg_left (le_max_right |u| |v|) h0
    linarith
  have hm : 0 ≤ max |u| |v| := le_trans (abs_nonneg u) (le_max_left _ _)
  have step1 := mul_le_mul_of_nonneg_left hcomb hlo
  have step2 := mul_le_mul_of_nonneg_right hhi hm
  linarith

/-- 1D convex hull for a linear chord. -/
theorem chord_in_hull (p0 p3 t : ℚ) (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    min p0 p3 ≤ chord p0 p3 t ∧ chord p0 p3 t ≤ max p0 p3 := by
  unfold chord
  have h1t : 0 ≤ 1 - t := by linarith
  constructor
  · have a := mul_le_mul_of_nonneg_left (min_le_left p0 p3) h1t
    have b := mul_le_mul_of_nonneg_left (min_le_right p0 p3) h0
    linarith
  · have a := mul_le_mul_of_nonneg_left (le_max_left p0 p3) h1t
    have b := mul_le_mul_of_nonneg_left (le_max_right p0 p3) h0
    linarith

/-- 1D Bernstein convex hull for a quadratic Bézier. -/
theorem quad_in_hull (p0 ctrl p3 t : ℚ) (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    min (min p0 p3) ctrl ≤ quadBez p0 ctrl p3 t ∧
      quadBez p0 ctrl p3 t ≤ max (max p0 p3) ctrl := by
  unfold quadBez
  have h1t : 0 ≤ 1 - t := by linarith
  have w0 : 0 ≤ (1 - t) ^ 2 := sq_nonneg _
  have w1 : 0 ≤ 2 * t * (1 - t) := by nlinarith
  have w2 : 0 ≤ t ^ 2 := sq_nonneg _
  have wsum : (1 - t) ^ 2 + 2 * t * (1 - t) + t ^ 2 = 1 := by ring
  set lo := min (min p0 p3) ctrl
  set hi := max (max p0 p3) ctrl
  have lo0 : lo ≤ p0 := le_trans (min_le_left _ _) (min_le_left _ _)
  have lo1 : lo ≤ ctrl := min_le_right _ _
  have lo2 : lo ≤ p3 := le_trans (min_le_left _ _) (min_le_right _ _)
  have hi0 : p0 ≤ hi := le_trans (le_max_left _ _) (le_max_left _ _)
  have hi1 : ctrl ≤ hi := le_max_right _ _
  have hi2 : p3 ≤ hi := le_trans (le_max_right _ _) (le_max_left _ _)
  constructor
  · have a := mul_le_mul_of_nonneg_left lo0 w0
    have b := mul_le_mul_of_nonneg_left lo1 w1
    have c := mul_le_mul_of_nonneg_left lo2 w2
    have e : (1 - t) ^ 2 * lo + 2 * t * (1 - t) * lo + t ^ 2 * lo = lo := by
      calc (1 - t) ^ 2 * lo + 2 * t * (1 - t) * lo + t ^ 2 * lo
          = ((1 - t) ^ 2 + 2 * t * (1 - t) + t ^ 2) * lo := by ring
        _ = 1 * lo := by rw [wsum]
        _ = lo := one_mul _
    linarith
  · have a := mul_le_mul_of_nonneg_left hi0 w0
    have b := mul_le_mul_of_nonneg_left hi1 w1
    have c := mul_le_mul_of_nonneg_left hi2 w2
    have e : (1 - t) ^ 2 * hi + 2 * t * (1 - t) * hi + t ^ 2 * hi = hi := by
      calc (1 - t) ^ 2 * hi + 2 * t * (1 - t) * hi + t ^ 2 * hi
          = ((1 - t) ^ 2 + 2 * t * (1 - t) + t ^ 2) * hi := by ring
        _ = 1 * hi := by rw [wsum]
        _ = hi := one_mul _
    linarith

/-- 1D Bernstein convex hull for a cubic Bézier. -/
theorem cubic_in_hull (p0 c1 c2 p3 t : ℚ) (h0 : 0 ≤ t) (h1 : t ≤ 1) :
    min (min p0 p3) (min c1 c2) ≤ cubicBez p0 c1 c2 p3 t ∧
      cubicBez p0 c1 c2 p3 t ≤ max (max p0 p3) (max c1 c2) := by
  unfold cubicBez
  have h1t : 0 ≤ 1 - t := by linarith
  have w0 : 0 ≤ (1 - t) ^ 3 := pow_nonneg h1t 3
  have w1 : 0 ≤ 3 * (1 - t) ^ 2 * t := by nlinarith [sq_nonneg (1 - t)]
  have w2 : 0 ≤ 3 * (1 - t) * t ^ 2 := by nlinarith [sq_nonneg t]
  have w3 : 0 ≤ t ^ 3 := pow_nonneg h0 3
  have wsum : (1 - t) ^ 3 + 3 * (1 - t) ^ 2 * t + 3 * (1 - t) * t ^ 2 + t ^ 3 = 1 := by ring
  set lo := min (min p0 p3) (min c1 c2)
  set hi := max (max p0 p3) (max c1 c2)
  have lo0 : lo ≤ p0 := le_trans (min_le_left _ _) (min_le_left _ _)
  have lo1 : lo ≤ c1 := le_trans (min_le_right _ _) (min_le_left _ _)
  have lo2 : lo ≤ c2 := le_trans (min_le_right _ _) (min_le_right _ _)
  have lo3 : lo ≤ p3 := le_trans (min_le_left _ _) (min_le_right _ _)
  have hi0 : p0 ≤ hi := le_trans (le_max_left _ _) (le_max_left _ _)
  have hi1 : c1 ≤ hi := le_trans (le_max_left _ _) (le_max_right _ _)
  have hi2 : c2 ≤ hi := le_trans (le_max_right _ _) (le_max_right _ _)
  have hi3 : p3 ≤ hi := le_trans (le_max_right _ _) (le_max_left _ _)
  constructor
  · have a := mul_le_mul_of_nonneg_left lo0 w0
    have b := mul_le_mul_of_nonneg_left lo1 w1
    have c := mul_le_mul_of_nonneg_left lo2 w2
    have d := mul_le_mul_of_nonneg_left lo3 w3
    have e : (1 - t) ^ 3 * lo + 3 * (1 - t) ^ 2 * t * lo + 3 * (1 - t) * t ^ 2 * lo +
        t ^ 3 * lo = lo := by
      calc (1 - t) ^ 3 * lo + 3 * (1 - t) ^ 2 * t * lo + 3 * (1 - t) * t ^ 2 * lo +
            t ^ 3 * lo
          = ((1 - t) ^ 3 + 3 * (1 - t) ^ 2 * t + 3 * (1 - t) * t ^ 2 + t ^ 3) * lo := by ring
        _ = 1 * lo := by rw [wsum]
        _ = lo := one_mul _
    linarith
  · have a := mul_le_mul_of_nonneg_left hi0 w0
    have b := mul_le_mul_of_nonneg_left hi1 w1
    have c := mul_le_mul_of_nonneg_left hi2 w2
    have d := mul_le_mul_of_nonneg_left hi3 w3
    have e : (1 - t) ^ 3 * hi + 3 * (1 - t) ^ 2 * t * hi + 3 * (1 - t) * t ^ 2 * hi +
        t ^ 3 * hi = hi := by
      calc (1 - t) ^ 3 * hi + 3 * (1 - t) ^ 2 * t * hi + 3 * (1 - t) * t ^ 2 * hi +
            t ^ 3 * hi
          = ((1 - t) ^ 3 + 3 * (1 - t) ^ 2 * t + 3 * (1 - t) * t ^ 2 + t ^ 3) * hi := by ring
        _ = 1 * hi := by rw [wsum]
        _ = hi := one_mul _
    linarith

/-! ## Rational Bézier pieces and swept ink -/

/-- Pure rational curve kind. -/
inductive KindQ where
  | line
  | quad (cx cy : ℚ)
  | cubic (c1x c1y c2x c2y : ℚ)

/-- Pure rational curve piece with stroke half-width. -/
structure PieceQ where
  p0x : ℚ
  p0y : ℚ
  p3x : ℚ
  p3y : ℚ
  kind : KindQ
  half : ℚ

def evalX (p : PieceQ) (t : ℚ) : ℚ :=
  match p.kind with
  | .line => chord p.p0x p.p3x t
  | .quad cx _ => quadBez p.p0x cx p.p3x t
  | .cubic c1x _ c2x _ => cubicBez p.p0x c1x c2x p.p3x t

def evalY (p : PieceQ) (t : ℚ) : ℚ :=
  match p.kind with
  | .line => chord p.p0y p.p3y t
  | .quad _ cy => quadBez p.p0y cy p.p3y t
  | .cubic _ c1y _ c2y => cubicBez p.p0y c1y c2y p.p3y t

def hullMinX (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => min p.p0x p.p3x
  | .quad cx _ => min (min p.p0x p.p3x) cx
  | .cubic c1x _ c2x _ => min (min p.p0x p.p3x) (min c1x c2x)

def hullMaxX (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => max p.p0x p.p3x
  | .quad cx _ => max (max p.p0x p.p3x) cx
  | .cubic c1x _ c2x _ => max (max p.p0x p.p3x) (max c1x c2x)

def hullMinY (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => min p.p0y p.p3y
  | .quad _ cy => min (min p.p0y p.p3y) cy
  | .cubic _ c1y _ c2y => min (min p.p0y p.p3y) (min c1y c2y)

def hullMaxY (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => max p.p0y p.p3y
  | .quad _ cy => max (max p.p0y p.p3y) cy
  | .cubic _ c1y _ c2y => max (max p.p0y p.p3y) (max c1y c2y)

def errX (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => 0
  | .quad cx _ => |2 * cx - p.p0x - p.p3x| / 4
  | .cubic c1x _ c2x _ =>
      max |3 * c1x - 2 * p.p0x - p.p3x| |3 * c2x - p.p0x - 2 * p.p3x| / 4

def errY (p : PieceQ) : ℚ :=
  match p.kind with
  | .line => 0
  | .quad _ cy => |2 * cy - p.p0y - p.p3y| / 4
  | .cubic _ c1y _ c2y =>
      max |3 * c1y - 2 * p.p0y - p.p3y| |3 * c2y - p.p0y - 2 * p.p3y| / 4

/-- Point `(x, y)` lies in the swept half-width square of `p` at parameter `t ∈ [0, 1]`. -/
def BezierSweeps (p : PieceQ) (t x y : ℚ) : Prop :=
  0 ≤ t ∧ t ≤ 1 ∧ |x - evalX p t| ≤ p.half ∧ |y - evalY p t| ≤ p.half

/-- Every point of `BezierSweeps p t` lies inside the control-point bounding box grown by `half`. -/
theorem bezier_in_control_hull (p : PieceQ) (t x y : ℚ) (hs : BezierSweeps p t x y) :
    hullMinX p - p.half ≤ x ∧ x ≤ hullMaxX p + p.half ∧
      hullMinY p - p.half ≤ y ∧ y ≤ hullMaxY p + p.half := by
  obtain ⟨h0, h1, hx, hy⟩ := hs
  rw [abs_le] at hx hy
  cases hk : p.kind with
  | line =>
    simp only [evalX, evalY, hullMinX, hullMaxX, hullMinY, hullMaxY, hk] at hx hy ⊢
    obtain ⟨lx, ux⟩ := chord_in_hull p.p0x p.p3x t h0 h1
    obtain ⟨ly, uy⟩ := chord_in_hull p.p0y p.p3y t h0 h1
    exact ⟨by linarith, by linarith, by linarith, by linarith⟩
  | quad cx cy =>
    simp only [evalX, evalY, hullMinX, hullMaxX, hullMinY, hullMaxY, hk] at hx hy ⊢
    obtain ⟨lx, ux⟩ := quad_in_hull p.p0x cx p.p3x t h0 h1
    obtain ⟨ly, uy⟩ := quad_in_hull p.p0y cy p.p3y t h0 h1
    exact ⟨by linarith, by linarith, by linarith, by linarith⟩
  | cubic c1x c1y c2x c2y =>
    simp only [evalX, evalY, hullMinX, hullMaxX, hullMinY, hullMaxY, hk] at hx hy ⊢
    obtain ⟨lx, ux⟩ := cubic_in_hull p.p0x c1x c2x p.p3x t h0 h1
    obtain ⟨ly, uy⟩ := cubic_in_hull p.p0y c1y c2y p.p3y t h0 h1
    exact ⟨by linarith, by linarith, by linarith, by linarith⟩

/-- Every point of `BezierSweeps p t` lies within `(half + errX, half + errY)` of the chord point
`L(t)`. -/
theorem bezier_in_swept_chord (p : PieceQ) (t x y : ℚ) (hs : BezierSweeps p t x y) :
    |x - chord p.p0x p.p3x t| ≤ p.half + errX p ∧
      |y - chord p.p0y p.p3y t| ≤ p.half + errY p := by
  obtain ⟨h0, h1, hx, hy⟩ := hs
  have ex : |evalX p t - chord p.p0x p.p3x t| ≤ errX p := by
    cases hk : p.kind with
    | line => simp [evalX, errX, hk]
    | quad cx cy =>
      simp only [evalX, errX, hk]
      exact quad_flatness_bound p.p0x cx p.p3x t h0 h1
    | cubic c1x c1y c2x c2y =>
      simp only [evalX, errX, hk]
      exact cubic_flatness_bound p.p0x c1x c2x p.p3x t h0 h1
  have ey : |evalY p t - chord p.p0y p.p3y t| ≤ errY p := by
    cases hk : p.kind with
    | line => simp [evalY, errY, hk]
    | quad cx cy =>
      simp only [evalY, errY, hk]
      exact quad_flatness_bound p.p0y cy p.p3y t h0 h1
    | cubic c1x c1y c2x c2y =>
      simp only [evalY, errY, hk]
      exact cubic_flatness_bound p.p0y c1y c2y p.p3y t h0 h1
  constructor
  · calc |x - chord p.p0x p.p3x t|
        = |(x - evalX p t) + (evalX p t - chord p.p0x p.p3x t)| := by ring_nf
      _ ≤ |x - evalX p t| + |evalX p t - chord p.p0x p.p3x t| := abs_add_le _ _
      _ ≤ p.half + errX p := add_le_add hx ex
  · calc |y - chord p.p0y p.p3y t|
        = |(y - evalY p t) + (evalY p t - chord p.p0y p.p3y t)| := by ring_nf
      _ ≤ |y - evalY p t| + |evalY p t - chord p.p0y p.p3y t| := abs_add_le _ _
      _ ≤ p.half + errY p := add_le_add hy ey

/-! ## Outward half-space departure and convex half-plane containment -/

/-- If `n · (c1 - p0) ≥ 0`, `n · (c2 - p0) ≥ 0`, and `n · (p3 - p0) > 0`, then for all `0 < t ≤ 1`
the cubic Bézier stays strictly in the outward half-space `n · (C(t) - p0) > 0`. -/
theorem outward_halfplane_cubic (p0x p0y c1x c1y c2x c2y p3x p3y nx ny t : ℚ)
    (ht0 : 0 < t) (ht1 : t ≤ 1)
    (h1 : 0 ≤ nx * (c1x - p0x) + ny * (c1y - p0y))
    (h2 : 0 ≤ nx * (c2x - p0x) + ny * (c2y - p0y))
    (h3 : 0 < nx * (p3x - p0x) + ny * (p3y - p0y)) :
    0 < nx * (cubicBez p0x c1x c2x p3x t - p0x) + ny * (cubicBez p0y c1y c2y p3y t - p0y) := by
  have id : nx * (cubicBez p0x c1x c2x p3x t - p0x) + ny * (cubicBez p0y c1y c2y p3y t - p0y) =
      3 * (1 - t) ^ 2 * t * (nx * (c1x - p0x) + ny * (c1y - p0y)) +
      3 * (1 - t) * t ^ 2 * (nx * (c2x - p0x) + ny * (c2y - p0y)) +
      t ^ 3 * (nx * (p3x - p0x) + ny * (p3y - p0y)) := by
    unfold cubicBez; ring
  rw [id]
  have h1t : 0 ≤ 1 - t := by linarith
  have w1 : 0 ≤ 3 * (1 - t) ^ 2 * t := by nlinarith [sq_nonneg (1 - t)]
  have w2 : 0 ≤ 3 * (1 - t) * t ^ 2 := by nlinarith [sq_nonneg t]
  have w3 : 0 < t ^ 3 := pow_pos ht0 3
  have t1 : 0 ≤ 3 * (1 - t) ^ 2 * t * (nx * (c1x - p0x) + ny * (c1y - p0y)) := mul_nonneg w1 h1
  have t2 : 0 ≤ 3 * (1 - t) * t ^ 2 * (nx * (c2x - p0x) + ny * (c2y - p0y)) := mul_nonneg w2 h2
  have t3 : 0 < t ^ 3 * (nx * (p3x - p0x) + ny * (p3y - p0y)) := mul_pos w3 h3
  linarith

/-- A closed rectangle `[x0, x1] × [y0, y1]` (with `x0 ≤ x1, y0 ≤ y1`) satisfies
`nx * x + ny * y ≤ c` everywhere iff all four corners satisfy it. -/
theorem rect_in_halfplane_convex (x0 y0 x1 y1 nx ny c : ℚ) (hx : x0 ≤ x1) (hy : y0 ≤ y1) :
    (∀ x y : ℚ, x0 ≤ x → x ≤ x1 → y0 ≤ y → y ≤ y1 → nx * x + ny * y ≤ c) ↔
      (nx * x0 + ny * y0 ≤ c ∧ nx * x1 + ny * y0 ≤ c ∧
        nx * x1 + ny * y1 ≤ c ∧ nx * x0 + ny * y1 ≤ c) := by
  constructor
  · intro hall
    exact ⟨hall x0 y0 le_rfl hx le_rfl hy, hall x1 y0 hx le_rfl le_rfl hy,
      hall x1 y1 hx le_rfl hy le_rfl, hall x0 y1 le_rfl hx hy le_rfl⟩
  · rintro ⟨c0, c1, c2, c3⟩ x y hx0 hx1 hy0 hy1
    rcases le_total 0 nx with hnx | hnx <;> rcases le_total 0 ny with hny | hny
    · nlinarith
    · nlinarith
    · nlinarith
    · nlinarith

/-! ## Normal-axis SAT soundness for two swept chords -/

/-- If two chord points `L1(t1)` and `L2(t2)` lie within `(hx, hy)` strictly on both axes and
chord 1 is non-degenerate, then the projection of chord 2 onto chord 1's normal meets the open
strip `(-rad, rad)` where `rad = |dx| * hy + |dy| * hx`. -/
theorem normal_strip_hit (a0x a0y a1x a1y b0x b0y b1x b1y hx hy t1 t2 : ℚ)
    (ht20 : 0 ≤ t2) (ht21 : t2 ≤ 1)
    (hnd : ¬(a1x - a0x = 0 ∧ a1y - a0y = 0))
    (hdx : |chord a0x a1x t1 - chord b0x b1x t2| < hx)
    (hdy : |chord a0y a1y t1 - chord b0y b1y t2| < hy) :
    let dx := a1x - a0x
    let dy := a1y - a0y
    let rad := |dx| * hy + |dy| * hx
    let s0 := dx * (b0y - a0y) - dy * (b0x - a0x)
    let s1 := dx * (b1y - a0y) - dy * (b1x - a0x)
    min s0 s1 < rad ∧ -rad < max s0 s1 := by
  intro dx dy rad s0 s1
  have hL : dx * (chord b0y b1y t2 - a0y) - dy * (chord b0x b1x t2 - a0x) =
      chord s0 s1 t2 := by
    unfold chord; dsimp only [dx, dy, s0, s1]; ring
  have hzero : dx * (chord a0y a1y t1 - a0y) - dy * (chord a0x a1x t1 - a0x) = 0 := by
    unfold chord; dsimp only [dx, dy]; ring
  have hdiff : chord s0 s1 t2 =
      dx * (chord b0y b1y t2 - chord a0y a1y t1) - dy * (chord b0x b1x t2 - chord a0x a1x t1) := by
    linarith [hL, hzero]
  have habs_x : |chord b0x b1x t2 - chord a0x a1x t1| < hx := by
    rwa [abs_sub_comm]
  have habs_y : |chord b0y b1y t2 - chord a0y a1y t1| < hy := by
    rwa [abs_sub_comm]
  have hbound : |chord s0 s1 t2| < rad := by
    have htri : |chord s0 s1 t2| ≤
        |dx| * |chord b0y b1y t2 - chord a0y a1y t1| +
        |dy| * |chord b0x b1x t2 - chord a0x a1x t1| := by
      rw [hdiff]
      calc |dx * (chord b0y b1y t2 - chord a0y a1y t1) -
              dy * (chord b0x b1x t2 - chord a0x a1x t1)|
          = |dx * (chord b0y b1y t2 - chord a0y a1y t1) +
              -(dy * (chord b0x b1x t2 - chord a0x a1x t1))| := by ring_nf
        _ ≤ |dx * (chord b0y b1y t2 - chord a0y a1y t1)| +
              |-(dy * (chord b0x b1x t2 - chord a0x a1x t1))| := abs_add_le _ _
        _ = |dx| * |chord b0y b1y t2 - chord a0y a1y t1| +
              |dy| * |chord b0x b1x t2 - chord a0x a1x t1| := by
            rw [abs_neg, abs_mul, abs_mul]
    have hle_y := mul_le_mul_of_nonneg_left habs_y.le (abs_nonneg dx)
    have hle_x := mul_le_mul_of_nonneg_left habs_x.le (abs_nonneg dy)
    by_cases hdx0 : dx = 0
    · have hdy0 : dy ≠ 0 := fun h => hnd ⟨hdx0, h⟩
      have hdy_pos : 0 < |dy| := abs_pos.mpr hdy0
      have hlt_x := mul_lt_mul_of_pos_left habs_x hdy_pos
      dsimp only [rad]; linarith
    · have hdx_pos : 0 < |dx| := abs_pos.mpr hdx0
      have hlt_y := mul_lt_mul_of_pos_left habs_y hdx_pos
      dsimp only [rad]; linarith
  obtain ⟨hlo, hhi⟩ := chord_in_hull s0 s1 t2 ht20 ht21
  rw [abs_lt] at hbound
  exact ⟨by linarith, by linarith⟩

end Tympan.Kernel.CurveGeom
