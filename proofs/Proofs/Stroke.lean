import Proofs.Arith
import Proofs.Check
import Proofs.StrokeGeom

/-!
# The rules about strokes

A stroke's ink is taken to be the square of its half width swept along the segment from `a` to
`b`. `stroke_meets_iff`: the predicate is true exactly when some point of that ink, at rational
coordinates, is less than the ink gap from the label on both axes. Each rule reports every group
that breaks it: the strokes are listed by group, so one pass that reports the first stroke of a
group speaks for them all.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## What the rules talk about -/

/-- The ink gap, one scene unit in sub-units. -/
def inkGap : Int := 1024

/-- `(x, y)` is a point of the stroke's ink: within its half width of a point of the segment. -/
def Sweeps (st : scene.Stroke) (x y : ℚ) : Prop :=
  ∃ t : ℚ, 0 ≤ t ∧ t ≤ 1 ∧
    |x - (st.a.x.val + t * ((st.b.x.val : ℚ) - st.a.x.val))| ≤ st.half.val ∧
    |y - (st.a.y.val + t * ((st.b.y.val : ℚ) - st.a.y.val))| ≤ st.half.val

/-- `(x, y)` is less than the ink gap from the rectangle on both axes. -/
def Nearby (r : geom.Rect) (x y : ℚ) : Prop :=
  (r.x0.val : ℚ) - inkGap < x ∧ x < r.x1.val + inkGap ∧
  (r.y0.val : ℚ) - inkGap < y ∧ y < r.y1.val + inkGap

/-- The stroke's ink comes within the gap of a rectangle that has area. -/
def Comes (st : scene.Stroke) (r : geom.Rect) : Prop :=
  (r.x0.val < r.x1.val ∧ r.y0.val < r.y1.val) ∧ ∃ x y : ℚ, Sweeps st x y ∧ Nearby r x y

/-- The stroke's ink is inside `outer`. -/
def InkWithin (outer : geom.Rect) (st : scene.Stroke) : Prop :=
  outer.x0.val ≤ min st.a.x.val st.b.x.val - st.half.val ∧
  outer.y0.val ≤ min st.a.y.val st.b.y.val - st.half.val ∧
  max st.a.x.val st.b.x.val + st.half.val ≤ outer.x1.val ∧
  max st.a.y.val st.b.y.val + st.half.val ≤ outer.y1.val

/-- The stroke's ink is in the slot of the box it belongs to, if it belongs to one. -/
def HeldByParent (s : scene.Scene) (st : scene.Stroke) : Prop :=
  ∀ (p : Usize) parent, st.parent = some p → s.items.val[p.val]? = some parent →
    InkWithin parent.slot st

/-- A stroke of a group that leaves the canvas. -/
def StrokeOut (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧ ¬InkWithin s.canvas st ∧
    v = (.StrokeOutsideCanvas, st.group.val, none)

/-- A stroke of a group that leaves its box. -/
def StrokeLoose (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧ ¬HeldByParent s st ∧
    v = (.StrokeOutsideParent, st.group.val, st.parent.map (fun x : Usize => x.val))

/-- A stroke of a group within the gap of label `i`. -/
def OnLabel (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ (it : scene.Item) (k : Nat) (st : scene.Stroke), s.items.val[i]? = some it ∧
    it.role = .Label ∧ s.strokes.val[k]? = some st ∧ Comes st (roomOf it) ∧
    v = (.LabelOnStroke, i, some st.group.val)

/-- Group `group` is listed in `s.groups` as a non-`PassBox` group (`Line` or `Arrow`). -/
def BlocksBoxes (s : scene.Scene) (group : Nat) : Prop :=
  ∃ (k : Nat) (entry : scene.StrokeGroup), s.groups.val[k]? = some entry ∧
    entry.group.val = group ∧ entry.kind ≠ .PassBox

/-- Box `box_index` is the stroke's `parent` or an ancestor of it. -/
def HoldsStroke (s : scene.Scene) (box_index : Nat) (parent : Option Usize) : Prop :=
  ∃ p : Usize, parent = some p ∧ (box_index = p.val ∨ Anc s box_index p.val)

/-- A stroke of a non-`PassBox` group within `INK_GAP` of foreign box `i`. -/
def OnBox (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ (it : scene.Item) (k : Nat) (st : scene.Stroke), s.items.val[i]? = some it ∧
    it.role = .Box ∧ s.strokes.val[k]? = some st ∧ BlocksBoxes s st.group.val ∧
    ¬HoldsStroke s i st.parent ∧ Comes st it.rect ∧
    v = (.StrokeThroughBox, i, some st.group.val)

/-- Whether the endpoint square around `p` of half-width `half` touches or overlaps the ink box
of some stroke belonging to `target`. -/
def EndTouchesGroup (s : scene.Scene) (p : geom.Point) (half : Int) (target : Nat) : Prop :=
  ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧ st.group.val = target ∧
    min st.a.x.val st.b.x.val - st.half.val ≤ p.x.val + half ∧
    p.x.val - half ≤ max st.a.x.val st.b.x.val + st.half.val ∧
    min st.a.y.val st.b.y.val - st.half.val ≤ p.y.val + half ∧
    p.y.val - half ≤ max st.a.y.val st.b.y.val + st.half.val

/-- `first` and `last` are the first and last strokes of `group` in `s.strokes`. -/
def GroupEnds (s : scene.Scene) (group : Nat) (first last : scene.Stroke) : Prop :=
  ∃ kf kl : Nat, kf ≤ kl ∧
    s.strokes.val[kf]? = some first ∧ first.group.val = group ∧
    s.strokes.val[kl]? = some last ∧ last.group.val = group ∧
    ∀ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st → st.group.val = group →
      kf ≤ k ∧ k ≤ kl

/-- Arrow group `group` has at least one stroke, its first stroke's start touches `from_g`, and
its last stroke's end touches `to_g`. -/
def ArrowJoined (s : scene.Scene) (group from_g to_g : Nat) : Prop :=
  ∃ first last, GroupEnds s group first last ∧
    EndTouchesGroup s first.a first.half.val from_g ∧
    EndTouchesGroup s last.b last.half.val to_g

/-- G009 for an arrow stroke group at index `k` in `s.groups`. -/
def ArrowBroken (s : scene.Scene) (k : Nat) (v : Subject) : Prop :=
  ∃ (entry : scene.StrokeGroup) (fg tg : Usize), s.groups.val[k]? = some entry ∧
    entry.kind = .Arrow fg tg ∧ ¬ArrowJoined s entry.group.val fg.val tg.val ∧
    v = (.StrokeBroken, entry.group.val, none)

/-- Ink within a rectangle has every point of it there. -/
theorem sweeps_within {outer : geom.Rect} {st : scene.Stroke} (h : InkWithin outer st) {x y : ℚ}
    (swept : Sweeps st x y) : (outer.x0.val : ℚ) ≤ x ∧ x ≤ outer.x1.val ∧
      (outer.y0.val : ℚ) ≤ y ∧ y ≤ outer.y1.val := by
  obtain ⟨t, t0, t1, sx, sy⟩ := swept
  rw [abs_le] at sx sy
  obtain ⟨a, b, c, d⟩ := h
  have axis : ∀ (p q h : Int) (lo hi : Int) (z : ℚ), lo ≤ min p q - h → max p q + h ≤ hi →
      -(h : ℚ) ≤ z - (p + t * ((q : ℚ) - p)) → z - (p + t * ((q : ℚ) - p)) ≤ h →
      (lo : ℚ) ≤ z ∧ z ≤ hi := by
    intro p q h lo hi z l u s1 s2
    have l' : (lo : ℚ) ≤ min (p : ℚ) q - h := by exact_mod_cast l
    have u' : max (p : ℚ) q + h ≤ (hi : ℚ) := by exact_mod_cast u
    have m1 := min_le_left (p : ℚ) q
    have m2 := min_le_right (p : ℚ) q
    have n1 := le_max_left (p : ℚ) q
    have n2 := le_max_right (p : ℚ) q
    have u0 : (0 : ℚ) ≤ 1 - t := by linarith
    have low : min (p : ℚ) q ≤ p + t * ((q : ℚ) - p) := by
      have e1 := mul_le_mul_of_nonneg_left m1 u0
      have e2 := mul_le_mul_of_nonneg_left m2 t0
      linarith
    have high : p + t * ((q : ℚ) - p) ≤ max (p : ℚ) q := by
      have e1 := mul_le_mul_of_nonneg_left n1 u0
      have e2 := mul_le_mul_of_nonneg_left n2 t0
      linarith
    exact ⟨by linarith, by linarith⟩
  have ex := axis _ _ _ _ _ x a c sx.1 sx.2
  have ey := axis _ _ _ _ _ y b d sy.1 sy.2
  exact ⟨ex.1, ex.2, ey.1, ey.2⟩

/-! ## The predicate -/

/-- The ink gap comes to the grown rectangle by way of the half width. -/
theorem comes_iff (st : scene.Stroke) (r : geom.Rect) (half : 0 ≤ st.half.val)
    (hx : r.x0.val < r.x1.val) (hy : r.y0.val < r.y1.val) :
    Comes st r ↔ Seg.Hit st.a.x.val st.a.y.val ((st.b.x.val : ℚ) - st.a.x.val)
      ((st.b.y.val : ℚ) - st.a.y.val)
      (r.x0.val - (st.half.val + inkGap)) (r.y0.val - (st.half.val + inkGap))
      (r.x1.val + (st.half.val + inkGap)) (r.y1.val + (st.half.val + inkGap)) := by
  have h0 : (0 : ℚ) ≤ st.half.val := by exact_mod_cast half
  have qx : (r.x0.val : ℚ) < r.x1.val := by exact_mod_cast hx
  have qy : (r.y0.val : ℚ) < r.y1.val := by exact_mod_cast hy
  have gap : (0 : ℚ) < inkGap := by norm_num [inkGap]
  -- Along one axis: a point within the half width of `p` and within the gap of the label.
  have axis : ∀ (p h g lo hi : ℚ), 0 ≤ h → 0 < g → lo < hi → lo - (h + g) < p →
      p < hi + (h + g) → ∃ x, |x - p| ≤ h ∧ lo - g < x ∧ x < hi + g := by
    intro p h g lo hi h0 g0 lh a b
    refine ⟨max (p - h) (min ((lo + hi) / 2) (p + h)), ?_, ?_, ?_⟩
    · rw [abs_le]
      have u : p - h ≤ max (p - h) (min ((lo + hi) / 2) (p + h)) := le_max_left _ _
      have v : max (p - h) (min ((lo + hi) / 2) (p + h)) ≤ p + h :=
        max_le (by linarith) (min_le_right _ _)
      exact ⟨by linarith, by linarith⟩
    · exact lt_of_lt_of_le (lt_min (by linarith) (by linarith)) (le_max_right _ _)
    · exact max_lt (by linarith) (lt_of_le_of_lt (min_le_left _ _) (by linarith))
  constructor
  · rintro ⟨_, x, y, ⟨t, t0, t1, sx, sy⟩, n0, n1, n2, n3⟩
    rw [abs_le] at sx sy
    exact ⟨t, t0, t1, by linarith [sx.2], by linarith [sx.1], by linarith [sy.2],
      by linarith [sy.1]⟩
  · rintro ⟨t, t0, t1, a, b, c, d⟩
    obtain ⟨x, x0, x1, x2⟩ := axis _ _ _ _ _ h0 gap qx a b
    obtain ⟨y, y0, y1, y2⟩ := axis _ _ _ _ _ h0 gap qy c d
    exact ⟨⟨hx, hy⟩, x, y, ⟨t, t0, t1, x0, y0⟩, x1, x2, y1, y2⟩

theorem stroke_greater_spec (a b : I32) :
    stroke.greater a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold stroke.greater
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem stroke_lesser_spec (a b : I32) :
    stroke.lesser a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold stroke.lesser
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem i64_of_i32 (a : I32) : (core.convert.num.FromI64I32.from a).val = a.val := by
  simp

/-- A product of two bounded integers is bounded. -/
theorem mul_bound {a b m n : Int} (ha : -m ≤ a) (ha' : a ≤ m) (hb : -n ≤ b) (hb' : b ≤ n) :
    -(m * n) ≤ a * b ∧ a * b ≤ m * n := by
  have h : |a * b| ≤ m * n := by
    rw [abs_mul]
    exact mul_le_mul (abs_le.mpr ⟨ha, ha'⟩) (abs_le.mpr ⟨hb, hb'⟩) (abs_nonneg _) (by omega)
  exact abs_le.mp h

theorem side_spec (a b : geom.Point) (x y : I64) (ha : PointInRange a) (hb : PointInRange b)
    (hx : -268435456 ≤ x.val ∧ x.val ≤ 268435456) (hy : -268435456 ≤ y.val ∧ y.val ≤ 268435456) :
    stroke.side a b x y ⦃ r => r.val =
      (b.x.val - a.x.val) * (y.val - a.y.val) - (b.y.val - a.y.val) * (x.val - a.x.val) ⦄ := by
  unfold PointInRange InRange Admissible limit at ha hb
  dsimp only at ha hb
  unfold stroke.side
  simp only [lift, Std.bind_ok]
  have along : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from b.x)
      (core.convert.num.FromI64I32.from a.x)).val = b.x.val - a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have down : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from b.y)
      (core.convert.num.FromI64I32.from a.y)).val = b.y.val - a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have v : (core.num.I64.saturating_sub y (core.convert.num.FromI64I32.from a.y)).val =
      y.val - a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have u : (core.num.I64.saturating_sub x (core.convert.num.FromI64I32.from a.x)).val =
      x.val - a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have one := mul_bound (a := b.x.val - a.x.val) (b := y.val - a.y.val) (m := 268435456)
    (n := 536870912) (by omega) (by omega) (by omega) (by omega)
  have two := mul_bound (a := b.y.val - a.y.val) (b := x.val - a.x.val) (m := 268435456)
    (n := 536870912) (by omega) (by omega) (by omega) (by omega)
  apply WP.spec_bind (times_spec _ _ (by rw [along, v]; omega) (by rw [along, v]; omega))
  intro p hp
  apply WP.spec_bind (times_spec _ _ (by rw [down, u]; omega) (by rw [down, u]; omega))
  intro q hq
  rw [along, v] at hp
  rw [down, u] at hq
  simp only [WP.spec_ok]
  rw [i64_sat_sub] <;> omega

