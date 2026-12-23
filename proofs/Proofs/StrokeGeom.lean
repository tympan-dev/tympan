import Mathlib.Order.Interval.Set.OrdConnected
import Mathlib.Algebra.Order.Field.Basic
import Mathlib.Algebra.Order.Field.Rat
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Ring

/-!
# When a segment meets an open rectangle

The mathematics under the stroke predicate, over the rationals and with nothing of the kernel in
it: the segment from `a` along `d` meets the open rectangle exactly when both spans overlap and,
for a segment that is not a point, the rectangle has corners on both sides of its line.
-/

namespace Tympan.Kernel.Seg

/-- Which side of the line through `(ax, ay)` with direction `(dx, dy)` the point `(x, y)` is on. -/
def side (ax ay dx dy x y : ℚ) : ℚ := dx * (y - ay) - dy * (x - ax)

/-- Some point of the segment is strictly inside the rectangle. -/
def Hit (ax ay dx dy X0 Y0 X1 Y1 : ℚ) : Prop :=
  ∃ t : ℚ, 0 ≤ t ∧ t ≤ 1 ∧ X0 < ax + t * dx ∧ ax + t * dx < X1 ∧ Y0 < ay + t * dy ∧ ay + t * dy < Y1

/-- What the kernel tests. -/
def Separated (ax ay dx dy X0 Y0 X1 Y1 : ℚ) : Prop :=
  (X0 < max ax (ax + dx) ∧ min ax (ax + dx) < X1) ∧
  (Y0 < max ay (ay + dy) ∧ min ay (ay + dy) < Y1) ∧
  ((dx = 0 ∧ dy = 0) ∨
    ((0 < side ax ay dx dy X0 Y0 ∨ 0 < side ax ay dx dy X1 Y0 ∨
        0 < side ax ay dx dy X1 Y1 ∨ 0 < side ax ay dx dy X0 Y1) ∧
     (side ax ay dx dy X0 Y0 < 0 ∨ side ax ay dx dy X1 Y0 < 0 ∨
        side ax ay dx dy X1 Y1 < 0 ∨ side ax ay dx dy X0 Y1 < 0)))

/-- Three convex sets of a line that meet two by two have a point in common. -/
theorem helly {S T U : Set ℚ} (hS : S.OrdConnected) (hT : T.OrdConnected) (hU : U.OrdConnected)
    (st : (S ∩ T).Nonempty) (su : (S ∩ U).Nonempty) (tu : (T ∩ U).Nonempty) :
    ∃ q, q ∈ S ∧ q ∈ T ∧ q ∈ U := by
  obtain ⟨a, aS, aT⟩ := st
  obtain ⟨b, bS, bU⟩ := su
  obtain ⟨c, cT, cU⟩ := tu
  have between : ∀ {V : Set ℚ}, V.OrdConnected → ∀ {x y z}, x ∈ V → y ∈ V → x ≤ z → z ≤ y →
      z ∈ V := fun h _ _ _ hx hy h1 h2 => h.out hx hy ⟨h1, h2⟩
  -- The middle one of the three is in all three sets.
  have order : (a ≤ b ∧ b ≤ c) ∨ (c ≤ b ∧ b ≤ a) ∨ (b ≤ a ∧ a ≤ c) ∨ (c ≤ a ∧ a ≤ b) ∨
      (a ≤ c ∧ c ≤ b) ∨ (b ≤ c ∧ c ≤ a) := by
    rcases le_total a b with h | h <;> rcases le_total b c with h' | h' <;>
      rcases le_total a c with h'' | h'' <;> tauto
  rcases order with ⟨h, h'⟩ | ⟨h, h'⟩ | ⟨h, h'⟩ | ⟨h, h'⟩ | ⟨h, h'⟩ | ⟨h, h'⟩
  · exact ⟨b, bS, between hT aT cT h h', bU⟩
  · exact ⟨b, bS, between hT cT aT h h', bU⟩
  · exact ⟨a, aS, aT, between hU bU cU h h'⟩
  · exact ⟨a, aS, aT, between hU cU bU h h'⟩
  · exact ⟨c, between hS aS bS h h', cT, cU⟩
  · exact ⟨c, between hS bS aS h h', cT, cU⟩

