import Proofs.Geom
import Mathlib.Tactic.IntervalCases

/-!
# Snapping to device pixels (T5)

A coordinate `c` of a canvas `W` sub-units wide, shown `P` pixels wide, lands on the pixel
`round(c P / W)`, ties upward. `pixel` says that in integers, `snap_spec` that the kernel computes
it, and everything else follows from `pixel`: a change to the arithmetic of `snap.rs` moves
`snap_spec`, a change of the rounding moves `pixel` and the facts about it.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## The arithmetic -/

/-- `floor((2 c P + W) / (2 W))`, which is `round(c P / W)` with ties upward. -/
def pixel (c P W : Int) : Int := (2 * c * P + W) / (2 * W)

/-- A ratio that `ratio` can give. -/
def Valid (r : snap.Ratio) : Prop :=
  0 < r.pixels.val ∧ r.pixels.val ≤ 65536 ∧ 0 < r.width.val ∧ r.width.val ≤ 2147483647

theorem clamp_mono {a b : Int} (h : a ≤ b) : clamp a ≤ clamp b := by
  unfold clamp; omega

theorem clamp_id {a : Int} (h : -2147483648 ≤ a) (k : a ≤ 2147483647) : clamp a = a := by
  unfold clamp; omega

theorem pixel_mono {c d P W : Int} (h : c ≤ d) (hP : 0 ≤ P) (hW : 0 < W) :
    pixel c P W ≤ pixel d P W := by
  unfold pixel
  apply Int.ediv_le_ediv (by omega)
  have := Int.mul_le_mul_of_nonneg_right (show 2 * c ≤ 2 * d by omega) hP
  omega

/-- The pixel is at most half a pixel from where the coordinate would be: `2 W` times the pixel is
within `W` of `2 c P`. -/
theorem pixel_near (c P : Int) {W : Int} (hW : 0 < W) :
    -W < 2 * W * pixel c P W - 2 * c * P ∧ 2 * W * pixel c P W - 2 * c * P ≤ W := by
  unfold pixel
  have a := Int.mul_ediv_add_emod (2 * c * P + W) (2 * W)
  have b := Int.emod_nonneg (2 * c * P + W) (show (2 * W) ≠ 0 by omega)
  have d := Int.emod_lt_of_pos (2 * c * P + W) (show 0 < 2 * W by omega)
  omega

/-- At a whole ratio a whole unit lands on a whole multiple: with `k` device pixels to the unit,
the unit `u` lands on pixel `k u`. -/
theorem pixel_whole {u k P W : Int} (hW : 0 < W) (whole : 1024 * P = k * W) :
    pixel (1024 * u) P W = k * u := by
  unfold pixel
  have e : 2 * (1024 * u) * P + W = W + (k * u) * (2 * W) := by
    have : 2 * (1024 * u) * P = 2 * u * (1024 * P) := by ring
    rw [this, whole]; ring
  rw [e, Int.add_mul_ediv_right _ _ (show (2 * W) ≠ 0 by omega),
    Int.ediv_eq_zero_of_lt (by omega) (by omega)]
  omega

/-! ## The helpers -/