theorem any_positive_spec (a b c d : I64) :
    stroke.any_positive a b c d ⦃ r => (r = true ↔ 0 < a.val ∨ 0 < b.val ∨ 0 < c.val ∨ 0 < d.val) ⦄ := by
  unfold stroke.any_positive
  repeat' split
  all_goals simp only [WP.spec_ok, decide_eq_true_eq, true_iff]
  all_goals scalar_tac

theorem any_negative_spec (a b c d : I64) :
    stroke.any_negative a b c d ⦃ r => (r = true ↔ a.val < 0 ∨ b.val < 0 ∨ c.val < 0 ∨ d.val < 0) ⦄ := by
  unfold stroke.any_negative
  repeat' split
  all_goals simp only [WP.spec_ok, decide_eq_true_eq, true_iff]
  all_goals scalar_tac

theorem spans_spec (a b : I32) (low high : I64) :
    stroke.spans a b low high ⦃ r => (r = true ↔
      low.val < max a.val b.val ∧ min a.val b.val < high.val) ⦄ := by
  unfold stroke.spans
  apply WP.spec_bind (stroke_greater_spec a b)
  intro g hg
  simp only [lift, Std.bind_ok]
  split
  · rename_i h
    have h' : low.val < max a.val b.val := by
      have : low.val < (core.convert.num.FromI64I32.from g).val := by scalar_tac
      rw [i64_of_i32] at this
      omega
    apply WP.spec_bind (stroke_lesser_spec a b)
    intro l hl
    simp only [Std.bind_ok, WP.spec_ok, decide_eq_true_eq]
    have e : (core.convert.num.FromI64I32.from l).val = min a.val b.val := by
      rw [i64_of_i32, hl]
    constructor
    · intro t
      exact ⟨h', by scalar_tac⟩
    · intro t
      scalar_tac
  · rename_i h
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    have : (core.convert.num.FromI64I32.from g).val ≤ low.val := by scalar_tac
    rw [i64_of_i32] at this
    omega

theorem is_point_spec (st : scene.Stroke) :
    stroke.is_point st ⦃ r => (r = true ↔ st.a.x.val = st.b.x.val ∧ st.a.y.val = st.b.y.val) ⦄ := by
  unfold stroke.is_point
  split
  · simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    scalar_tac