/-- A closed segment of a line that reaches into an open interval has a point in it. -/
theorem reaches (a d X0 X1 : ℚ) (hX : X0 < X1) (h0 : X0 < max a (a + d)) (h1 : min a (a + d) < X1) :
    ∃ t : ℚ, 0 ≤ t ∧ t ≤ 1 ∧ X0 < a + t * d ∧ a + t * d < X1 := by
  have key : ∃ q, min a (a + d) ≤ q ∧ q ≤ max a (a + d) ∧ X0 < q ∧ q < X1 := by
    refine ⟨max (min a (a + d)) (min ((X0 + X1) / 2) (max a (a + d))), le_max_left _ _,
      max_le min_le_max (min_le_right _ _), ?_, ?_⟩
    · exact lt_of_lt_of_le (lt_min (by linarith) h0) (le_max_right _ _)
    · exact max_lt h1 (lt_of_le_of_lt (min_le_left _ _) (by linarith))
  obtain ⟨q, q0, q1, q2, q3⟩ := key
  by_cases hd : d = 0
  · subst hd
    simp only [add_zero, min_self, max_self] at q0 q1
    have : q = a := le_antisymm q1 q0
    subst this
    exact ⟨0, le_refl _, by norm_num, by simpa using q2, by simpa using q3⟩
  refine ⟨(q - a) / d, ?_, ?_, ?_, ?_⟩
  rotate_left 2
  · rw [div_mul_cancel₀ _ hd]; linarith
  · rw [div_mul_cancel₀ _ hd]; linarith
  all_goals
    rcases lt_or_gt_of_ne hd with hn | hp
    · rw [min_eq_right (by linarith)] at q0
      rw [max_eq_left (by linarith)] at q1
      first
        | exact div_nonneg_of_nonpos (by linarith) hn.le
        | rw [div_le_one_of_neg hn]; linarith
    · rw [min_eq_left (by linarith)] at q0
      rw [max_eq_right (by linarith)] at q1
      first
        | exact div_nonneg (by linarith) hp.le
        | rw [div_le_one hp]; linarith

/-- The values of `t` whose point has a coordinate strictly inside an interval are convex. -/
theorem convex_inside (a d X0 X1 : ℚ) : {t : ℚ | X0 < a + t * d ∧ a + t * d < X1}.OrdConnected := by
  refine ⟨fun x hx y hy z hz => ?_⟩
  obtain ⟨hz0, hz1⟩ := hz
  simp only [Set.mem_ofPred_eq] at hx hy ⊢
  rcases le_total 0 d with hd | hd
  · have l := mul_le_mul_of_nonneg_right hz0 hd
    have u := mul_le_mul_of_nonneg_right hz1 hd
    exact ⟨by linarith [hx.1], by linarith [hy.2]⟩
  · have l := mul_le_mul_of_nonpos_right hz0 hd
    have u := mul_le_mul_of_nonpos_right hz1 hd
    exact ⟨by linarith [hy.1], by linarith [hx.2]⟩