theorem times_spec (a b : I64) (low : -9223372036854775808 ≤ a.val * b.val)
    (high : a.val * b.val ≤ 9223372036854775807) :
    snap.times a b ⦃ p => p.val = a.val * b.val ⦄ := by
  unfold snap.times
  have h := I64.checked_mul_bv_spec a b
  cases e : core.num.checked_mul_IScalar a b with
  | none =>
    rw [e] at h
    exact absurd ⟨by scalar_tac, by scalar_tac⟩ h
  | some z =>
    rw [e] at h
    have e' : I64.checked_mul a b = some z := e
    simp only [lift, Std.bind_ok, e', WP.spec_ok]
    exact h.2.2.1

theorem i64_sat_sub (x y : I64) (low : -9223372036854775808 ≤ x.val - y.val)
    (high : x.val - y.val ≤ 9223372036854775807) :
    (core.num.I64.saturating_sub x y).val = x.val - y.val := by
  unfold core.num.I64.saturating_sub IScalar.saturating_sub
  show (BitVec.ofInt 64
    (max (IScalar.min .I64) (min (IScalar.max .I64) (x.val - y.val)))).toInt = _
  have hmin : IScalar.min .I64 = -9223372036854775808 := by scalar_tac
  have hmax : IScalar.max .I64 = 9223372036854775807 := by scalar_tac
  rw [hmin, hmax, BitVec.toInt_ofInt, Int.max_eq_right (by omega), Int.min_eq_right high]
  exact Int.bmod_eq_of_le (by omega) (by omega)

theorem i64_sat_add (x y : I64) (low : -9223372036854775808 ≤ x.val + y.val)
    (high : x.val + y.val ≤ 9223372036854775807) :
    (core.num.I64.saturating_add x y).val = x.val + y.val := by
  unfold core.num.I64.saturating_add IScalar.saturating_add
  show (BitVec.ofInt 64
    (max (IScalar.min .I64) (min (IScalar.max .I64) (x.val + y.val)))).toInt = _
  have hmin : IScalar.min .I64 = -9223372036854775808 := by scalar_tac
  have hmax : IScalar.max .I64 = 9223372036854775807 := by scalar_tac
  rw [hmin, hmax, BitVec.toInt_ofInt, Int.max_eq_right (by omega), Int.min_eq_right high]
  exact Int.bmod_eq_of_le (by omega) (by omega)

/-- A product of a number of magnitude at most `A` and one from zero to `B`. -/
theorem product_bound {a b A B : Int} (low : -A ≤ a) (high : a ≤ A) (nonneg : 0 ≤ b)
    (top : b ≤ B) (hA : 0 ≤ A) : -(A * B) ≤ a * b ∧ a * b ≤ A * B := by
  have h1 := Int.mul_le_mul_of_nonneg_right high nonneg
  have h2 := Int.mul_le_mul_of_nonneg_right low nonneg
  have h3 := Int.mul_le_mul_of_nonneg_left top hA
  rw [Int.neg_mul] at h2
  omega

theorem i32_sat_add (x y : I32) (low : -2147483648 ≤ x.val + y.val)
    (high : x.val + y.val ≤ 2147483647) :
    (core.num.I32.saturating_add x y).val = x.val + y.val := by
  unfold core.num.I32.saturating_add IScalar.saturating_add
  show (BitVec.ofInt 32
    (max (IScalar.min .I32) (min (IScalar.max .I32) (x.val + y.val)))).toInt = _
  have hmin : IScalar.min .I32 = -2147483648 := by scalar_tac
  have hmax : IScalar.max .I32 = 2147483647 := by scalar_tac
  rw [hmin, hmax, BitVec.toInt_ofInt, Int.max_eq_right (by omega), Int.min_eq_right high]
  exact Int.bmod_eq_of_le (by omega) (by omega)

/-- For a positive divisor, rounding down is rounding toward zero, less one where that rounded
up. -/
theorem ediv_of_tdiv (n : Int) {d : Int} (hd : 0 < d) :
    n / d = n.tdiv d - (if n.tmod d < 0 then 1 else 0) := by
  have e := Int.tmod_add_mul_tdiv n d
  have hi := Int.tmod_lt_of_pos n hd
  have lo := Int.lt_tmod_of_pos n hd
  split
  · have h : d * (n.tdiv d - 1) = d * n.tdiv d - d := by rw [Int.mul_sub, Int.mul_one]
    exact ((Int.ediv_emod_unique hd).mpr
      (show (n.tmod d + d) + d * (n.tdiv d - 1) = n ∧ 0 ≤ n.tmod d + d ∧ n.tmod d + d < d by
        omega)).1
  · rw [Int.sub_zero]
    exact ((Int.ediv_emod_unique hd).mpr
      (show n.tmod d + d * n.tdiv d = n ∧ 0 ≤ n.tmod d ∧ n.tmod d < d by omega)).1

theorem floor_div_spec (n d : I64) (hd : 0 < d.val) :
    snap.floor_div n d ⦃ q => q.val = n.val / d.val ⦄ := by
  unfold snap.floor_div
  have h := I64.checked_div_bv_spec n d
  have k := I64.checked_rem_bv_spec n d
  cases e : core.num.checked_div_IScalar n d with
  | none =>
    rw [e] at h
    rcases h with h | ⟨_, h⟩ <;> omega
  | some quotient =>
    rw [e] at h
    cases f : core.num.checked_rem_IScalar n d with
    | none => rw [f] at k; omega
    | some rest =>
      rw [f] at k
      have e' : I64.checked_div n d = some quotient := e
      have f' : I64.checked_rem n d = some rest := f
      simp only [lift, Std.bind_ok, e', f']
      have q := ediv_of_tdiv n.val hd
      have hq : quotient.val = n.val.tdiv d.val := h.2.2.1
      have hr : rest.val = n.val.tmod d.val := k.2.1
      split
      · have neg : n.val.tmod d.val < 0 := by rw [← hr]; scalar_tac
        rw [if_pos neg] at q
        have bound : -9223372036854775808 ≤ n.val / d.val := by
          apply Int.le_ediv_of_mul_le hd
          have : -9223372036854775808 ≤ n.val := by scalar_tac
          have := Int.mul_le_mul_of_nonpos_left (a := (-9223372036854775808 : Int))
            (by omega) (show 1 ≤ d.val by omega)
          omega
        have top : n.val.tdiv d.val ≤ 9223372036854775807 := by
          rw [← hq]; scalar_tac
        have one : (1#i64).val = 1 := by simp
        simp only [WP.spec_ok]
        rw [i64_sat_sub _ _ (by omega) (by omega)]
        omega
      · have neg : ¬n.val.tmod d.val < 0 := by rw [← hr]; scalar_tac
        rw [if_neg neg] at q
        simp only [WP.spec_ok]
        omega

/-- Reading the low four bytes of a value that fits them gives the value. -/
theorem low_bytes (v : BitVec 64) (h : -2147483648 ≤ v.toInt) (k : v.toInt ≤ 2147483647) :
    (v.setWidth 32).toInt = v.toInt := by
  rw [BitVec.toInt_setWidth]
  have c := BitVec.toInt_eq_toNat_cond v
  have := v.isLt
  rw [Int.bmod_def]
  split at c <;> split <;> omega

/-- The four bytes `to_le_bytes` gives first, put together again, are the low half. The odd
nesting of the third and fourth is how `toLEBytes` unfolds. -/
theorem four_bytes (x : BitVec 64) (h) :
    BitVec.cast h (BitVec.fromLEBytes [x.setWidth 8, (x >>> 8).setWidth 8,
      ((x >>> 8).setWidth 56 >>> 8).setWidth 8,
      (((x >>> 8).setWidth 56 >>> 8).setWidth 48 >>> 8).setWidth 8]) = x.setWidth 32 := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  simp only [BitVec.getLsbD_cast, BitVec.getLsbD_setWidth, BitVec.fromLEBytes]
  interval_cases i <;> simp [BitVec.getLsbD_append, BitVec.getLsbD_setWidth,
    BitVec.getLsbD_ushiftRight]

theorem narrow_spec (v : I64) : snap.narrow v ⦃ s => s.val = clamp v.val ⦄ := by
  unfold snap.narrow
  have max : (core.convert.num.FromI64I32.from core.num.I32.MAX).val = 2147483647 := by
    rw [core.convert.num.FromI64I32.from_val_eq]; simp [core.num.I32.MAX, core.num.I32.MIN, I32.rMax, I32.rMin]
  have min : (core.convert.num.FromI64I32.from core.num.I32.MIN).val = -2147483648 := by
    rw [core.convert.num.FromI64I32.from_val_eq]; simp [core.num.I32.MAX, core.num.I32.MIN, I32.rMax, I32.rMin]
  simp only [lift, Std.bind_ok]
  split
  · have : 2147483647 < v.val := by scalar_tac
    simp only [WP.spec_ok]
    unfold clamp
    have : core.num.I32.MAX.val = 2147483647 := by simp [core.num.I32.MAX, core.num.I32.MIN, I32.rMax, I32.rMin]
    omega
  split
  · have : v.val < -2147483648 := by scalar_tac
    simp only [WP.spec_ok]
    unfold clamp
    have : core.num.I32.MIN.val = -2147483648 := by simp [core.num.I32.MAX, core.num.I32.MIN, I32.rMax, I32.rMin]
    omega
  have low : -2147483648 ≤ v.val := by scalar_tac
  have high : v.val ≤ 2147483647 := by scalar_tac
  rw [clamp_id low high]
  simp [core.num.I64.to_le_bytes, Array.index_usize, BitVec.toLEBytes,
    core.num.I32.from_le_bytes, Array.make, WP.spec_ok]
  exact (congrArg BitVec.toInt (four_bytes v.bv rfl)).trans
    (low_bytes v.bv (by simpa using low) (by simpa using high))

/-! ## The theorems -/

theorem scale_limit_spec : SCALE_LIMIT ⦃ l => l.val = 65536 ⦄ := by
  unfold SCALE_LIMIT
  step*

/-- `ratio` answers exactly for a positive canvas and a positive width of at most `2^16`. -/
theorem ratio_spec (p w : I32) :
    snap.ratio p w ⦃ o =>
      (∀ r, o = some r → Valid r ∧ r.pixels.val = p.val ∧ r.width.val = w.val) ∧
      (o = none ↔ ¬(0 < p.val ∧ 0 < w.val ∧ p.val ≤ 65536)) ⦄ := by
  unfold snap.ratio
  have zero : (0#i64).val = 0 := by simp
  simp only [lift, Std.bind_ok]
  have hp := core.convert.num.FromI64I32.from_val_eq p
  have hw := core.convert.num.FromI64I32.from_val_eq w
  have wmax : w.val ≤ 2147483647 := by scalar_tac
  have no : ¬(0 < p.val ∧ 0 < w.val ∧ p.val ≤ 65536) →
      (ok none : Result (Option snap.Ratio)) ⦃ o =>
        (∀ (r : snap.Ratio), o = some r → Valid r ∧ r.pixels.val = p.val ∧ r.width.val = w.val) ∧
        (o = none ↔ ¬(0 < p.val ∧ 0 < w.val ∧ p.val ≤ 65536)) ⦄ := by
    intro h
    simp only [WP.spec_ok]
    exact ⟨fun r e => (by cases e), fun _ => h, fun _ => trivial⟩
  split
  swap
  · have : ¬0 < p.val := by scalar_tac
    exact no (fun h => this h.1)
  split
  swap
  · have : ¬0 < w.val := by scalar_tac
    exact no (fun h => this h.2.1)
  apply WP.spec_bind scale_limit_spec
  intro l hl
  split
  swap
  · have : ¬p.val ≤ 65536 := by scalar_tac
    exact no (fun h => this h.2.2)
  have h1 : 0 < p.val := by scalar_tac
  have h2 : 0 < w.val := by scalar_tac
  have h3 : p.val ≤ 65536 := by scalar_tac
  simp only [WP.spec_ok]
  refine ⟨fun r e => ?_, fun e => (by cases e), fun h => absurd ⟨h1, h2, h3⟩ h⟩
  cases e
  unfold Valid
  dsimp only
  omega

theorem snap_spec (c : I32) (r : snap.Ratio) (v : Valid r) :
    snap.snap c r ⦃ s => s.val = clamp (pixel c.val r.pixels.val r.width.val) ⦄ := by
  obtain ⟨p0, p1, w0, w1⟩ := v
  have c0 : -2147483648 ≤ c.val := by scalar_tac
  have c1 : c.val ≤ 2147483648 := by scalar_tac
  have hc := core.convert.num.FromI64I32.from_val_eq c
  have cp := product_bound (a := c.val) (b := r.pixels.val) c0 c1 (by omega) p1 (by omega)
  have two : (2#i64).val = 2 := by simp
  unfold snap.snap
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_spec _ _ (by rw [hc]; omega) (by rw [hc]; omega))
  intro i1 h1
  rw [hc] at h1
  apply WP.spec_bind (times_spec i1 2#i64 (by rw [two]; omega) (by rw [two]; omega))
  intro scaled h2
  rw [two, h1] at h2
  have add := i64_sat_add scaled r.width (by omega) (by omega)
  apply WP.spec_bind (times_spec r.width 2#i64 (by rw [two]; omega) (by rw [two]; omega))
  intro d hd
  rw [two] at hd
  apply WP.spec_bind (floor_div_spec _ d (by omega))
  intro q hq
  refine WP.spec_mono (narrow_spec q) (fun s hs => ?_)
  rw [hs, hq, add, h2, hd]
  unfold pixel
  congr 2 <;> ring

/-! ### What follows from the formula -/

/-- Order and equality of coordinates survive snapping: one non-decreasing function moves every
coordinate, so joined endpoints stay joined. -/
theorem snap_monotone (c d : I32) (r : snap.Ratio) (v : Valid r) (h : c.val ≤ d.val)
    (x y : I32) (hx : snap.snap c r = ok x) (hy : snap.snap d r = ok y) : x.val ≤ y.val := by
  obtain ⟨x', ex, px⟩ := returns (snap_spec c r v)
  obtain ⟨y', ey, py⟩ := returns (snap_spec d r v)
  obtain rfl : x' = x := by simpa using ex.symm.trans hx
  obtain rfl : y' = y := by simpa using ey.symm.trans hy
  rw [px, py]
  exact clamp_mono (pixel_mono h (Int.le_of_lt v.1) v.2.2.1)

/-- A coordinate moves by at most half a device pixel, wherever its pixel fits an `i32`: twice
the width times the pixel is within the width of twice the coordinate times the pixels. -/
theorem snap_near (c : I32) (r : snap.Ratio) (v : Valid r)
    (low : -2147483648 ≤ pixel c.val r.pixels.val r.width.val)
    (high : pixel c.val r.pixels.val r.width.val ≤ 2147483647) :
    snap.snap c r ⦃ s =>
      -r.width.val < 2 * r.width.val * s.val - 2 * c.val * r.pixels.val ∧
      2 * r.width.val * s.val - 2 * c.val * r.pixels.val ≤ r.width.val ⦄ := by
  refine WP.spec_mono (snap_spec c r v) (fun s hs => ?_)
  rw [hs, clamp_id low high]
  exact pixel_near _ _ v.2.2.1

/-- `snap_whole`: at a whole ratio of `k` device pixels to the unit, the whole unit `u` snaps to
`k u`, so what stands on whole units does not move against anything else that does. -/
theorem snap_whole (c : I32) (r : snap.Ratio) (v : Valid r) (u k : Int)
    (unit : c.val = 1024 * u) (whole : 1024 * r.pixels.val = k * r.width.val)
    (low : -2147483648 ≤ k * u) (high : k * u ≤ 2147483647) :
    snap.snap c r ⦃ s => s.val = k * u ⦄ := by
  refine WP.spec_mono (snap_spec c r v) (fun s hs => ?_)
  rw [hs, unit, pixel_whole v.2.2.1 whole, clamp_id low high]

/-- A rule gets at least one device pixel; no rule stays none. -/
theorem snap_width_spec (w : I32) (r : snap.Ratio) (v : Valid r) :
    snap.snap_width w r ⦃ n =>
      (w.val ≤ 0 → n.val = 0) ∧
      (0 < w.val → n.val = max 1 (clamp (pixel w.val r.pixels.val r.width.val))) ⦄ := by
  unfold snap.snap_width
  split
  · have : w.val ≤ 0 := by scalar_tac
    simp only [WP.spec_ok]
    exact ⟨fun _ => by simp, fun h => by omega⟩
  have pos : 0 < w.val := by scalar_tac
  apply WP.spec_bind (snap_spec w r v)
  intro px hpx
  split
  · have : px.val < 1 := by scalar_tac
    simp only [WP.spec_ok]
    refine ⟨fun h => by omega, fun _ => ?_⟩
    have one : (1#i32).val = 1 := by simp
    omega
  · have : 1 ≤ px.val := by scalar_tac
    simp only [WP.spec_ok]
    exact ⟨fun h => by omega, fun _ => by omega⟩

theorem snap_width_positive (w : I32) (r : snap.Ratio) (v : Valid r) (h : 0 < w.val) :
    snap.snap_width w r ⦃ n => 1 ≤ n.val ⦄ := by
  refine WP.spec_mono (snap_width_spec w r v) (fun n hn => ?_)
  rw [hn.2 h]
  omega

/-- The coordinate that `c` snaps to. -/
def pixelOf (r : snap.Ratio) (c : I32) : Int := clamp (pixel c.val r.pixels.val r.width.val)

theorem pixelOf_mono {r : snap.Ratio} (v : Valid r) {c d : I32} (h : c.val ≤ d.val) :
    pixelOf r c ≤ pixelOf r d :=
  clamp_mono (pixel_mono h (Int.le_of_lt v.1) v.2.2.1)

/-- A rectangle that is not inverted comes out with each edge snapped. -/
theorem snap_rect_spec (rect : geom.Rect) (r : snap.Ratio) (v : Valid r)
    (ordered : Ordered rect) :
    snap.snap_rect rect r ⦃ s =>
      s.x0.val = pixelOf r rect.x0 ∧ s.y0.val = pixelOf r rect.y0 ∧
      s.x1.val = pixelOf r rect.x1 ∧ s.y1.val = pixelOf r rect.y1 ⦄ := by
  unfold snap.snap_rect
  apply WP.spec_bind (snap_spec rect.x0 r v)
  intro x0 h0
  apply WP.spec_bind (snap_spec rect.y0 r v)
  intro y0 h1
  apply WP.spec_bind (snap_spec rect.x1 r v)
  intro x1 h2
  apply WP.spec_bind (snap_spec rect.y1 r v)
  intro y1 h3
  have ox := pixelOf_mono v ordered.1
  have oy := pixelOf_mono v ordered.2
  unfold pixelOf at ox oy ⊢
  have nx : ¬x1 < x0 := by
    intro h
    have : x1.val < x0.val := by scalar_tac
    omega
  have ny : ¬y1 < y0 := by
    intro h
    have : y1.val < y0.val := by scalar_tac
    omega
  simp only [if_neg nx, if_neg ny, Std.bind_ok, WP.spec_ok]
  exact ⟨h0, h1, h2, h3⟩

/-- Rectangles with a line between them still have it once snapped: disjoint stays disjoint, on
either axis and either way round. -/
theorem snap_keeps_apart (a b a' b' : geom.Rect) (r : snap.Ratio) (v : Valid r)
    (ha : Ordered a) (hb : Ordered b) (ea : snap.snap_rect a r = ok a')
    (eb : snap.snap_rect b r = ok b') :
    (a.x1.val ≤ b.x0.val → a'.x1.val ≤ b'.x0.val) ∧
    (a.y1.val ≤ b.y0.val → a'.y1.val ≤ b'.y0.val) := by
  obtain ⟨x, ex, px⟩ := returns (snap_rect_spec a r v ha)
  obtain ⟨y, ey, py⟩ := returns (snap_rect_spec b r v hb)
  obtain rfl : x = a' := by simpa using ex.symm.trans ea
  obtain rfl : y = b' := by simpa using ey.symm.trans eb
  constructor
  · intro h
    rw [px.2.2.1, py.1]
    exact pixelOf_mono v h
  · intro h
    rw [px.2.2.2, py.2.1]
    exact pixelOf_mono v h

/-- What holds a rectangle still holds it once both are snapped. -/
theorem snap_keeps_within (outer inner outer' inner' : geom.Rect) (r : snap.Ratio) (v : Valid r)
    (ho : Ordered outer) (hi : Ordered inner) (eo : snap.snap_rect outer r = ok outer')
    (ei : snap.snap_rect inner r = ok inner') (h : Within outer inner) :
    Within outer' inner' := by
  obtain ⟨x, ex, px⟩ := returns (snap_rect_spec outer r v ho)
  obtain ⟨y, ey, py⟩ := returns (snap_rect_spec inner r v hi)
  obtain rfl : x = outer' := by simpa using ex.symm.trans eo
  obtain rfl : y = inner' := by simpa using ey.symm.trans ei
  unfold Within at h ⊢
  rw [px.1, px.2.1, px.2.2.1, px.2.2.2, py.1, py.2.1, py.2.2.1, py.2.2.2]
  exact ⟨pixelOf_mono v h.1, pixelOf_mono v h.2.1, pixelOf_mono v h.2.2.1,
    pixelOf_mono v h.2.2.2⟩

/-- The pixels a stroke covers across its line: as many as `snap_width` gives, starting at the
pixel nearest to where that many would lie centred, or as near as an `i32` allows. -/
theorem snap_span_spec (centre width : I32) (r : snap.Ratio) (v : Valid r) :
    snap.snap_span centre width r ⦃ p => ∃ n : I32, snap.snap_width width r = ok n ∧
      p.2.val = p.1.val + n.val ∧
      p.1.val = min (clamp ((2 * centre.val * r.pixels.val - n.val * r.width.val + r.width.val) /
        (2 * r.width.val))) (2147483647 - n.val) ⦄ := by
  unfold snap.snap_span
  obtain ⟨n, en, hn⟩ := returns (snap_width_spec width r v)
  obtain ⟨p0, p1, w0, w1⟩ := v
  have nn : 0 ≤ n.val ∧ n.val ≤ 2147483647 := by
    by_cases h : width.val ≤ 0
    · rw [hn.1 h]; omega
    · rw [hn.2 (by omega)]; unfold clamp; omega
  have c0 : -2147483648 ≤ centre.val := by scalar_tac
  have c1 : centre.val ≤ 2147483648 := by scalar_tac
  have hc := core.convert.num.FromI64I32.from_val_eq centre
  have hm := core.convert.num.FromI64I32.from_val_eq n
  have cp := product_bound (a := centre.val) (b := r.pixels.val) c0 c1 (by omega) p1 (by omega)
  have nw := product_bound (a := n.val) (b := r.width.val) (A := 2147483647) (B := 2147483647)
    (by omega) nn.2 (by omega) w1 (by omega)
  have two : (2#i64).val = 2 := by simp
  simp only [en, lift, Std.bind_ok]
  apply WP.spec_bind (times_spec _ _ (by rw [hc]; omega) (by rw [hc]; omega))
  intro i1 h1
  rw [hc] at h1
  apply WP.spec_bind (times_spec i1 2#i64 (by rw [two]; omega) (by rw [two]; omega))
  intro scaled h2
  rw [two, h1] at h2
  apply WP.spec_bind (times_spec _ r.width (by rw [hm]; omega) (by rw [hm]; omega))
  intro shift h3
  rw [hm] at h3
  have sub := i64_sat_sub scaled shift (by omega) (by omega)
  have add := i64_sat_add (core.num.I64.saturating_sub scaled shift) r.width (by omega) (by omega)
  apply WP.spec_bind (times_spec r.width 2#i64 (by rw [two]; omega) (by rw [two]; omega))
  intro d hd
  rw [two] at hd
  apply WP.spec_bind (floor_div_spec _ d (by omega))
  intro q hq
  apply WP.spec_bind (narrow_spec q)
  intro low hlow
  have max : core.num.I32.MAX.val = 2147483647 := by
    simp [core.num.I32.MAX, I32.rMax]
  have last : (core.num.I32.saturating_sub core.num.I32.MAX n).val = 2147483647 - n.val := by
    rw [saturating_sub_val, max]; unfold clamp; omega
  have value : low.val = clamp ((2 * centre.val * r.pixels.val - n.val * r.width.val + r.width.val) /
      (2 * r.width.val)) := by
    rw [hlow, hq, add, sub, h2, h3, hd]
    congr 2 <;> ring
  have low_ge : -2147483648 ≤ low.val := by rw [hlow]; unfold clamp; omega
  -- The clamp to the last start, and then the end without saturation.
  have finish : ∀ x : I32, x.val = min low.val (2147483647 - n.val) →
      (ok (x, core.num.I32.saturating_add x n) : Result (I32 × I32)) ⦃ p => ∃ m : I32,
        (ok n : Result I32) = ok m ∧ p.2.val = p.1.val + m.val ∧
        p.1.val = min (clamp ((2 * centre.val * r.pixels.val - m.val * r.width.val +
          r.width.val) / (2 * r.width.val))) (2147483647 - m.val) ⦄ := by
    intro x hx
    simp only [WP.spec_ok]
    refine ⟨n, rfl, ?_, by rw [hx, value]⟩
    have top : x.val + n.val ≤ 2147483647 := by omega
    have bottom : -2147483648 ≤ x.val + n.val := by
      rw [hx]; omega
    rw [i32_sat_add x n bottom top]
  split
  · have : (core.num.I32.saturating_sub core.num.I32.MAX n).val < low.val := by scalar_tac
    simp only [Std.bind_ok]
    exact finish _ (by rw [last] at this ⊢; omega)
  · have : low.val ≤ (core.num.I32.saturating_sub core.num.I32.MAX n).val := by scalar_tac
    simp only [Std.bind_ok]
    exact finish _ (by rw [last] at this; omega)

end Tympan.Kernel