/-- `stroke_meets` is true exactly when the stroke's ink comes within the ink gap of the label. -/
theorem stroke_meets_iff (st : scene.Stroke) (r : geom.Rect) (ha : PointInRange st.a)
    (hb : PointInRange st.b) (hr : InRange r) (h0 : 0 ≤ st.half.val) (h1 : st.half.val ≤ 1048576) :
    stroke.stroke_meets st r ⦃ m => (m = true ↔ Comes st r) ⦄ := by
  have ha' := ha
  have hb' := hb
  unfold PointInRange InRange Admissible limit at ha' hb'
  dsimp only at ha' hb'
  unfold InRange Admissible limit at hr
  unfold stroke.stroke_meets
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨⟨h, _⟩, _⟩
    scalar_tac
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨⟨_, h⟩, _⟩
    scalar_tac
  have hx : r.x0.val < r.x1.val := by scalar_tac
  have hy : r.y0.val < r.y1.val := by scalar_tac
  have gap : INK_GAP.val = 1024 := by simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]
  simp only [lift, Std.bind_ok]
  set grow := core.num.I64.saturating_add (core.convert.num.FromI64I32.from st.half)
    (core.convert.num.FromI64I32.from INK_GAP) with hgrow
  have g : grow.val = st.half.val + 1024 := by
    rw [hgrow, i64_sat_add] <;> simp only [i64_of_i32, gap] <;> omega
  set X0 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from r.x0) grow with hX0
  set Y0 := core.num.I64.saturating_sub (core.convert.num.FromI64I32.from r.y0) grow with hY0
  set X1 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from r.x1) grow with hX1
  set Y1 := core.num.I64.saturating_add (core.convert.num.FromI64I32.from r.y1) grow with hY1
  have x0 : X0.val = r.x0.val - (st.half.val + 1024) := by
    rw [hX0, i64_sat_sub] <;> simp only [i64_of_i32, g] <;> omega
  have y0 : Y0.val = r.y0.val - (st.half.val + 1024) := by
    rw [hY0, i64_sat_sub] <;> simp only [i64_of_i32, g] <;> omega
  have x1 : X1.val = r.x1.val + (st.half.val + 1024) := by
    rw [hX1, i64_sat_add] <;> simp only [i64_of_i32, g] <;> omega
  have y1 : Y1.val = r.y1.val + (st.half.val + 1024) := by
    rw [hY1, i64_sat_add] <;> simp only [i64_of_i32, g] <;> omega
  -- The same statement over the rationals, in the terms of the separating axes.
  have geometry : Comes st r ↔
      (X0.val < max st.a.x.val st.b.x.val ∧ min st.a.x.val st.b.x.val < X1.val) ∧
      (Y0.val < max st.a.y.val st.b.y.val ∧ min st.a.y.val st.b.y.val < Y1.val) ∧
      ((st.a.x.val = st.b.x.val ∧ st.a.y.val = st.b.y.val) ∨
        (let side := fun x y : Int => (st.b.x.val - st.a.x.val) * (y - st.a.y.val) -
            (st.b.y.val - st.a.y.val) * (x - st.a.x.val)
         (0 < side X0.val Y0.val ∨ 0 < side X1.val Y0.val ∨ 0 < side X1.val Y1.val ∨
            0 < side X0.val Y1.val) ∧
         (side X0.val Y0.val < 0 ∨ side X1.val Y0.val < 0 ∨ side X1.val Y1.val < 0 ∨
            side X0.val Y1.val < 0))) := by
    have q0 : (0 : ℚ) ≤ st.half.val := by exact_mod_cast h0
    have qx : (r.x0.val : ℚ) < r.x1.val := by exact_mod_cast hx
    have qy : (r.y0.val : ℚ) < r.y1.val := by exact_mod_cast hy
    have gp : (0 : ℚ) < inkGap := by norm_num [inkGap]
    rw [comes_iff st r h0 hx hy, Seg.hit_iff _ _ _ _ _ _ _ _ (by linarith) (by linarith)]
    have e1 : (r.x0.val : ℚ) - (st.half.val + inkGap) = (X0.val : ℚ) := by
      rw [x0]; push_cast [inkGap]; ring
    have e2 : (r.y0.val : ℚ) - (st.half.val + inkGap) = (Y0.val : ℚ) := by
      rw [y0]; push_cast [inkGap]; ring
    have e3 : (r.x1.val : ℚ) + (st.half.val + inkGap) = (X1.val : ℚ) := by
      rw [x1]; push_cast [inkGap]; ring
    have e4 : (r.y1.val : ℚ) + (st.half.val + inkGap) = (Y1.val : ℚ) := by
      rw [y1]; push_cast [inkGap]; ring
    have far : ∀ p q : Int, (p : ℚ) + ((q : ℚ) - p) = q := fun p q => by ring
    have zero : ∀ p q : Int, (q : ℚ) - p = 0 ↔ p = q := fun p q => by
      rw [sub_eq_zero, Int.cast_inj, eq_comm]
    rw [e1, e2, e3, e4]
    unfold Seg.Separated Seg.side
    simp only [far, zero]
    norm_cast
  apply WP.spec_bind (spans_spec st.a.x st.b.x X0 X1)
  intro bx hbx
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rw [geometry]
    exact fun h => absurd (hbx.mpr h.1) (by assumption)
  apply WP.spec_bind (spans_spec st.a.y st.b.y Y0 Y1)
  intro by' hby
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rw [geometry]
    exact fun h => absurd (hby.mpr h.2.1) (by assumption)
  have spanx := hbx.mp (by assumption)
  have spany := hby.mp (by assumption)
  apply WP.spec_bind (is_point_spec st)
  intro pt hpt
  split
  · simp only [WP.spec_ok, true_iff]
    rw [geometry]
    exact ⟨spanx, spany, Or.inl (hpt.mp (by assumption))⟩
  have notpoint : ¬(st.a.x.val = st.b.x.val ∧ st.a.y.val = st.b.y.val) :=
    fun h => absurd (hpt.mpr h) (by assumption)
  unfold stroke.straddles
  have bx0 : -268435456 ≤ X0.val ∧ X0.val ≤ 268435456 := by omega
  have bx1 : -268435456 ≤ X1.val ∧ X1.val ≤ 268435456 := by omega
  have by0 : -268435456 ≤ Y0.val ∧ Y0.val ≤ 268435456 := by omega
  have by1 : -268435456 ≤ Y1.val ∧ Y1.val ≤ 268435456 := by omega
  apply WP.spec_bind (side_spec _ _ _ _ ha hb bx0 by0)
  intro s1 e1
  apply WP.spec_bind (side_spec _ _ _ _ ha hb bx1 by0)
  intro s2 e2
  apply WP.spec_bind (side_spec _ _ _ _ ha hb bx1 by1)
  intro s3 e3
  apply WP.spec_bind (side_spec _ _ _ _ ha hb bx0 by1)
  intro s4 e4
  apply WP.spec_bind (any_positive_spec s1 s2 s3 s4)
  intro above habove
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rw [geometry]
    rintro ⟨_, _, h | ⟨h, _⟩⟩
    · exact notpoint h
    · dsimp only at h
      rw [← e1, ← e2, ← e3, ← e4] at h
      exact absurd (habove.mpr h) (by assumption)
  have pos := habove.mp (by assumption)
  apply WP.spec_mono (any_negative_spec s1 s2 s3 s4)
  intro below hbelow
  rw [hbelow, geometry]
  rw [e1, e2, e3, e4] at pos ⊢
  constructor
  · intro neg
    exact ⟨spanx, spany, Or.inr ⟨pos, neg⟩⟩
  · rintro ⟨_, _, h | ⟨_, neg⟩⟩
    · exact absurd h notpoint
    · exact neg

/-! ## Listed by group -/