/-- A line with corners of the rectangle on both sides passes through its inside. -/
theorem crosses (ax ay dx dy X0 Y0 X1 Y1 : ℚ) (hX : X0 < X1) (hY : Y0 < Y1)
    (hd : ¬(dx = 0 ∧ dy = 0))
    (pos : ∃ x y, X0 ≤ x ∧ x ≤ X1 ∧ Y0 ≤ y ∧ y ≤ Y1 ∧ 0 < side ax ay dx dy x y)
    (neg : ∃ x y, X0 ≤ x ∧ x ≤ X1 ∧ Y0 ≤ y ∧ y ≤ Y1 ∧ side ax ay dx dy x y < 0) :
    ∃ t : ℚ, X0 < ax + t * dx ∧ ax + t * dx < X1 ∧ Y0 < ay + t * dy ∧ ay + t * dy < Y1 := by
  -- A point of the line strictly inside: on the way from the centre to a corner of the other side.
  have point : ∃ qx qy, X0 < qx ∧ qx < X1 ∧ Y0 < qy ∧ qy < Y1 ∧ side ax ay dx dy qx qy = 0 := by
    set mx := (X0 + X1) / 2 with hmx
    set my := (Y0 + Y1) / 2 with hmy
    have mx0 : X0 < mx := by rw [hmx]; linarith
    have mx1 : mx < X1 := by rw [hmx]; linarith
    have my0 : Y0 < my := by rw [hmy]; linarith
    have my1 : my < Y1 := by rw [hmy]; linarith
    set m := side ax ay dx dy mx my with hm
    have towards : ∀ cx cy, X0 ≤ cx → cx ≤ X1 → Y0 ≤ cy → cy ≤ Y1 →
        (0 < m ∧ side ax ay dx dy cx cy < 0) ∨ (m < 0 ∧ 0 < side ax ay dx dy cx cy) →
        ∃ qx qy, X0 < qx ∧ qx < X1 ∧ Y0 < qy ∧ qy < Y1 ∧ side ax ay dx dy qx qy = 0 := by
      intro cx cy c0 c1 c2 c3 h
      set c := side ax ay dx dy cx cy with hc
      have hne : m - c ≠ 0 := by
        rcases h with ⟨h1, h2⟩ | ⟨h1, h2⟩
        · exact ne_of_gt (by linarith)
        · exact ne_of_lt (by linarith)
      set s := m / (m - c) with hs
      have s01 : 0 < s ∧ s < 1 := by
        rcases h with ⟨h1, h2⟩ | ⟨h1, h2⟩
        · have p : 0 < m - c := by linarith
          exact ⟨div_pos h1 p, (div_lt_one p).mpr (by linarith)⟩
        · have p : m - c < 0 := by linarith
          exact ⟨div_pos_of_neg_of_neg h1 p, (div_lt_one_of_neg p).mpr (by linarith)⟩
      have between : ∀ {lo hi m' c' : ℚ}, lo < m' → m' < hi → lo ≤ c' → c' ≤ hi →
          lo < m' + s * (c' - m') ∧ m' + s * (c' - m') < hi := by
        intro lo hi m' c' a b d e
        have e1 : m' + s * (c' - m') = (1 - s) * m' + s * c' := by ring
        have p : 0 < 1 - s := by linarith [s01.2]
        constructor
        · have u := mul_lt_mul_of_pos_left a p
          have v := mul_le_mul_of_nonneg_left d s01.1.le
          rw [e1]; linarith
        · have u := mul_lt_mul_of_pos_left b p
          have v := mul_le_mul_of_nonneg_left e s01.1.le
          rw [e1]; linarith
      have bx := between mx0 mx1 c0 c1
      have by' := between my0 my1 c2 c3
      refine ⟨_, _, bx.1, bx.2, by'.1, by'.2, ?_⟩
      have affine : side ax ay dx dy (mx + s * (cx - mx)) (my + s * (cy - my)) =
          m + s * (c - m) := by
        rw [hm, hc]; unfold side; ring
      rw [affine, hs]
      field_simp
      ring
    rcases lt_trichotomy m 0 with h | h | h
    · obtain ⟨x, y, a, b, c, d, e⟩ := pos
      exact towards x y a b c d (Or.inr ⟨h, e⟩)
    · exact ⟨mx, my, mx0, mx1, my0, my1, by rw [← hm]; exact h⟩
    · obtain ⟨x, y, a, b, c, d, e⟩ := neg
      exact towards x y a b c d (Or.inl ⟨h, e⟩)
  obtain ⟨qx, qy, a, b, c, d, z⟩ := point
  unfold side at z
  by_cases hx : dx = 0
  · have hy : dy ≠ 0 := fun h => hd ⟨hx, h⟩
    have : qx = ax := by
      rw [hx] at z
      have : dy * (qx - ax) = 0 := by linarith
      rcases mul_eq_zero.mp this with h | h
      · exact absurd h hy
      · linarith
    refine ⟨(qy - ay) / dy, ?_⟩
    rw [hx, div_mul_cancel₀ _ hy]
    simp only [mul_zero, add_zero]
    exact ⟨this ▸ a, this ▸ b, by linarith, by linarith⟩
  · have e : ay + (qx - ax) / dx * dy = qy := by
      field_simp
      linarith
    refine ⟨(qx - ax) / dx, ?_⟩
    rw [e, div_mul_cancel₀ _ hx]
    exact ⟨by linarith, by linarith, c, d⟩

theorem hit_iff (ax ay dx dy X0 Y0 X1 Y1 : ℚ) (hX : X0 < X1) (hY : Y0 < Y1) :
    Hit ax ay dx dy X0 Y0 X1 Y1 ↔ Separated ax ay dx dy X0 Y0 X1 Y1 := by
  constructor
  · rintro ⟨t, t0, t1, x0, x1, y0, y1⟩
    have span : ∀ a d : ℚ, min a (a + d) ≤ a + t * d ∧ a + t * d ≤ max a (a + d) := by
      intro a d
      have u : (0 : ℚ) ≤ 1 - t := by linarith
      rcases le_total 0 d with h | h
      · have p := mul_nonneg t0 h
        have q := mul_nonneg u h
        rw [min_eq_left (by linarith), max_eq_right (by linarith)]
        exact ⟨by linarith, by linarith⟩
      · have p := mul_nonpos_of_nonneg_of_nonpos t0 h
        have q := mul_nonpos_of_nonneg_of_nonpos u h
        rw [min_eq_right (by linarith), max_eq_left (by linarith)]
        exact ⟨by linarith, by linarith⟩
    refine ⟨⟨lt_of_lt_of_le x0 (span ax dx).2, lt_of_le_of_lt (span ax dx).1 x1⟩,
      ⟨lt_of_lt_of_le y0 (span ay dy).2, lt_of_le_of_lt (span ay dy).1 y1⟩, ?_⟩
    by_cases hd : dx = 0 ∧ dy = 0
    · exact Or.inl hd
    refine Or.inr ?_
    -- The side function is zero at the point, so some corner is above it and some below.
    have zero : side ax ay dx dy (ax + t * dx) (ay + t * dy) = 0 := by unfold side; ring
    have value : ∀ x y, side ax ay dx dy x y =
        dx * (y - (ay + t * dy)) - dy * (x - (ax + t * dx)) := by
      intro x y
      have : side ax ay dx dy x y - side ax ay dx dy (ax + t * dx) (ay + t * dy) =
          dx * (y - (ay + t * dy)) - dy * (x - (ax + t * dx)) := by unfold side; ring
      linarith
    constructor
    all_goals
      rcases lt_trichotomy dx 0 with hx | hx | hx <;> rcases lt_trichotomy dy 0 with hy | hy | hy
      all_goals
        try (subst hx; subst hy; exact absurd ⟨rfl, rfl⟩ hd)
      all_goals
        simp only [value]
        have a := sub_neg.mpr x0
        have b := sub_pos.mpr x1
        have c := sub_neg.mpr y0
        have d := sub_pos.mpr y1
        first
          | left; nlinarith
          | right; left; nlinarith
          | right; right; left; nlinarith
          | right; right; right; nlinarith
  · rintro ⟨⟨x0, x1⟩, ⟨y0, y1⟩, h⟩
    rcases h with ⟨hx, hy⟩ | ⟨pos, neg⟩
    · subst hx hy
      simp only [add_zero, max_self, min_self] at x0 x1 y0 y1
      exact ⟨0, le_refl _, by norm_num, by simpa using x0, by simpa using x1, by simpa using y0,
        by simpa using y1⟩
    by_cases hd : dx = 0 ∧ dy = 0
    · obtain ⟨hx, hy⟩ := hd
      exfalso
      subst hx hy
      simp [side] at pos
    have corner : ∀ (p : ℚ → Prop),
        (p (side ax ay dx dy X0 Y0) ∨ p (side ax ay dx dy X1 Y0) ∨
          p (side ax ay dx dy X1 Y1) ∨ p (side ax ay dx dy X0 Y1)) →
        ∃ x y, X0 ≤ x ∧ x ≤ X1 ∧ Y0 ≤ y ∧ y ≤ Y1 ∧ p (side ax ay dx dy x y) := by
      intro p h
      rcases h with h | h | h | h
      · exact ⟨_, _, le_refl _, hX.le, le_refl _, hY.le, h⟩
      · exact ⟨_, _, hX.le, le_refl _, le_refl _, hY.le, h⟩
      · exact ⟨_, _, hX.le, le_refl _, hY.le, le_refl _, h⟩
      · exact ⟨_, _, le_refl _, hX.le, hY.le, le_refl _, h⟩
    obtain ⟨t, a, b, c, d⟩ := crosses ax ay dx dy X0 Y0 X1 Y1 hX hY hd
      (corner (fun v => 0 < v) pos) (corner (fun v => v < 0) neg)
    have whole : ({t : ℚ | 0 ≤ t ∧ t ≤ 1}).OrdConnected :=
      ⟨fun x hx y hy z hz => ⟨le_trans hx.1 hz.1, le_trans hz.2 hy.2⟩⟩
    obtain ⟨q, ⟨q0, q1⟩, ⟨q2, q3⟩, q4, q5⟩ :=
      helly (convex_inside ax dx X0 X1) (convex_inside ay dy Y0 Y1) whole
        ⟨t, ⟨a, b⟩, c, d⟩
        (by
          obtain ⟨u, u0, u1, u2, u3⟩ := reaches ax dx X0 X1 hX x0 x1
          exact ⟨u, ⟨u2, u3⟩, u0, u1⟩)
        (by
          obtain ⟨u, u0, u1, u2, u3⟩ := reaches ay dy Y0 Y1 hY y0 y1
          exact ⟨u, ⟨u2, u3⟩, u0, u1⟩)
    exact ⟨q, q4, q5, q0, q1, q2, q3⟩

end Tympan.Kernel.Seg