/-- In a well-formed scene groups never go back, and a group has one parent. -/
theorem strokes_sorted {s : scene.Scene} (w : WellFormed s) (i j : Nat) (a b : scene.Stroke)
    (hij : i ≤ j) (hi : s.strokes.val[i]? = some a) (hj : s.strokes.val[j]? = some b) :
    a.group.val ≤ b.group.val ∧ (a.group = b.group → a.parent = b.parent) := by
  induction j, hij using Nat.le_induction generalizing b with
  | base =>
    cases hi.symm.trans hj
    exact ⟨le_refl _, fun _ => rfl⟩
  | succ n hn ih =>
    have hlt : n + 1 < s.strokes.val.length := (List.getElem?_eq_some_iff.mp hj).1
    have hc : s.strokes.val[n]? = some (s.strokes.val[n]'(by omega)) :=
      List.getElem?_eq_getElem _
    obtain ⟨le, same⟩ := ih _ hc
    have step := (w.strokes _ _ hj).follows _ (by omega) hc
    rcases step with h | ⟨h1, h2⟩
    · refine ⟨by omega, fun e => ?_⟩
      have : a.group.val = b.group.val := by rw [e]
      omega
    · refine ⟨by rw [← h1]; exact le, fun e => ?_⟩
      exact (same (e.trans h1.symm)).trans h2

/-- A pass over the strokes that appends one finding for the first stroke of a group for which
`P` holds, remembering the first group it has not reported, reports every group with such a
stroke. -/
theorem group_scan_spec {s : scene.Scene} (w : WellFormed s)
    (body : alloc.vec.Vec scene.Finding → Usize → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
        (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (P : scene.Stroke → Prop) (v : scene.Stroke → Subject)
    (same : ∀ a b : scene.Stroke, a.group = b.group → a.parent = b.parent → v a = v b)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (u k : Usize), k.val ≤ s.strokes.val.length →
      (k.val < s.strokes.val.length → o.val.length + 1 ≤ Usize.max) →
      body o u k ⦃ r => match r with
        | .done o' => s.strokes.val.length ≤ k.val ∧ o' = o
        | .cont (o', u', k') => ∃ st, s.strokes.val[k.val]? = some st ∧ k'.val = k.val + 1 ∧
            ((o' = o ∧ u' = u ∧ (u.val ≤ st.group.val → ¬P st)) ∨
             (u.val ≤ st.group.val ∧ P st ∧ u'.val = st.group.val + 1 ∧
              ∃ f, o'.val = o.val ++ [f] ∧ Reports [f] (v st))) ⦄) :
    loop (fun (o, u, k) => body o u k) (out, 0#usize, 0#usize)
      ⦃ r => Appends out.val r.val s.strokes.val.length
        (fun x => ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧ P st ∧
          x = v st) ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) =>
      s.strokes.val.length - p.2.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) =>
      p.2.2.val ≤ s.strokes.val.length ∧
      Appends out.val p.1.val p.2.2.val
        (fun x => ∃ (k : Nat) (st : scene.Stroke), k < p.2.2.val ∧ s.strokes.val[k]? = some st ∧
          P st ∧ x = v st) ∧
      -- A later stroke of a group already passed over is spoken for.
      ∀ (m : Nat) (st : scene.Stroke), p.2.2.val ≤ m → s.strokes.val[m]? = some st →
        st.group.val < p.2.1.val → ∃ (j : Nat) (c : scene.Stroke), j < p.2.2.val ∧
          s.strokes.val[j]? = some c ∧ P c ∧ v c = v st)
  · rintro ⟨o, u, k⟩ ⟨hk, happ, hrep⟩
    dsimp only at hk happ hrep ⊢
    have hroom : k.val < s.strokes.val.length → o.val.length + 1 ≤ Usize.max := by
      intro h
      have := happ.length_le
      omega
    apply WP.spec_mono (turn o u k hk hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have e : k.val = s.strokes.val.length := by omega
      refine happ.weaken (by omega) (fun x ⟨j, st, h, hp, hx⟩ => ?_)
      exact ⟨j, st, e ▸ (List.getElem?_eq_some_iff.mp h).1, h, hp, hx⟩
    | cont p =>
      obtain ⟨o', u', k'⟩ := p
      obtain ⟨st, hst, hk', step⟩ := hr
      have hlt : k.val < s.strokes.val.length := (List.getElem?_eq_some_iff.mp hst).1
      dsimp only
      refine ⟨⟨by omega, ?_, ?_⟩, by omega⟩
      · -- What was reported stays, and stroke `k` is reported now or already.
        have one : Appends o.val o'.val 1
            (fun x => ∃ c, s.strokes.val[k.val]? = some c ∧ P c ∧ u.val ≤ c.group.val ∧
              x = v c) := by
          rcases step with ⟨rfl, _, no⟩ | ⟨_, _, _, f, hf, rf⟩
          · refine Appends.refl (fun x ⟨c, hc, hp, hu, _⟩ => ?_)
            cases hst.symm.trans hc
            exact no hu hp
          · refine ⟨[f], hf, by simp, fun x ⟨c, hc, _, _, hx⟩ => ?_⟩
            cases hst.symm.trans hc
            exact hx ▸ rf
        refine (happ.trans one).weaken (by omega) (fun x ⟨j, c, hj, hc, hp, hx⟩ => ?_)
        by_cases h : j = k.val
        · subst h
          by_cases hu : u.val ≤ c.group.val
          · exact Or.inr ⟨c, hc, hp, hu, hx⟩
          · obtain ⟨i, d, hi, hd, pd, e⟩ := hrep k.val c (le_refl _) hc (by omega)
            exact Or.inl ⟨i, d, hi, hd, pd, hx.trans e.symm⟩
        · exact Or.inl ⟨j, c, by omega, hc, hp, hx⟩
      · intro m c hm hc hg
        rcases step with ⟨rfl, rfl, _⟩ | ⟨_, hp, hu', _⟩
        · obtain ⟨i, d, hi, hd, pd, e⟩ := hrep m c (by omega) hc hg
          exact ⟨i, d, by omega, hd, pd, e⟩
        · by_cases old : c.group.val < u.val
          · obtain ⟨i, d, hi, hd, pd, e⟩ := hrep m c (by omega) hc old
            exact ⟨i, d, by omega, hd, pd, e⟩
          have sorted := strokes_sorted w k.val m st c (by omega) hst hc
          have e : st.group = c.group := by
            have : st.group.val = c.group.val := by omega
            exact UScalar.eq_of_val_eq this
          exact ⟨k.val, st, by omega, hst, hp, same st c e (sorted.2 e)⟩
  · refine ⟨by simp, ?_, fun m st _ _ h => by simp at h⟩
    exact Appends.refl (fun x ⟨j, _, h, _⟩ => by simp at h)

/-! ## The loops -/

theorem stroke_at (s : scene.Scene) (k : Usize) (h : k < alloc.vec.Vec.len s.strokes) :
    ∃ st, s.strokes.val[k.val]? = some st ∧ k.val < s.strokes.val.length ∧
      s.strokes.val.length ≤ Usize.max ∧
      core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice scene.Stroke)
        (alloc.vec.Vec.deref s.strokes) k = ok (some st) := by
  have hlt : k.val < s.strokes.val.length := by scalar_tac
  refine ⟨_, List.getElem?_eq_getElem hlt, hlt, by scalar_tac, ?_⟩
  rw [slice_get_eq, vec_deref_val, List.getElem?_eq_getElem hlt]

theorem finding_spec (rule : scene.Rule) (a : Usize) (b : Option Usize) :
    stroke.finding rule a b ⦃ f => f.rule = rule ∧ f.a = a ∧ f.b = b ⦄ := by
  unfold stroke.finding
  simp [WP.spec_ok]

/-- Push one finding and move past its group. -/
theorem report_group (o : alloc.vec.Vec scene.Finding) (rule : scene.Rule) (a : Usize)
    (b : Option Usize) (g k : Usize) (room : o.val.length + 1 ≤ Usize.max) (hg : g.val < 1024)
    (v : Subject) (hv : v = (rule, a.val, b.map (·.val))) :
    (do
      let f ← stroke.finding rule a b
      let out ← alloc.vec.Vec.push o f
      let u ← lift (core.num.Usize.saturating_add g 1#usize)
      ok (out, u))
      ⦃ r => r.2.val = g.val + 1 ∧ ∃ f, r.1.val = o.val ++ [f] ∧ Reports [f] v ⦄ := by
  apply WP.spec_bind (finding_spec rule a b)
  rintro f ⟨h1, h2, h3⟩
  apply WP.spec_bind (alloc.vec.Vec.push_spec _ _ (by omega))
  intro out hout
  apply WP.spec_bind (sat_add_spec g 1#usize)
  intro u hu
  simp only [WP.spec_ok]
  refine ⟨by scalar_tac, f, hout, f, List.mem_singleton_self _, ?_⟩
  rw [hv, h1, h2, h3]
  exact ⟨rfl, rfl, rfl⟩

theorem ink_spec (st : scene.Stroke) (ha : PointInRange st.a) (hb : PointInRange st.b)
    (h0 : 0 ≤ st.half.val) (h1 : st.half.val ≤ 1048576) :
    stroke.ink st ⦃ r => ∀ outer, Within outer r ↔ InkWithin outer st ⦄ := by
  unfold PointInRange InRange Admissible limit at ha hb
  dsimp only at ha hb
  unfold stroke.ink
  apply WP.spec_bind (stroke_lesser_spec _ _)
  intro x0 e0
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (stroke_lesser_spec _ _)
  intro y0 e1
  try simp only [Std.bind_ok]
  apply WP.spec_bind (stroke_greater_spec _ _)
  intro x1 e2
  try simp only [Std.bind_ok]
  apply WP.spec_bind (stroke_greater_spec _ _)
  intro y1 e3
  simp only [Std.bind_ok, WP.spec_ok]
  intro outer
  have sub : ∀ a : I32, -135266304 ≤ a.val - st.half.val → a.val - st.half.val ≤ 135266304 →
      (core.num.I32.saturating_sub a st.half).val = a.val - st.half.val := by
    intro a l u
    rw [saturating_sub_val]; unfold clamp; omega
  have add : ∀ a : I32, -135266304 ≤ a.val + st.half.val → a.val + st.half.val ≤ 135266304 →
      (core.num.I32.saturating_add a st.half).val = a.val + st.half.val := by
    intro a l u
    rw [i32_sat_add]; unfold clamp; omega
  unfold Within InkWithin
  dsimp only
  rw [sub x0 (by omega) (by omega), sub y0 (by omega) (by omega), add x1 (by omega) (by omega),
    add y1 (by omega) (by omega), e0, e1, e2, e3]

theorem outside_canvas_strokes_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_canvas s out
      ⦃ r => Appends out.val r.val s.strokes.val.length (StrokeOut s) ⦄ := by
  unfold stroke.outside_canvas stroke.outside_canvas_loop
  refine WP.spec_mono (group_scan_spec w (stroke.outside_canvas_loop.body s) out
    (fun st => ¬InkWithin s.canvas st) (fun st => (.StrokeOutsideCanvas, st.group.val, none))
    (fun a b h _ => by simp [h]) room ?_) (fun r hr => hr)
  intro o u k hk ho
  unfold stroke.outside_canvas_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  have next : ∀ (o' : alloc.vec.Vec scene.Finding) (u' : Usize),
      ((o' = o ∧ u' = u ∧ (u.val ≤ st.group.val → ¬¬InkWithin s.canvas st)) ∨
        (u.val ≤ st.group.val ∧ ¬InkWithin s.canvas st ∧ u'.val = st.group.val + 1 ∧
          ∃ f, o'.val = o.val ++ [f] ∧ Reports [f] (.StrokeOutsideCanvas, st.group.val, none))) →
      (do
        let k1 ← lift (core.num.Usize.saturating_add k 1#usize)
        ok (cont (o', u', k1) : ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
          (alloc.vec.Vec scene.Finding)))
        ⦃ r => match r with
          | .done o' => s.strokes.val.length ≤ k.val ∧ o' = o
          | .cont (o', u', k') => ∃ st, s.strokes.val[k.val]? = some st ∧ k'.val = k.val + 1 ∧
              ((o' = o ∧ u' = u ∧ (u.val ≤ st.group.val → ¬¬InkWithin s.canvas st)) ∨
               (u.val ≤ st.group.val ∧ ¬InkWithin s.canvas st ∧ u'.val = st.group.val + 1 ∧
                ∃ f, o'.val = o.val ++ [f] ∧
                  Reports [f] (.StrokeOutsideCanvas, st.group.val, none))) ⦄ := by
    intro o' u' h
    apply WP.spec_bind (sat_add_spec k 1#usize)
    intro k' hk'
    simp only [WP.spec_ok]
    exact ⟨st, hst, by scalar_tac, h⟩
  simp only [hget, Std.bind_ok]
  apply WP.spec_bind (Pₘ := fun (p : alloc.vec.Vec scene.Finding × Usize) => (p.1 = o ∧ p.2 = u ∧ (u.val ≤ st.group.val → ¬¬InkWithin s.canvas st)) ∨
      (u.val ≤ st.group.val ∧ ¬InkWithin s.canvas st ∧ p.2.val = st.group.val + 1 ∧
        ∃ f, p.1.val = o.val ++ [f] ∧ Reports [f] (.StrokeOutsideCanvas, st.group.val, none)))
  · split
    · have hu : u.val ≤ st.group.val := by scalar_tac
      apply WP.spec_bind (ink_spec st sok.aInRange sok.bInRange sok.halfNonneg sok.halfSmall)
      intro ink hink
      obtain ⟨b, hb, hb'⟩ := returns (contains_spec s.canvas ink)
      simp only [hb, Std.bind_ok]
      split
      · simp only [WP.spec_ok]
        exact Or.inl ⟨by simp, by simp, fun _ h => h ((hink _).mp (hb'.mp (by assumption)))⟩
      · have out : ¬InkWithin s.canvas st := fun h =>
          absurd (hb'.mpr ((hink _).mpr h)) (by assumption)
        refine WP.spec_mono (report_group o _ _ _ st.group k (ho hlt) sok.group _ rfl)
          (fun r hr => Or.inr ⟨hu, out, hr⟩)
    · simp only [WP.spec_ok]
      exact Or.inl ⟨by simp, by simp, fun h => by scalar_tac⟩
  · rintro ⟨o', u'⟩ h
    exact next o' u' h

theorem held_spec (s : scene.Scene) (st : scene.Stroke) (ha : PointInRange st.a)
    (hb : PointInRange st.b) (h0 : 0 ≤ st.half.val) (h1 : st.half.val ≤ 1048576) :
    stroke.held s st ⦃ r => (r = true ↔ HeldByParent s st) ⦄ := by
  unfold stroke.held HeldByParent
  cases hp : st.parent with
  | none => simp [WP.spec_ok]
  | some p =>
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
    cases hq : s.items.val[p.val]? with
    | none =>
      simp only [WP.spec_ok, true_iff]
      intro p' parent e h
      cases e
      simp [hq] at h
    | some parent =>
      apply WP.spec_bind (ink_spec st ha hb h0 h1)
      intro ink hink
      refine WP.spec_mono (contains_spec _ _) (fun r hr => ?_)
      rw [hr, hink]
      constructor
      · intro h p' parent' e h'
        cases e
        cases hq.symm.trans h'
        exact h
      · intro h
        exact h p parent rfl hq

theorem outside_parent_strokes_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_parent s out
      ⦃ r => Appends out.val r.val s.strokes.val.length (StrokeLoose s) ⦄ := by
  unfold stroke.outside_parent stroke.outside_parent_loop
  refine WP.spec_mono (group_scan_spec w (stroke.outside_parent_loop.body s) out
    (fun st => ¬HeldByParent s st)
    (fun st => (.StrokeOutsideParent, st.group.val, st.parent.map (fun x : Usize => x.val)))
    (fun a b h h' => by simp [h, h']) room ?_) (fun r hr => hr)
  intro o u k hk ho
  unfold stroke.outside_parent_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply WP.spec_bind (Pₘ := fun (p : alloc.vec.Vec scene.Finding × Usize) => (p.1 = o ∧ p.2 = u ∧ (u.val ≤ st.group.val → ¬¬HeldByParent s st)) ∨
      (u.val ≤ st.group.val ∧ ¬HeldByParent s st ∧ p.2.val = st.group.val + 1 ∧
        ∃ f, p.1.val = o.val ++ [f] ∧
          Reports [f] (.StrokeOutsideParent, st.group.val, st.parent.map (fun x : Usize => x.val))))
  · split
    · have hu : u.val ≤ st.group.val := by scalar_tac
      obtain ⟨b, hb, hb'⟩ := returns (held_spec s st sok.aInRange sok.bInRange sok.halfNonneg
        sok.halfSmall)
      simp only [hb, Std.bind_ok]
      split
      · simp only [WP.spec_ok]
        exact Or.inl ⟨by simp, by simp, fun _ h => h (hb'.mp (by assumption))⟩
      · have loose : ¬HeldByParent s st := fun h => absurd (hb'.mpr h) (by assumption)
        refine WP.spec_mono (report_group o _ _ _ st.group k (ho hlt) sok.group _ rfl)
          (fun r hr => Or.inr ⟨hu, loose, hr⟩)
    · simp only [WP.spec_ok]
      exact Or.inl ⟨by simp, by simp, fun h => by scalar_tac⟩
  · rintro ⟨o', u'⟩ h
    apply WP.spec_bind (sat_add_spec k 1#usize)
    intro k' hk'
    simp only [WP.spec_ok]
    exact ⟨st, hst, by scalar_tac, h⟩

theorem strokes_on_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (label : geom.Rect)
    (hl : InRange label) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on s i label out
      ⦃ r => Appends out.val r.val s.strokes.val.length
        (fun x => ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧ Comes st label ∧
          x = (.LabelOnStroke, i.val, some st.group.val)) ⦄ := by
  unfold stroke.strokes_on stroke.strokes_on_loop
  refine WP.spec_mono (group_scan_spec w (stroke.strokes_on_loop.body s i label) out
    (fun st => Comes st label) (fun st => (.LabelOnStroke, i.val, some st.group.val))
    (fun a b h _ => by simp [h]) room ?_) (fun r hr => hr)
  intro o u k hk ho
  unfold stroke.strokes_on_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply WP.spec_bind (Pₘ := fun (p : alloc.vec.Vec scene.Finding × Usize) => (p.1 = o ∧ p.2 = u ∧ (u.val ≤ st.group.val → ¬Comes st label)) ∨
      (u.val ≤ st.group.val ∧ Comes st label ∧ p.2.val = st.group.val + 1 ∧
        ∃ f, p.1.val = o.val ++ [f] ∧ Reports [f] (.LabelOnStroke, i.val, some st.group.val)))
  · split
    · have hu : u.val ≤ st.group.val := by scalar_tac
      obtain ⟨b, hb, hb'⟩ := returns (stroke_meets_iff st label sok.aInRange sok.bInRange hl
        sok.halfNonneg sok.halfSmall)
      simp only [hb, Std.bind_ok]
      split
      · have comes : Comes st label := hb'.mp (by assumption)
        refine WP.spec_mono (report_group o _ _ _ st.group k (ho hlt) sok.group _ rfl)
          (fun r hr => Or.inr ⟨hu, comes, hr⟩)
      · simp only [WP.spec_ok]
        exact Or.inl ⟨by simp, by simp, fun _ h => absurd (hb'.mpr h) (by assumption)⟩
    · simp only [WP.spec_ok]
      exact Or.inl ⟨by simp, by simp, fun h => by scalar_tac⟩
  · rintro ⟨o', u'⟩ h
    apply WP.spec_bind (sat_add_spec k 1#usize)
    intro k' hk'
    simp only [WP.spec_ok]
    exact ⟨st, hst, by scalar_tac, h⟩

theorem on_labels_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_labels s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.strokes.val.length)
        (fun v => ∃ i, OnLabel s i v) ⦄ := by
  unfold stroke.on_labels stroke.on_labels_loop
  refine WP.spec_mono (scan_spec (stroke.on_labels_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length (OnLabel s) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold stroke.on_labels_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Label)
    simp only [hb, Std.bind_ok]
    split
    · apply WP.spec_bind (room_spec it)
      rintro _ rfl
      have item := w.items _ _ hit
      refine WP.spec_mono (strokes_on_spec s w i (roomOf it)
        (roomOf_inRange item.rectInRange item.slotInRange) o (ho hlt))
        (fun r hr => hr.weaken le_rfl ?_)
      rintro v ⟨it', k, st, h1, _, h3, h4, h5⟩
      cases hit.symm.trans h1
      exact ⟨k, st, h3, h4, h5⟩
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨it', _, _, h1, h2, _⟩ => ?_)
      cases hit.symm.trans h1
      exact absurd (hb'.mpr h2) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hit, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hit).1, h⟩

/-- In a well-formed scene, `s.groups` has strictly increasing group numbers. -/
theorem groups_strict {s : scene.Scene} (w : WellFormed s) (i j : Nat)
    (a b : scene.StrokeGroup) (hij : i < j)
    (hi : s.groups.val[i]? = some a) (hj : s.groups.val[j]? = some b) :
    a.group.val < b.group.val := by
  induction j, hij using Nat.le_induction generalizing b with
  | base =>
    exact (w.groups _ _ hj).follows a (by omega) (by simpa using hi)
  | succ n hn ih =>
    have hlt : n + 1 < s.groups.val.length := (List.getElem?_eq_some_iff.mp hj).1
    have hc : s.groups.val[n]? = some (s.groups.val[n]'(by omega)) := List.getElem?_eq_getElem _
    have h1 := ih _ hc
    have h2 := (w.groups _ _ hj).follows _ (by omega) (by rw [Nat.add_sub_cancel]; exact hc)
    omega

theorem group_at (s : scene.Scene) (k : Usize) (h : k < alloc.vec.Vec.len s.groups) :
    ∃ entry, s.groups.val[k.val]? = some entry ∧ k.val < s.groups.val.length ∧
      s.groups.val.length ≤ Usize.max ∧
      core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice scene.StrokeGroup)
        (alloc.vec.Vec.deref s.groups) k = ok (some entry) := by
  have hlt : k.val < s.groups.val.length := by scalar_tac
  refine ⟨_, List.getElem?_eq_getElem hlt, hlt, by scalar_tac, ?_⟩
  rw [slice_get_eq, vec_deref_val, List.getElem?_eq_getElem hlt]

theorem group_kind_spec (s : scene.Scene) (w : WellFormed s) (group : Usize) :
    stroke.group_kind s group ⦃ o =>
      (o = none ↔ ∀ (k : Nat) (entry : scene.StrokeGroup),
        s.groups.val[k]? = some entry → entry.group.val ≠ group.val) ∧
      (∀ kind, o = some kind ↔ ∃ (k : Nat) (entry : scene.StrokeGroup),
        s.groups.val[k]? = some entry ∧ entry.group.val = group.val ∧ entry.kind = kind) ⦄ := by
  unfold stroke.group_kind stroke.group_kind_loop
  apply loop.spec_decr_nat
    (measure := fun k : Usize => s.groups.val.length - k.val)
    (inv := fun k : Usize => k.val ≤ s.groups.val.length ∧
      ∀ (n : Nat) (entry : scene.StrokeGroup),
        n < k.val → s.groups.val[n]? = some entry → entry.group.val ≠ group.val)
  · intro k ⟨hk, hinv⟩
    unfold stroke.group_kind_loop.body
    dsimp only
    split
    swap
    · have hge : s.groups.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok, reduceCtorEq, false_iff, true_iff]
      refine ⟨fun n entry hn => hinv n entry (by have := (List.getElem?_eq_some_iff.mp hn).1; omega) hn,
        fun kind ⟨n, entry, hn, heq, _⟩ =>
          hinv n entry (by have := (List.getElem?_eq_some_iff.mp hn).1; omega) hn heq⟩
    obtain ⟨entry, hentry, hlt, hmax, hget⟩ := group_at s k (by assumption)
    simp only [hget, Std.bind_ok]
    split
    · have heq : entry.group.val = group.val := by scalar_tac
      simp only [WP.spec_ok, reduceCtorEq, false_iff, Option.some.injEq]
      refine ⟨fun h => h k.val entry hentry heq, fun kind => ?_⟩
      constructor
      · intro hk'; subst hk'; exact ⟨k.val, entry, hentry, heq, rfl⟩
      · rintro ⟨n, e', hn, heq', rfl⟩
        by_cases hkn : k.val = n
        · subst hkn; cases hentry.symm.trans hn; rfl
        · rcases Nat.lt_or_gt_of_ne hkn with h1 | h1
          · have := groups_strict w k.val n entry e' h1 hentry hn; omega
          · have := groups_strict w n k.val e' entry h1 hn hentry; omega
    · have hne : entry.group.val ≠ group.val := by
        intro heq; exact (by assumption : ¬entry.group = group) (UScalar.eq_of_val_eq heq)
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k1 hk1
      have ek : k1.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, fun n e' h1 h2 => ?_⟩, by omega⟩
      by_cases hkn : n = k.val
      · subst hkn; cases hentry.symm.trans h2; exact hne
      · exact hinv n e' (by omega) h2
  · exact ⟨Nat.zero_le _, fun _ _ h => by simp at h⟩

theorem blocks_boxes_spec (s : scene.Scene) (w : WellFormed s) (group : Usize) :
    stroke.blocks_boxes s group ⦃ r => (r = true ↔ BlocksBoxes s group.val) ⦄ := by
  unfold stroke.blocks_boxes BlocksBoxes
  obtain ⟨o, ho, hnone, hsome⟩ := returns (group_kind_spec s w group)
  simp only [ho, Std.bind_ok]
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨k, e, hk, heq, _⟩
    exact hnone.mp rfl k e hk heq
  | some kind =>
    obtain ⟨k, e, hk, heq, rfl⟩ := (hsome kind).mp rfl
    cases hk_ : e.kind with
    | Line =>
      simp only [WP.spec_ok, true_iff]
      exact ⟨k, e, hk, heq, by rw [hk_]; simp⟩
    | Arrow fg tg =>
      simp only [WP.spec_ok, true_iff]
      exact ⟨k, e, hk, heq, by rw [hk_]; simp⟩
    | PassBox =>
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨k', e', hk', heq', hne⟩
      have : e'.kind = e.kind := Option.some.inj (by
        have h1 := (hsome e'.kind).mpr ⟨k', e', hk', heq', rfl⟩
        have h2 := (hsome e.kind).mpr ⟨k, e, hk, heq, rfl⟩
        exact h1.symm.trans h2)
      exact hne (this.trans hk_)

theorem holds_stroke_spec (s : scene.Scene) (hs : ParentsEarlier s)
    (box_index : Usize) (parent : Option Usize) :
    stroke.holds_stroke s box_index parent ⦃ r => (r = true ↔ HoldsStroke s box_index.val parent) ⦄ := by
  unfold stroke.holds_stroke HoldsStroke
  cases parent with
  | none => simp [WP.spec_ok]
  | some p =>
    dsimp only
    split
    · simp only [WP.spec_ok, true_iff]
      exact ⟨p, rfl, Or.inl (by scalar_tac)⟩
    · apply WP.spec_mono (is_ancestor_spec s hs box_index p)
      intro r hr
      rw [hr]
      constructor
      · intro h; exact ⟨p, rfl, Or.inr h⟩
      · rintro ⟨p', heq, h1 | h2⟩
        · cases heq; exfalso; exact (by assumption : ¬box_index = p) (UScalar.eq_of_val_eq h1)
        · cases heq; exact h2

theorem strokes_on_box_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (boxed : geom.Rect) (hb_range : InRange boxed)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on_box s i boxed out
      ⦃ r => Appends out.val r.val s.strokes.val.length
        (fun x => ∃ (k : Nat) (st : scene.Stroke), s.strokes.val[k]? = some st ∧
          BlocksBoxes s st.group.val ∧ ¬HoldsStroke s i.val st.parent ∧ Comes st boxed ∧
          x = (.StrokeThroughBox, i.val, some st.group.val)) ⦄ := by
  unfold stroke.strokes_on_box stroke.strokes_on_box_loop
  refine WP.spec_mono (group_scan_spec w (stroke.strokes_on_box_loop.body s i boxed) out
    (fun st => BlocksBoxes s st.group.val ∧ ¬HoldsStroke s i.val st.parent ∧ Comes st boxed)
    (fun st => (.StrokeThroughBox, i.val, some st.group.val))
    (fun a b h _ => by simp [h]) room ?_)
    (fun r hr => hr.weaken le_rfl (fun v ⟨k, st, h1, h2, h3, h4, h5⟩ => ⟨k, st, h1, ⟨h2, h3, h4⟩, h5⟩))
  intro o u k hk ho
  unfold stroke.strokes_on_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply WP.spec_bind (Pₘ := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
    (p.1 = o ∧ p.2 = u ∧ (u.val ≤ st.group.val →
      ¬(BlocksBoxes s st.group.val ∧ ¬HoldsStroke s i.val st.parent ∧ Comes st boxed))) ∨
    (u.val ≤ st.group.val ∧
      (BlocksBoxes s st.group.val ∧ ¬HoldsStroke s i.val st.parent ∧ Comes st boxed) ∧
      p.2.val = st.group.val + 1 ∧
      ∃ f, p.1.val = o.val ++ [f] ∧ Reports [f] (.StrokeThroughBox, i.val, some st.group.val)))
  · split
    · have hu : u.val ≤ st.group.val := by scalar_tac
      obtain ⟨bb, hbb, hbb'⟩ := returns (blocks_boxes_spec s w st.group)
      simp only [hbb, Std.bind_ok]
      cases bb with
      | false =>
        simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
        exact Or.inl ⟨trivial, trivial, fun _ h => by have := hbb'.mpr h.1; cases this⟩
      | true =>
        simp only [ite_true]
        have hblk : BlocksBoxes s st.group.val := hbb'.mp rfl
        obtain ⟨hh, hhh, hhh'⟩ := returns (holds_stroke_spec s hs i st.parent)
        simp only [hhh, Std.bind_ok]
        cases hh with
        | true =>
          simp only [ite_true, WP.spec_ok]
          exact Or.inl ⟨trivial, trivial, fun _ h => h.2.1 (hhh'.mp rfl)⟩
        | false =>
          simp only [Bool.false_eq_true, ite_false]
          have hnh : ¬HoldsStroke s i.val st.parent := fun h => by have := hhh'.mpr h; cases this
          obtain ⟨cm, hcm, hcm'⟩ := returns (stroke_meets_iff st boxed sok.aInRange sok.bInRange
            hb_range sok.halfNonneg sok.halfSmall)
          simp only [hcm, Std.bind_ok]
          cases cm with
          | true =>
            simp only [ite_true]
            refine WP.spec_mono (report_group o _ _ _ st.group k (ho hlt) sok.group _ rfl)
              (fun r hr => Or.inr ⟨hu, ⟨hblk, hnh, hcm'.mp rfl⟩, hr⟩)
          | false =>
            simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
            exact Or.inl ⟨trivial, trivial, fun _ h => by have := hcm'.mpr h.2.2; cases this⟩
    · simp only [WP.spec_ok]
      exact Or.inl ⟨trivial, trivial, fun h => by scalar_tac⟩
  · rintro ⟨o', u'⟩ h
    apply WP.spec_bind (sat_add_spec k 1#usize)
    intro k' hk'
    simp only [WP.spec_ok]
    exact ⟨st, hst, by scalar_tac, h⟩

theorem on_boxes_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_boxes s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.strokes.val.length)
        (fun v => ∃ i, OnBox s i v) ⦄ := by
  unfold stroke.on_boxes stroke.on_boxes_loop
  refine WP.spec_mono (scan_spec (stroke.on_boxes_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length (OnBox s) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold stroke.on_boxes_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
    simp only [hb, Std.bind_ok]
    split
    · have item := w.items _ _ hit
      refine WP.spec_mono (strokes_on_box_spec s w hs i it.rect item.rectInRange o (ho hlt))
        (fun r hr => hr.weaken le_rfl ?_)
      rintro v ⟨it', k, st, h1, _, h3, h4, h5, h6, h7⟩
      cases hit.symm.trans h1
      exact ⟨k, st, h3, h4, h5, h6, h7⟩
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨it', _, _, h1, h2, _⟩ => ?_)
      cases hit.symm.trans h1
      exact absurd (hb'.mpr h2) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hit, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hit).1, h⟩

theorem point_ink_spec (p : geom.Point) (half : I32) (hp : PointInRange p)
    (h0 : 0 ≤ half.val) (h1 : half.val ≤ 1048576) :
    stroke.point_ink p half ⦃ r =>
      r.x0.val = p.x.val - half.val ∧ r.y0.val = p.y.val - half.val ∧
      r.x1.val = p.x.val + half.val ∧ r.y1.val = p.y.val + half.val ∧
      -135266304 ≤ r.x0.val ∧ r.x0.val ≤ 135266304 ∧
      -135266304 ≤ r.y0.val ∧ r.y0.val ≤ 135266304 ∧
      -135266304 ≤ r.x1.val ∧ r.x1.val ≤ 135266304 ∧
      -135266304 ≤ r.y1.val ∧ r.y1.val ≤ 135266304 ⦄ := by
  unfold PointInRange InRange Admissible limit at hp
  dsimp only at hp
  unfold stroke.point_ink
  simp only [lift, Std.bind_ok, WP.spec_ok]
  have sx : (core.num.I32.saturating_sub p.x half).val = p.x.val - half.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have sy : (core.num.I32.saturating_sub p.y half).val = p.y.val - half.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have ax : (core.num.I32.saturating_add p.x half).val = p.x.val + half.val := by
    rw [i32_sat_add]; unfold clamp; omega
  have ay : (core.num.I32.saturating_add p.y half).val = p.y.val + half.val := by
    rw [i32_sat_add]; unfold clamp; omega
  omega

theorem ink_coords (st : scene.Stroke) (ha : PointInRange st.a) (hb : PointInRange st.b)
    (h0 : 0 ≤ st.half.val) (h1 : st.half.val ≤ 1048576) :
    stroke.ink st ⦃ r =>
      r.x0.val = min st.a.x.val st.b.x.val - st.half.val ∧
      r.y0.val = min st.a.y.val st.b.y.val - st.half.val ∧
      r.x1.val = max st.a.x.val st.b.x.val + st.half.val ∧
      r.y1.val = max st.a.y.val st.b.y.val + st.half.val ∧
      -135266304 ≤ r.x0.val ∧ r.x0.val ≤ 135266304 ∧
      -135266304 ≤ r.y0.val ∧ r.y0.val ≤ 135266304 ∧
      -135266304 ≤ r.x1.val ∧ r.x1.val ≤ 135266304 ∧
      -135266304 ≤ r.y1.val ∧ r.y1.val ≤ 135266304 ⦄ := by
  unfold PointInRange InRange Admissible limit at ha hb
  dsimp only at ha hb
  unfold stroke.ink
  apply WP.spec_bind (stroke_lesser_spec _ _)
  intro x0 e0
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (stroke_lesser_spec _ _)
  intro y0 e1
  apply WP.spec_bind (stroke_greater_spec _ _)
  intro x1 e2
  apply WP.spec_bind (stroke_greater_spec _ _)
  intro y1 e3
  simp only [WP.spec_ok]
  have s0 : (core.num.I32.saturating_sub x0 st.half).val = x0.val - st.half.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have s1 : (core.num.I32.saturating_sub y0 st.half).val = y0.val - st.half.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have a0 : (core.num.I32.saturating_add x1 st.half).val = x1.val + st.half.val := by
    rw [i32_sat_add]; unfold clamp; omega
  have a1 : (core.num.I32.saturating_add y1 st.half).val = y1.val + st.half.val := by
    rw [i32_sat_add]; unfold clamp; omega
  omega

theorem rects_touch_spec (a b : geom.Rect)
    (ha : -135266304 ≤ a.x0.val ∧ a.x0.val ≤ 135266304 ∧
      -135266304 ≤ a.y0.val ∧ a.y0.val ≤ 135266304 ∧
      -135266304 ≤ a.x1.val ∧ a.x1.val ≤ 135266304 ∧
      -135266304 ≤ a.y1.val ∧ a.y1.val ≤ 135266304)
    (hb : -135266304 ≤ b.x0.val ∧ b.x0.val ≤ 135266304 ∧
      -135266304 ≤ b.y0.val ∧ b.y0.val ≤ 135266304 ∧
      -135266304 ≤ b.x1.val ∧ b.x1.val ≤ 135266304 ∧
      -135266304 ≤ b.y1.val ∧ b.y1.val ≤ 135266304) :
    stroke.rects_touch a b ⦃ r => (r = true ↔
      b.x0.val ≤ a.x1.val ∧ a.x0.val ≤ b.x1.val ∧
      b.y0.val ≤ a.y1.val ∧ a.y0.val ≤ b.y1.val) ⦄ := by
  unfold stroke.rects_touch
  apply WP.spec_bind (gap_x_spec a b)
  intro gx hgx
  have egx : gx.val = max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val) := by
    unfold clamp at hgx; omega
  split
  · apply WP.spec_bind (gap_y_spec a b)
    intro gy hgy
    have egy : gy.val = max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val) := by
      unfold clamp at hgy; omega
    have hx : gx.val ≤ 0 := by scalar_tac
    simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro hy
      have : gy.val ≤ 0 := by scalar_tac
      omega
    · intro hc; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro hc
    have : 0 < gx.val := by scalar_tac
    omega

theorem touches_group_spec (s : scene.Scene) (w : WellFormed s) (p : geom.Point) (half : I32)
    (r : geom.Rect) (target : Usize)
    (hr : r.x0.val = p.x.val - half.val ∧ r.y0.val = p.y.val - half.val ∧
      r.x1.val = p.x.val + half.val ∧ r.y1.val = p.y.val + half.val ∧
      -135266304 ≤ r.x0.val ∧ r.x0.val ≤ 135266304 ∧
      -135266304 ≤ r.y0.val ∧ r.y0.val ≤ 135266304 ∧
      -135266304 ≤ r.x1.val ∧ r.x1.val ≤ 135266304 ∧
      -135266304 ≤ r.y1.val ∧ r.y1.val ≤ 135266304) :
    stroke.touches_group s r target ⦃ b => (b = true ↔ EndTouchesGroup s p half.val target.val) ⦄ := by
  unfold stroke.touches_group stroke.touches_group_loop EndTouchesGroup
  apply loop.spec_decr_nat
    (measure := fun k : Usize => s.strokes.val.length - k.val)
    (inv := fun k : Usize => k.val ≤ s.strokes.val.length ∧
      ∀ n st, n < k.val → s.strokes.val[n]? = some st → st.group.val = target.val →
        ¬(min st.a.x.val st.b.x.val - st.half.val ≤ p.x.val + half.val ∧
          p.x.val - half.val ≤ max st.a.x.val st.b.x.val + st.half.val ∧
          min st.a.y.val st.b.y.val - st.half.val ≤ p.y.val + half.val ∧
          p.y.val - half.val ≤ max st.a.y.val st.b.y.val + st.half.val))
  · intro k ⟨hk, hinv⟩
    unfold stroke.touches_group_loop.body
    dsimp only
    split
    swap
    · have hge : s.strokes.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨n, st, hn, hgrp, ht⟩
      exact hinv n st (by have := (List.getElem?_eq_some_iff.mp hn).1; omega) hn hgrp ht
    obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
    have sok := w.strokes _ _ hst
    simp only [hget, Std.bind_ok]
    split
    · have hgrp : st.group.val = target.val := by scalar_tac
      apply WP.spec_bind (ink_coords st sok.aInRange sok.bInRange sok.halfNonneg sok.halfSmall)
      intro ir hir
      apply WP.spec_bind (rects_touch_spec r ir hr.2.2.2.2 hir.2.2.2.2)
      intro b hb
      split
      · simp only [WP.spec_ok, true_iff]
        have ht := hb.mp (by assumption)
        exact ⟨k.val, st, hst, hgrp, by omega, by omega, by omega, by omega⟩
      · apply WP.spec_bind (sat_add_spec k 1#usize)
        intro k1 hk1
        have ek : k1.val = k.val + 1 := by scalar_tac
        simp only [WP.spec_ok]
        refine ⟨⟨by omega, fun n st' hn hst' hgrp' ht' => ?_⟩, by omega⟩
        by_cases heq : n = k.val
        · subst heq; cases hst.symm.trans hst'
          exact absurd (hb.mpr (by omega)) (by assumption)
        · exact hinv n st' (by omega) hst' hgrp' ht'
    · have hne : st.group.val ≠ target.val := by
        intro heq; exact (by assumption : ¬st.group = target) (UScalar.eq_of_val_eq heq)
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k1 hk1
      have ek : k1.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, fun n st' hn hst' hgrp' ht' => ?_⟩, by omega⟩
      by_cases heq : n = k.val
      · subst heq; cases hst.symm.trans hst'; exact hne hgrp'
      · exact hinv n st' (by omega) hst' hgrp' ht'
  · exact ⟨Nat.zero_le _, fun _ _ h => by simp at h⟩

theorem group_ends_spec (s : scene.Scene) (group : Usize) :
    stroke.group_ends s group ⦃ o =>
      (o = none ↔ ∀ (k : Nat) (st : scene.Stroke),
        s.strokes.val[k]? = some st → st.group.val ≠ group.val) ∧
      (∀ first last, o = some (first, last) ↔ GroupEnds s group.val first last) ⦄ := by
  unfold stroke.group_ends stroke.group_ends_loop GroupEnds
  apply loop.spec_decr_nat
    (measure := fun p : Option (scene.Stroke × scene.Stroke) × Usize =>
      s.strokes.val.length - p.2.val)
    (inv := fun p : Option (scene.Stroke × scene.Stroke) × Usize =>
      p.2.val ≤ s.strokes.val.length ∧
      match p.1 with
      | none => ∀ (n : Nat) (st : scene.Stroke),
          n < p.2.val → s.strokes.val[n]? = some st → st.group.val ≠ group.val
      | some (first, last) => ∃ kf kl, kf ≤ kl ∧ kl < p.2.val ∧
          s.strokes.val[kf]? = some first ∧ first.group.val = group.val ∧
          s.strokes.val[kl]? = some last ∧ last.group.val = group.val ∧
          ∀ (n : Nat) (st : scene.Stroke),
            n < p.2.val → s.strokes.val[n]? = some st → st.group.val = group.val →
              kf ≤ n ∧ n ≤ kl)
  · rintro ⟨found, k⟩ ⟨hk, hinv⟩
    dsimp only at hk hinv ⊢
    unfold stroke.group_ends_loop.body
    dsimp only
    split
    swap
    · have hge : s.strokes.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok]
      cases found with
      | none =>
        constructor
        · simp only [true_iff]
          exact fun n st hn =>
            hinv n st (by have := (List.getElem?_eq_some_iff.mp hn).1; omega) hn
        · intro first last
          simp only [reduceCtorEq, false_iff]
          rintro ⟨kf, _, _, hkf, hgf, _⟩
          exact hinv kf first (by have := (List.getElem?_eq_some_iff.mp hkf).1; omega) hkf hgf
      | some fl =>
        obtain ⟨first, last⟩ := fl
        obtain ⟨kf, kl, hle, _, hkf, hgf, hkl, hgl, hall⟩ := hinv
        constructor
        · simp only [reduceCtorEq, false_iff]
          intro h; exact h kf first hkf hgf
        · intro f' l'
          simp only [Option.some.injEq, Prod.mk.injEq]
          constructor
          · rintro ⟨rfl, rfl⟩
            exact ⟨kf, kl, hle, hkf, hgf, hkl, hgl,
              fun n st hn hg => hall n st (by have := (List.getElem?_eq_some_iff.mp hn).1; omega) hn hg⟩
          · rintro ⟨kf', kl', hle', hkf', hgf', hkl', hgl', hall'⟩
            have a := hall kf' f' (by have := (List.getElem?_eq_some_iff.mp hkf').1; omega) hkf' hgf'
            have b := hall' kf first hkf hgf
            have c := hall kl' l' (by have := (List.getElem?_eq_some_iff.mp hkl').1; omega) hkl' hgl'
            have d := hall' kl last hkl hgl
            have ekf : kf = kf' := by omega
            have ekl : kl = kl' := by omega
            subst ekf; subst ekl
            cases hkf.symm.trans hkf'; cases hkl.symm.trans hkl'
            exact ⟨rfl, rfl⟩
    obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
    simp only [hget, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun found1 : Option (scene.Stroke × scene.Stroke) =>
      match found1 with
      | none => ∀ (n : Nat) (s' : scene.Stroke),
          n < k.val + 1 → s.strokes.val[n]? = some s' → s'.group.val ≠ group.val
      | some (first, last) => ∃ kf kl, kf ≤ kl ∧ kl < k.val + 1 ∧
          s.strokes.val[kf]? = some first ∧ first.group.val = group.val ∧
          s.strokes.val[kl]? = some last ∧ last.group.val = group.val ∧
          ∀ (n : Nat) (s' : scene.Stroke),
            n < k.val + 1 → s.strokes.val[n]? = some s' → s'.group.val = group.val →
            kf ≤ n ∧ n ≤ kl)
    · split
      · have hgrp : st.group.val = group.val := by scalar_tac
        cases found with
        | none =>
          simp only [Std.bind_ok, WP.spec_ok]
          refine ⟨k.val, k.val, le_rfl, by omega, hst, hgrp, hst, hgrp, fun n s' hn hs' hg' => ?_⟩
          by_cases heq : n = k.val
          · omega
          · exact absurd hg' (hinv n s' (by omega) hs')
        | some fl =>
          obtain ⟨first, last⟩ := fl
          obtain ⟨kf, kl, hle, hkl_lt, hkf, hgf, hkl, hgl, hall⟩ := hinv
          apply WP.spec_bind (Pₘ := fun s1 => s1 = first)
          · exact (WP.spec_ok first).mpr rfl
          · rintro s1 rfl
            simp only [WP.spec_ok]
            refine ⟨kf, k.val, by omega, by omega, hkf, hgf, hst, hgrp, fun n s' hn hs' hg' => ?_⟩
            by_cases heq : n = k.val
            · omega
            · have := hall n s' (by omega) hs' hg'; omega
      · have hne : st.group.val ≠ group.val := by
          intro heq; exact (by assumption : ¬st.group = group) (UScalar.eq_of_val_eq heq)
        simp only [WP.spec_ok]
        cases found with
        | none =>
          intro n s' hn hs'
          by_cases heq : n = k.val
          · subst heq; cases hst.symm.trans hs'; exact hne
          · exact hinv n s' (by omega) hs'
        | some fl =>
          obtain ⟨first, last⟩ := fl
          obtain ⟨kf, kl, hle, hkl_lt, hkf, hgf, hkl, hgl, hall⟩ := hinv
          refine ⟨kf, kl, hle, by omega, hkf, hgf, hkl, hgl, fun n s' hn hs' hg' => ?_⟩
          by_cases heq : n = k.val
          · subst heq; cases hst.symm.trans hs'; exact absurd hg' hne
          · exact hall n s' (by omega) hs' hg'
    intro found1 hfound1
    apply WP.spec_bind (sat_add_spec k 1#usize)
    intro k1 hk1
    have ek : k1.val = k.val + 1 := by scalar_tac
    simp only [WP.spec_ok]
    exact ⟨⟨by omega, ek ▸ hfound1⟩, by omega⟩
  · exact ⟨Nat.zero_le _, fun _ _ h => by simp at h⟩

theorem arrow_joined_spec (s : scene.Scene) (w : WellFormed s) (group from_g to_g : Usize) :
    stroke.arrow_joined s group from_g to_g ⦃ b =>
      (b = true ↔ ArrowJoined s group.val from_g.val to_g.val) ⦄ := by
  unfold stroke.arrow_joined ArrowJoined
  obtain ⟨o, ho, hnone, hsome⟩ := returns (group_ends_spec s group)
  simp only [ho, Std.bind_ok]
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨first, last, ⟨kf, _, _, hkf, hgf, _⟩, _⟩
    exact hnone.mp rfl kf first hkf hgf
  | some fl =>
    obtain ⟨first, last⟩ := fl
    have hge : GroupEnds s group.val first last := (hsome first last).mp rfl
    have ⟨kf, kl, _, hkf, _, hkl, _, _⟩ := hge
    have sf := w.strokes _ _ hkf
    have sl := w.strokes _ _ hkl
    have uniq : ∀ f' l', GroupEnds s group.val f' l' → f' = first ∧ l' = last := by
      intro f' l' h'
      have e := (hsome f' l').mpr h'
      cases e; exact ⟨rfl, rfl⟩
    apply WP.spec_bind (point_ink_spec first.a first.half sf.aInRange sf.halfNonneg sf.halfSmall)
    intro start hstart
    apply WP.spec_bind (point_ink_spec last.b last.half sl.bInRange sl.halfNonneg sl.halfSmall)
    intro end_ hend
    obtain ⟨b1, hb1, hb1'⟩ := returns (touches_group_spec s w first.a first.half start from_g hstart)
    simp only [hb1, Std.bind_ok]
    cases b1 with
    | false =>
      simp only [Bool.false_eq_true, ite_false, WP.spec_ok, false_iff]
      rintro ⟨f', l', hge', hf', _⟩
      obtain ⟨rfl, rfl⟩ := uniq f' l' hge'
      have := hb1'.mpr hf'; cases this
    | true =>
      simp only [ite_true]
      apply WP.spec_mono (touches_group_spec s w last.b last.half end_ to_g hend)
      intro b2 hb2
      rw [hb2]
      constructor
      · intro h2; exact ⟨first, last, hge, hb1'.mp rfl, h2⟩
      · rintro ⟨f', l', hge', _, hl'⟩
        obtain ⟨rfl, rfl⟩ := uniq f' l' hge'
        exact hl'

theorem broken_arrows_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.groups.val.length ≤ Usize.max) :
    stroke.broken_arrows s out
      ⦃ r => Appends out.val r.val s.groups.val.length (fun v => ∃ k, ArrowBroken s k v) ⦄ := by
  unfold stroke.broken_arrows stroke.broken_arrows_loop
  refine WP.spec_mono (scan_spec (stroke.broken_arrows_loop.body s) out 0#usize
    s.groups.val.length 1 (ArrowBroken s) (by simp) (by simpa using room) ?_) ?_
  · intro o k hk ho
    unfold stroke.broken_arrows_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨entry, hentry, hlt, hmax, hget⟩ := group_at s k (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    cases hkind : entry.kind with
    | Line =>
      simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨e', _, _, he, hka, _⟩ => ?_)
      cases hentry.symm.trans he; rw [hkind] at hka; cases hka
    | PassBox =>
      simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨e', _, _, he, hka, _⟩ => ?_)
      cases hentry.symm.trans he; rw [hkind] at hka; cases hka
    | Arrow fg tg =>
      obtain ⟨b, hb, hb'⟩ := returns (arrow_joined_spec s w entry.group fg tg)
      simp only [hb, Std.bind_ok]
      cases b with
      | true =>
        simp only [ite_true, WP.spec_ok]
        refine Appends.refl (fun v ⟨e', fg', tg', he, hka, hnj, _⟩ => ?_)
        cases hentry.symm.trans he; rw [hkind] at hka; cases hka
        exact hnj (hb'.mp rfl)
      | false =>
        simp only [Bool.false_eq_true, ite_false]
        apply WP.spec_bind (finding_spec .StrokeBroken entry.group none)
        rintro f ⟨h1, h2, h3⟩
        apply WP.spec_mono (alloc.vec.Vec.push_spec o f (by have := ho hlt; omega))
        intro r hr
        refine ⟨[f], hr, by simp, fun v ⟨e', _, _, he, _, _, hv⟩ => ?_⟩
        cases hentry.symm.trans he
        exact ⟨f, List.mem_singleton_self _, by rw [hv, h1, h2, h3]; exact ⟨rfl, rfl, rfl⟩⟩
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨k, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hk, _⟩ := h'
    exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp hk).1, h⟩

/-- Everything the rules about strokes forbid. -/
def ViolatesStroke (s : scene.Scene) (v : Subject) : Prop :=
  StrokeOut s v ∨ StrokeLoose s v ∨ (∃ i, OnLabel s i v) ∨
  (∃ i, OnBox s i v) ∨ (∃ k, ArrowBroken s k v)

theorem check_strokes_spec (a : scene.Admitted) (w : WellFormed a.scene)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 537003008 ≤ Usize.max) :
    stroke.check_strokes a out
      ⦃ r => Appends out.val r.val 537003008 (ViolatesStroke a.scene) ⦄ := by
  have hs_p : ParentsEarlier a.scene :=
    fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hn := w.itemCount
  have hs := w.strokeCount
  have hg := w.groupCount
  have product : a.scene.items.val.length * a.scene.strokes.val.length ≤ 268435456 :=
    Nat.mul_le_mul hn hs
  unfold stroke.check_strokes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (outside_canvas_strokes_spec a.scene w out (by omega))
  intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (outside_parent_strokes_spec a.scene w o1 (by omega))
  intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (on_labels_spec a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_bind (on_boxes_spec a.scene w hs_p o3 (by omega))
  intro o4 a4
  have l4 := a4.length_le
  apply WP.spec_mono (broken_arrows_spec a.scene w o4 (by omega))
  intro r a5
  refine ((((a1.trans a2).trans a3).trans a4).trans a5).weaken (by omega) (fun v h => ?_)
  rcases h with h | h | h | h | h
  · exact Or.inl (Or.inl (Or.inl (Or.inl h)))
  · exact Or.inl (Or.inl (Or.inl (Or.inr h)))
  · exact Or.inl (Or.inl (Or.inr h))
  · exact Or.inl (Or.inr h)
  · exact Or.inr h

end Tympan.Kernel
