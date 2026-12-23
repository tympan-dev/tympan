import Proofs.Snap

/-!
# Fitted heights (T8)

`value` says where `fit` puts a height, in integers; `fit_spec` that the kernel computes it, and
everything else follows from `value`. The theorem that keeps a report honest is `fit_covers`:
every point of a letter whose heights lie between `lo` and `hi` is drawn between
`fit_bottom lo` and `fit_top hi`, the rectangle the checker is given.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## The arithmetic -/

/-- A height as the size alone puts it: `floor(h size / upem)`. -/
def sc (on : fit.Fit) (h : Int) : Int := h * on.size.val / on.upem.val

/-- The whole pixel nearest to `v` sub-units, ties upward. -/
def near (v : Int) : Int := (v + 512) / 1024 * 1024

/-- A height between `low` and `high`, which go to `lt` and `ht`, in proportion. -/
def lerp (low high lt ht h : Int) : Int := lt + (h - low) * (ht - lt) / (high - low)

def underV (on : fit.Fit) (h : Int) : Int := if -on.band.val ≤ h then 0 else sc on h

def pastV (on : fit.Fit) (line to' h : Int) : Int :=
  if h ≤ line + on.band.val then to' else to' + sc on (h - line)

def oneV (on : fit.Fit) (line to' h : Int) : Int :=
  if h ≤ 0 then underV on h else if h < line then lerp 0 line 0 to' h else pastV on line to' h

def bothV (on : fit.Fit) (h : Int) : Int :=
  if h ≤ 0 then underV on h
  else if h < on.x.val then lerp 0 on.x.val 0 on.x_to.val h
  else if h ≤ on.x.val + on.band.val then on.x_to.val
  else if h < on.cap.val then
    lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val h
  else pastV on on.cap.val on.cap_to.val h

/-- Where a height of a letter that takes `takes` goes, before it is narrowed to an `i32`. -/
def value (on : fit.Fit) (takes : fit.Takes) (h : Int) : Int :=
  if takes.x then
    if takes.cap then bothV on h else oneV on on.x.val on.x_to.val h
  else if takes.cap then oneV on on.cap.val on.cap_to.val h
  else sc on h

/-- What `fit_lines` makes: the bounds everything else needs. -/
structure Made (on : fit.Fit) : Prop where
  x_pos : 0 < on.x.val
  band_nonneg : 0 ≤ on.band.val
  lines : on.x.val + on.band.val < on.cap.val
  cap_top : on.cap.val ≤ 65536
  upem_pos : 0 < on.upem.val
  upem_top : on.upem.val ≤ 16384
  size_pos : 0 < on.size.val
  size_top : on.size.val ≤ 16777216
  x_to_low : 1024 ≤ on.x_to.val
  apart : on.x_to.val + 1024 ≤ on.cap_to.val
  cap_to_top : on.cap_to.val ≤ 1073745408
  x_whole : on.x_to.val % 1024 = 0
  cap_whole : on.cap_to.val % 1024 = 0
  band_small : on.band.val * on.size.val < 512 * on.upem.val

/-! ## The size alone -/

theorem sc_mono {on : fit.Fit} (m : Made on) {a b : Int} (h : a ≤ b) : sc on a ≤ sc on b :=
  Int.ediv_le_ediv m.upem_pos (Int.mul_le_mul_of_nonneg_right h (Int.le_of_lt m.size_pos))

theorem sc_zero (on : fit.Fit) : sc on 0 = 0 := by simp [sc]

theorem sc_nonpos {on : fit.Fit} (m : Made on) {h : Int} (le : h ≤ 0) : sc on h ≤ 0 :=
  sc_zero on ▸ sc_mono m le

theorem sc_nonneg {on : fit.Fit} (m : Made on) {h : Int} (le : 0 ≤ h) : 0 ≤ sc on h :=
  sc_zero on ▸ sc_mono m le

/-- `sc h` is the whole number under `h size / upem`. -/
theorem sc_floor {on : fit.Fit} (m : Made on) (h : Int) :
    sc on h * on.upem.val ≤ h * on.size.val ∧
    h * on.size.val < sc on h * on.upem.val + on.upem.val := by
  have u := m.upem_pos
  have split := Int.ediv_mul_add_emod (h * on.size.val) on.upem.val
  have low := Int.emod_nonneg (h * on.size.val) (Int.ne_of_gt u)
  have high := Int.emod_lt_of_pos (h * on.size.val) u
  unfold sc
  omega

/-- A height of magnitude at most `2^33` scales inside an `i64`. -/
theorem sc_range {on : fit.Fit} (m : Made on) {h : Int} (low : -8589934592 ≤ h)
    (high : h ≤ 8589934592) :
    -144115188075855872 ≤ sc on h ∧ sc on h ≤ 144115188075855872 := by
  have cp := product_bound (a := h) (b := on.size.val) (A := 8589934592) (B := 16777216)
    low high (Int.le_of_lt m.size_pos) m.size_top (by omega)
  have u := m.upem_pos
  unfold sc
  constructor
  · apply Int.le_ediv_of_mul_le u
    have := m.upem_top
    omega
  · have : h * on.size.val / on.upem.val ≤ 144115188075855872 * on.upem.val / on.upem.val :=
      Int.ediv_le_ediv u (by omega)
    rwa [Int.mul_ediv_cancel _ (Int.ne_of_gt u)] at this

/-! ## Each piece never goes down -/

theorem lerp_mono {low high lt ht a b : Int} (wide : low < high) (up : lt ≤ ht) (h : a ≤ b) :
    lerp low high lt ht a ≤ lerp low high lt ht b := by
  unfold lerp
  have := Int.ediv_le_ediv (show 0 < high - low by omega)
    (Int.mul_le_mul_of_nonneg_right (show a - low ≤ b - low by omega)
      (show 0 ≤ ht - lt by omega))
  omega

theorem lerp_low (low high lt ht : Int) : lerp low high lt ht low = lt := by simp [lerp]

theorem lerp_high {low high : Int} (lt ht : Int) (wide : low < high) :
    lerp low high lt ht high = ht := by
  unfold lerp
  rw [Int.mul_ediv_cancel_left _ (by omega)]
  omega

theorem lerp_within {low high lt ht h : Int} (wide : low < high) (up : lt ≤ ht)
    (above : low ≤ h) (below : h ≤ high) :
    lt ≤ lerp low high lt ht h ∧ lerp low high lt ht h ≤ ht := by
  constructor
  · simpa [lerp_low] using lerp_mono wide up above
  · simpa [lerp_high lt ht wide] using lerp_mono wide up below

/-- Two pieces that never go down, the first under `m` and the second over it, joined after `a`,
never go down. -/
theorem glue {f g : Int → Int} {a m : Int}
    (first : ∀ x y, x ≤ y → y ≤ a → f x ≤ f y) (under : ∀ x, x ≤ a → f x ≤ m)
    (second : ∀ x y, a < x → x ≤ y → g x ≤ g y) (over : ∀ x, a < x → m ≤ g x)
    (x y : Int) (h : x ≤ y) :
    (if x ≤ a then f x else g x) ≤ (if y ≤ a then f y else g y) := by
  by_cases hx : x ≤ a <;> by_cases hy : y ≤ a <;> simp only [hx, hy, if_true, if_false]
  · exact first x y h hy
  · exact Int.le_trans (under x hx) (over y (by omega))
  · omega
  · exact second x y (by omega) h

theorem underV_mono {on : fit.Fit} (m : Made on) (x y : Int) (h : x ≤ y) (top : y ≤ 0) :
    underV on x ≤ underV on y := by
  unfold underV
  by_cases hx : -on.band.val ≤ x
  · rw [if_pos hx, if_pos (by omega)]
  · rw [if_neg hx]
    split
    · exact sc_nonpos m (by omega)
    · exact sc_mono m h

theorem underV_nonpos {on : fit.Fit} (m : Made on) (h : Int) (top : h ≤ 0) : underV on h ≤ 0 := by
  unfold underV
  split
  · exact Int.le_refl 0
  · exact sc_nonpos m top

theorem pastV_mono {on : fit.Fit} (m : Made on) {line to' : Int} (x y : Int) (h : x ≤ y) :
    pastV on line to' x ≤ pastV on line to' y := by
  have band := m.band_nonneg
  unfold pastV
  by_cases hx : x ≤ line + on.band.val
  · rw [if_pos hx]
    split
    · exact Int.le_refl _
    · have := sc_nonneg m (show 0 ≤ y - line by omega)
      omega
  · rw [if_neg hx, if_neg (by omega)]
    have := sc_mono m (show x - line ≤ y - line by omega)
    omega

theorem pastV_from {on : fit.Fit} (m : Made on) {line to' h : Int} (above : line ≤ h) :
    to' ≤ pastV on line to' h := by
  unfold pastV
  split
  · exact Int.le_refl _
  · have := sc_nonneg m (show 0 ≤ h - line by omega)
    omega

/-- What stands between the baseline and above: from zero on, never down. -/
theorem oneV_mono {on : fit.Fit} (m : Made on) {line to' : Int} (line_pos : 0 < line)
    (to_nonneg : 0 ≤ to') (x y : Int) (h : x ≤ y) : oneV on line to' x ≤ oneV on line to' y := by
  unfold oneV
  refine glue (a := 0) (m := 0) (f := underV on)
    (g := fun z => if z < line then lerp 0 line 0 to' z else pastV on line to' z)
    (fun a b ab top => underV_mono m a b ab top)
    (fun a top => underV_nonpos m a top) (fun a b pos ab => ?_) (fun a pos => ?_) x y h
  · have split := glue (a := line - 1) (m := to') (f := lerp 0 line 0 to')
      (g := pastV on line to') (fun c d cd _ => lerp_mono line_pos to_nonneg cd)
      (fun c top => Int.le_trans (lerp_mono line_pos to_nonneg (show c ≤ line by omega))
        (Int.le_of_eq (lerp_high 0 to' line_pos)))
      (fun c d _ cd => pastV_mono m c d cd) (fun c top => pastV_from m (by omega)) a b ab
    simpa only [show ∀ z : Int, (z ≤ line - 1) = (z < line) from fun z => by
      apply propext; omega] using split
  · split
    · have := lerp_mono (low := 0) (high := line) (lt := 0) (ht := to') line_pos to_nonneg
        (show (0 : Int) ≤ a by omega)
      simpa [lerp_low] using this
    · exact Int.le_trans to_nonneg (pastV_from m (by omega))

theorem bothV_mono {on : fit.Fit} (m : Made on) (x y : Int) (h : x ≤ y) :
    bothV on x ≤ bothV on y := by
  have xp := m.x_pos
  have bn := m.band_nonneg
  have ln := m.lines
  have xl := m.x_to_low
  have ap := m.apart
  have xt : (0 : Int) ≤ on.x_to.val := by omega
  have ct : on.x_to.val ≤ on.cap_to.val := by omega
  -- From the top of the band to the capitals' line, and above it.
  have upper : ∀ a b, on.x.val + on.band.val < a → a ≤ b →
      (if a < on.cap.val then
        lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val a
        else pastV on on.cap.val on.cap_to.val a) ≤
      (if b < on.cap.val then
        lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val b
        else pastV on on.cap.val on.cap_to.val b) := by
    intro a b _ ab
    have split := glue (a := on.cap.val - 1) (m := on.cap_to.val)
      (f := lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val)
      (g := pastV on on.cap.val on.cap_to.val) (fun c d cd _ => lerp_mono ln ct cd)
      (fun c top => Int.le_trans (lerp_mono ln ct (show c ≤ on.cap.val by omega))
        (Int.le_of_eq (lerp_high on.x_to.val on.cap_to.val ln)))
      (fun c d _ cd => pastV_mono m c d cd) (fun c top => pastV_from m (by omega)) a b ab
    simpa only [show ∀ z : Int, (z ≤ on.cap.val - 1) = (z < on.cap.val) from fun z => by
      apply propext; omega] using split
  have upper_from : ∀ a, on.x.val + on.band.val < a → on.x_to.val ≤
      (if a < on.cap.val then
        lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val a
        else pastV on on.cap.val on.cap_to.val a) := by
    intro a above
    split
    · exact (lerp_within ln ct (by omega) (by omega)).1
    · exact Int.le_trans ct (pastV_from m (by omega))
  -- The band, and what is above it.
  have middle : ∀ a b, on.x.val ≤ a → a ≤ b →
      (if a ≤ on.x.val + on.band.val then on.x_to.val else
        if a < on.cap.val then
          lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val a
        else pastV on on.cap.val on.cap_to.val a) ≤
      (if b ≤ on.x.val + on.band.val then on.x_to.val else
        if b < on.cap.val then
          lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val b
        else pastV on on.cap.val on.cap_to.val b) := by
    intro a b _ ab
    exact glue (a := on.x.val + on.band.val) (m := on.x_to.val) (f := fun _ => on.x_to.val)
      (fun _ _ _ _ => Int.le_refl _) (fun _ _ => Int.le_refl _) upper upper_from a b ab
  have middle_from : ∀ a, on.x.val ≤ a → on.x_to.val ≤
      (if a ≤ on.x.val + on.band.val then on.x_to.val else
        if a < on.cap.val then
          lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val a
        else pastV on on.cap.val on.cap_to.val a) := by
    intro a _
    split
    · exact Int.le_refl _
    · exact upper_from a (by omega)
  unfold bothV
  refine glue (a := 0) (m := 0) (f := underV on)
    (g := fun z => if z < on.x.val then lerp 0 on.x.val 0 on.x_to.val z
      else if z ≤ on.x.val + on.band.val then on.x_to.val
      else if z < on.cap.val then
        lerp (on.x.val + on.band.val) on.cap.val on.x_to.val on.cap_to.val z
      else pastV on on.cap.val on.cap_to.val z)
    (fun a b ab top => underV_mono m a b ab top)
    (fun a top => underV_nonpos m a top) (fun a b pos ab => ?_) (fun a pos => ?_) x y h
  · have split := glue (a := on.x.val - 1) (m := on.x_to.val)
      (f := lerp 0 on.x.val 0 on.x_to.val)
      (fun c d cd _ => lerp_mono xp xt cd)
      (fun c top => Int.le_trans (lerp_mono xp xt (show c ≤ on.x.val by omega))
        (Int.le_of_eq (lerp_high 0 on.x_to.val xp)))
      (fun c d above cd => middle c d (by omega) cd)
      (fun c above => middle_from c (by omega)) a b ab
    simpa only [show ∀ z : Int, (z ≤ on.x.val - 1) = (z < on.x.val) from fun z => by
      apply propext; omega] using split
  · split
    · have := lerp_mono (low := 0) (high := on.x.val) (lt := 0) (ht := on.x_to.val) xp xt
        (show (0 : Int) ≤ a by omega)
      simpa [lerp_low] using this
    · exact Int.le_trans xt (middle_from a (by omega))

theorem value_mono {on : fit.Fit} (m : Made on) (takes : fit.Takes) (x y : Int) (h : x ≤ y) :
    value on takes x ≤ value on takes y := by
  have xp := m.x_pos
  have bn := m.band_nonneg
  have ln := m.lines
  have xl := m.x_to_low
  have ap := m.apart
  unfold value
  split
  · split
    · exact bothV_mono m x y h
    · exact oneV_mono m m.x_pos (by omega) x y h
  · split
    · exact oneV_mono m (by omega) (by omega) x y h
    · exact sc_mono m h

/-! ## The kernel computes `value` -/

theorem scaled_spec (h : I64) (on : fit.Fit) (m : Made on) (low : -8589934592 ≤ h.val)
    (high : h.val ≤ 8589934592) : fit.scaled h on ⦃ r => r.val = sc on h.val ⦄ := by
  have cp := product_bound (a := h.val) (b := on.size.val) (A := 8589934592) (B := 16777216)
    low high (Int.le_of_lt m.size_pos) m.size_top (by omega)
  unfold fit.scaled
  apply WP.spec_bind (times_spec h on.size (by omega) (by omega))
  intro i hi
  refine WP.spec_mono (floor_div_spec i on.upem m.upem_pos) (fun q hq => ?_)
  rw [hq, hi]
  rfl

theorem between_spec (h low high lt ht : I64) (low0 : 0 ≤ low.val) (above : low.val ≤ h.val)
    (below : h.val ≤ high.val) (wide : low.val < high.val) (top : high.val ≤ 65536)
    (lt0 : 0 ≤ lt.val) (up : lt.val ≤ ht.val) (ht_top : ht.val ≤ 1073745408) :
    fit.between h low high lt ht ⦃ r => r.val = lerp low.val high.val lt.val ht.val h.val ⦄ := by
  have cp := product_bound (a := h.val - low.val) (b := ht.val - lt.val) (A := 65536)
    (B := 1073745408) (by omega) (by omega) (by omega) (by omega) (by omega)
  have w := lerp_within (lt := lt.val) (ht := ht.val) wide up above below
  unfold lerp at w
  have s1 := i64_sat_sub h low (by omega) (by omega)
  have s2 := i64_sat_sub ht lt (by omega) (by omega)
  have s3 := i64_sat_sub high low (by omega) (by omega)
  unfold fit.between
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_spec _ _ (by rw [s1, s2]; omega) (by rw [s1, s2]; omega))
  intro rise hr
  rw [s1, s2] at hr
  apply WP.spec_bind (floor_div_spec rise _ (by rw [s3]; omega))
  intro q hq
  rw [hr, s3] at hq
  simp only [WP.spec_ok]
  have add := i64_sat_add lt q (by omega) (by omega)
  rw [add, hq]
  rfl

theorem under_spec (h : I64) (on : fit.Fit) (m : Made on) (low : -2147483648 ≤ h.val)
    (top : h.val ≤ 0) : fit.under h on ⦃ r => r.val = underV on h.val ⦄ := by
  have bn := m.band_nonneg
  have ln := m.lines
  have ct := m.cap_top
  have xp := m.x_pos
  have s := i64_sat_sub 0#i64 on.band (by simp; omega) (by simp; omega)
  have zero : (0#i64).val = 0 := by simp
  unfold fit.under
  simp only [lift, Std.bind_ok]
  split
  · have : (core.num.I64.saturating_sub 0#i64 on.band).val ≤ h.val := by scalar_tac
    simp only [WP.spec_ok, underV]
    rw [if_pos (by omega)]
    simp
  · have : h.val < (core.num.I64.saturating_sub 0#i64 on.band).val := by scalar_tac
    refine WP.spec_mono (scaled_spec h on m (by omega) (by omega)) (fun r hr => ?_)
    rw [hr, underV, if_neg (by omega)]

theorem past_spec (h line to' : I64) (on : fit.Fit) (m : Made on) (above : line.val ≤ h.val)
    (line0 : 0 ≤ line.val) (line_top : line.val ≤ 65536) (top : h.val ≤ 2147483647)
    (to0 : 0 ≤ to'.val) (to_top : to'.val ≤ 1073745408) :
    fit.past h line to' on ⦃ r => r.val = pastV on line.val to'.val h.val ⦄ := by
  have bn := m.band_nonneg
  have ln := m.lines
  have ct := m.cap_top
  have xp := m.x_pos
  have s := i64_sat_add line on.band (by omega) (by omega)
  unfold fit.past
  simp only [lift, Std.bind_ok]
  split
  · have : h.val ≤ (core.num.I64.saturating_add line on.band).val := by scalar_tac
    simp only [WP.spec_ok, pastV]
    rw [if_pos (by omega)]
  · have : (core.num.I64.saturating_add line on.band).val < h.val := by scalar_tac
    have d := i64_sat_sub h line (by omega) (by omega)
    apply WP.spec_bind (scaled_spec _ on m (by rw [d]; omega) (by rw [d]; omega))
    intro i hi
    rw [d] at hi
    have r := sc_range m (h := h.val - line.val) (by omega) (by omega)
    have add := i64_sat_add to' i (by omega) (by omega)
    simp only [WP.spec_ok, pastV]
    rw [if_neg (by omega), add, hi]

theorem one_line_spec (h line to' : I64) (on : fit.Fit) (m : Made on)
    (low : -2147483648 ≤ h.val) (top : h.val ≤ 2147483647) (line_pos : 0 < line.val)
    (line_top : line.val ≤ 65536) (to0 : 0 ≤ to'.val) (to_top : to'.val ≤ 1073745408) :
    fit.one_line h line to' on ⦃ r => r.val = oneV on line.val to'.val h.val ⦄ := by
  have zero : (0#i64).val = 0 := by simp
  unfold fit.one_line
  split
  · have le : h.val ≤ 0 := by scalar_tac
    refine WP.spec_mono (under_spec h on m low le) (fun r hr => ?_)
    rw [hr, oneV, if_pos le]
  · have pos : 0 < h.val := by scalar_tac
    split
    · have lt : h.val < line.val := by scalar_tac
      refine WP.spec_mono (between_spec h 0#i64 line 0#i64 to' (by simp) (by omega) (by omega)
        (by omega) line_top (by simp) (by omega) to_top) (fun r hr => ?_)
      rw [hr, oneV, if_neg (by omega), if_pos lt, zero]
    · have ge : line.val ≤ h.val := by scalar_tac
      refine WP.spec_mono (past_spec h line to' on m ge (by omega) line_top top to0 to_top)
        (fun r hr => ?_)
      rw [hr, oneV, if_neg (by omega), if_neg (by omega)]

theorem both_lines_spec (h : I64) (on : fit.Fit) (m : Made on) (low : -2147483648 ≤ h.val)
    (top : h.val ≤ 2147483647) : fit.both_lines h on ⦃ r => r.val = bothV on h.val ⦄ := by
  have zero : (0#i64).val = 0 := by simp
  have xp := m.x_pos
  have bn := m.band_nonneg
  have ln := m.lines
  have ct := m.cap_top
  have xl := m.x_to_low
  have ap := m.apart
  have capt := m.cap_to_top
  have s := i64_sat_add on.x on.band (by omega) (by omega)
  unfold fit.both_lines
  split
  · have le : h.val ≤ 0 := by scalar_tac
    refine WP.spec_mono (under_spec h on m low le) (fun r hr => ?_)
    rw [hr, bothV, if_pos le]
  · have pos : 0 < h.val := by scalar_tac
    split
    · have lt : h.val < on.x.val := by scalar_tac
      refine WP.spec_mono (between_spec h 0#i64 on.x 0#i64 on.x_to (by simp) (by omega) (by omega)
        (by omega) (by omega) (by simp) (by omega) (by omega)) (fun r hr => ?_)
      rw [hr, bothV, if_neg (by omega), if_pos lt, zero]
    · have ge : on.x.val ≤ h.val := by scalar_tac
      simp only [lift, Std.bind_ok]
      split
      · have : h.val ≤ (core.num.I64.saturating_add on.x on.band).val := by scalar_tac
        simp only [WP.spec_ok, bothV]
        rw [if_neg (by omega), if_neg (by omega), if_pos (by omega)]
      · have over : (core.num.I64.saturating_add on.x on.band).val < h.val := by scalar_tac
        split
        · have lt : h.val < on.cap.val := by scalar_tac
          refine WP.spec_mono (between_spec h _ on.cap on.x_to on.cap_to (by omega) (by omega)
            (by omega) (by omega) ct (by omega) (by omega) capt) (fun r hr => ?_)
          rw [hr, bothV, if_neg (by omega), if_neg (by omega), if_neg (by omega), if_pos lt, s]
        · have ge' : on.cap.val ≤ h.val := by scalar_tac
          refine WP.spec_mono (past_spec h on.cap on.cap_to on m ge' (by omega) ct top (by omega)
            capt) (fun r hr => ?_)
          rw [hr, bothV, if_neg (by omega), if_neg (by omega), if_neg (by omega),
            if_neg (by omega)]

/-- `fit` puts a height where `value` says, narrowed to an `i32`. -/
theorem fit_spec (height : I32) (on : fit.Fit) (takes : fit.Takes) (m : Made on) :
    fit.fit height on takes ⦃ r => r.val = clamp (value on takes height.val) ⦄ := by
  have h0 : -2147483648 ≤ height.val := by scalar_tac
  have h1 : height.val ≤ 2147483647 := by scalar_tac
  have hc := core.convert.num.FromI64I32.from_val_eq height
  have xp := m.x_pos
  have bn := m.band_nonneg
  have ln := m.lines
  have ct := m.cap_top
  have xl := m.x_to_low
  have ap := m.apart
  have capt := m.cap_to_top
  unfold fit.fit
  simp only [lift, Std.bind_ok]
  split
  · rename_i tx
    split
    · rename_i tc
      apply WP.spec_bind (both_lines_spec _ on m (by omega) (by omega))
      intro i hi
      refine WP.spec_mono (narrow_spec i) (fun r hr => ?_)
      rw [hr, hi, hc, value, if_pos tx, if_pos tc]
    · rename_i tc
      apply WP.spec_bind (one_line_spec _ on.x on.x_to on m (by omega) (by omega) xp (by omega)
        (by omega) (by omega))
      intro i hi
      refine WP.spec_mono (narrow_spec i) (fun r hr => ?_)
      rw [hr, hi, hc, value, if_pos tx, if_neg tc]
  · rename_i tx
    split
    · rename_i tc
      apply WP.spec_bind (one_line_spec _ on.cap on.cap_to on m (by omega) (by omega) (by omega)
        ct (by omega) capt)
      intro i hi
      refine WP.spec_mono (narrow_spec i) (fun r hr => ?_)
      rw [hr, hi, hc, value, if_neg tx, if_pos tc]
    · rename_i tc
      apply WP.spec_bind (scaled_spec _ on m (by omega) (by omega))
      intro i hi
      refine WP.spec_mono (narrow_spec i) (fun r hr => ?_)
      rw [hr, hi, hc, value, if_neg tx, if_neg tc]

/-- Where `fit` puts a height. -/
def fitted (on : fit.Fit) (takes : fit.Takes) (h : Int) : Int := clamp (value on takes h)

theorem fitted_mono {on : fit.Fit} (m : Made on) (takes : fit.Takes) {a b : Int} (h : a ≤ b) :
    fitted on takes a ≤ fitted on takes b := clamp_mono (value_mono m takes a b h)

/-- The highest of `fit` over every `Takes`. -/
def topV (on : fit.Fit) (h : Int) : Int :=
  max (max (fitted on ⟨false, false⟩ h) (fitted on ⟨true, false⟩ h))
    (max (fitted on ⟨false, true⟩ h) (fitted on ⟨true, true⟩ h))

/-- The lowest. -/
def bottomV (on : fit.Fit) (h : Int) : Int :=
  min (min (fitted on ⟨false, false⟩ h) (fitted on ⟨true, false⟩ h))
    (min (fitted on ⟨false, true⟩ h) (fitted on ⟨true, true⟩ h))

theorem fit_greater_spec (a b : I32) : fit.greater a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold fit.greater
  split
  · have : a.val < b.val := by scalar_tac
    simp only [WP.spec_ok]; omega
  · have : b.val ≤ a.val := by scalar_tac
    simp only [WP.spec_ok]; omega

theorem fit_lesser_spec (a b : I32) : fit.lesser a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold fit.lesser
  split
  · have : b.val < a.val := by scalar_tac
    simp only [WP.spec_ok]; omega
  · have : a.val ≤ b.val := by scalar_tac
    simp only [WP.spec_ok]; omega

theorem fit_top_spec (height : I32) (on : fit.Fit) (m : Made on) :
    fit.fit_top height on ⦃ r => r.val = topV on height.val ⦄ := by
  unfold fit.fit_top
  apply WP.spec_bind (fit_spec height on _ m)
  intro a ha
  apply WP.spec_bind (fit_spec height on _ m)
  intro b hb
  apply WP.spec_bind (fit_spec height on _ m)
  intro c hc
  apply WP.spec_bind (fit_spec height on _ m)
  intro d hd
  apply WP.spec_bind (fit_greater_spec a b)
  intro i hi
  apply WP.spec_bind (fit_greater_spec c d)
  intro j hj
  refine WP.spec_mono (fit_greater_spec i j) (fun r hr => ?_)
  rw [hr, hi, hj, ha, hb, hc, hd]
  rfl

theorem fit_bottom_spec (height : I32) (on : fit.Fit) (m : Made on) :
    fit.fit_bottom height on ⦃ r => r.val = bottomV on height.val ⦄ := by
  unfold fit.fit_bottom
  apply WP.spec_bind (fit_spec height on _ m)
  intro a ha
  apply WP.spec_bind (fit_spec height on _ m)
  intro b hb
  apply WP.spec_bind (fit_spec height on _ m)
  intro c hc
  apply WP.spec_bind (fit_spec height on _ m)
  intro d hd
  apply WP.spec_bind (fit_lesser_spec a b)
  intro i hi
  apply WP.spec_bind (fit_lesser_spec c d)
  intro j hj
  refine WP.spec_mono (fit_lesser_spec i j) (fun r hr => ?_)
  rw [hr, hi, hj, ha, hb, hc, hd]
  rfl

theorem bottom_le_fitted (on : fit.Fit) (takes : fit.Takes) (h : Int) :
    bottomV on h ≤ fitted on takes h ∧ fitted on takes h ≤ topV on h := by
  obtain ⟨x, c⟩ := takes
  unfold bottomV topV
  cases x <;> cases c <;> omega

/-! ## The theorems -/

/-- What `fit_lines` answers: `None` exactly outside the admitted lines and sizes, and else the
fit with its lines on the nearest pixels, at least a pixel apart. -/
def Admits (lines : fit.Lines) (size upem : I32) : Prop :=
  0 < lines.x.val ∧ 0 ≤ lines.over.val ∧ lines.x.val + lines.over.val < lines.cap.val ∧
  lines.cap.val ≤ 65536 ∧ 0 < upem.val ∧ upem.val ≤ 16384 ∧ 0 < size.val ∧
  size.val ≤ 16777216 ∧ lines.cap.val * size.val / upem.val ≤ 1073741824

theorem nearest_pixel_spec (v : I64) (low : 0 ≤ v.val) (high : v.val ≤ 1073741824) :
    fit.nearest_pixel v ⦃ r => r.val = near v.val ⦄ := by
  have half : (512#i64).val = 512 := by simp
  have whole : (1024#i64).val = 1024 := by simp
  have s := i64_sat_add v 512#i64 (by rw [half]; omega) (by rw [half]; omega)
  rw [half] at s
  unfold fit.nearest_pixel
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (floor_div_spec _ 1024#i64 (by rw [whole]; omega))
  intro q hq
  rw [s, whole] at hq
  refine WP.spec_mono (times_spec q 1024#i64 (by rw [whole]; omega) (by rw [whole]; omega))
    (fun r hr => ?_)
  rw [hr, hq, whole]
  rfl

theorem higher_spec (a b : I64) : fit.higher a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold fit.higher
  split
  · have : a.val < b.val := by scalar_tac
    simp only [WP.spec_ok]; omega
  · have : b.val ≤ a.val := by scalar_tac
    simp only [WP.spec_ok]; omega

theorem fit_lines_spec (lines : fit.Lines) (size upem : I32) (level : Bool) :
    fit.fit_lines lines size upem level ⦃ o =>
      (∀ on, o = some on →
        Made on ∧ Admits lines size upem ∧
        on.x.val = lines.x.val ∧ on.cap.val = lines.cap.val ∧ on.size.val = size.val ∧
        on.upem.val = upem.val ∧
        on.band.val = (if level = true ∧ lines.over.val * size.val / upem.val * 2 < 1024
          then lines.over.val else 0) ∧
        on.x_to.val = max (near (lines.x.val * size.val / upem.val)) 1024 ∧
        on.cap_to.val = max (near (lines.cap.val * size.val / upem.val)) (on.x_to.val + 1024)) ∧
      (o = none ↔ ¬ Admits lines size upem) ⦄ := by
  have vx := core.convert.num.FromI64I32.from_val_eq lines.x
  have vc := core.convert.num.FromI64I32.from_val_eq lines.cap
  have vo := core.convert.num.FromI64I32.from_val_eq lines.over
  have vs := core.convert.num.FromI64I32.from_val_eq size
  have vu := core.convert.num.FromI64I32.from_val_eq upem
  have b1 : -2147483648 ≤ lines.x.val ∧ lines.x.val ≤ 2147483647 := by scalar_tac
  have b2 : -2147483648 ≤ lines.over.val ∧ lines.over.val ≤ 2147483647 := by scalar_tac
  have add := i64_sat_add (core.convert.num.FromI64I32.from lines.x)
    (core.convert.num.FromI64I32.from lines.over) (by omega) (by omega)
  have z : (0#i64).val = 0 := by simp
  have k1 : (65536#i64).val = 65536 := by simp
  have k2 : (16384#i64).val = 16384 := by simp
  have k3 : (16777216#i64).val = 16777216 := by simp
  have k4 : (1073741824#i64).val = 1073741824 := by simp
  have k5 : (1024#i64).val = 1024 := by simp
  have two : (2#i64).val = 2 := by simp
  unfold fit.fit_lines
  simp only [lift, Std.bind_ok]
  -- The two conditions as booleans.
  apply WP.spec_bind (Pₘ := fun b => b = true ↔
    0 < lines.x.val ∧ 0 ≤ lines.over.val ∧ lines.x.val + lines.over.val < lines.cap.val ∧
    lines.cap.val ≤ 65536)
  · split
    · have p : 0 < lines.x.val := by scalar_tac
      split
      · have q : 0 ≤ lines.over.val := by scalar_tac
        split
        · rename_i h
          have r : (core.num.I64.saturating_add (core.convert.num.FromI64I32.from lines.x)
              (core.convert.num.FromI64I32.from lines.over)).val < lines.cap.val := by
            scalar_tac
          simp only [WP.spec_ok, decide_eq_true_iff]
          constructor
          · intro c
            have : lines.cap.val ≤ 65536 := by scalar_tac
            omega
          · intro c
            have : (core.convert.num.FromI64I32.from lines.cap).val ≤ (65536#i64).val := by omega
            scalar_tac
        · rename_i h
          have r : lines.cap.val ≤ (core.num.I64.saturating_add
              (core.convert.num.FromI64I32.from lines.x)
              (core.convert.num.FromI64I32.from lines.over)).val := by scalar_tac
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          omega
      · have q : lines.over.val < 0 := by scalar_tac
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        omega
    · have p : lines.x.val ≤ 0 := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      omega
  intro lines_stand hl
  apply WP.spec_bind (Pₘ := fun b => b = true ↔
    0 < upem.val ∧ upem.val ≤ 16384 ∧ 0 < size.val ∧ size.val ≤ 16777216)
  · split
    · have p : 0 < upem.val := by scalar_tac
      split
      · have q : upem.val ≤ 16384 := by scalar_tac
        split
        · have r : 0 < size.val := by scalar_tac
          simp only [WP.spec_ok, decide_eq_true_iff]
          constructor
          · intro c
            have : size.val ≤ 16777216 := by scalar_tac
            omega
          · intro c
            have : (core.convert.num.FromI64I32.from size).val ≤ (16777216#i64).val := by omega
            scalar_tac
        · have r : size.val ≤ 0 := by scalar_tac
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          omega
      · have q : 16384 < upem.val := by scalar_tac
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        omega
    · have p : upem.val ≤ 0 := by scalar_tac
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      omega
  intro sizes_stand hs
  have refused : ¬ Admits lines size upem →
      (ok none : Result (Option fit.Fit)) ⦃ o =>
        (∀ on, o = some on →
          Made on ∧ Admits lines size upem ∧
          on.x.val = lines.x.val ∧ on.cap.val = lines.cap.val ∧ on.size.val = size.val ∧
          on.upem.val = upem.val ∧
          on.band.val = (if level = true ∧ lines.over.val * size.val / upem.val * 2 < 1024
            then lines.over.val else 0) ∧
          on.x_to.val = max (near (lines.x.val * size.val / upem.val)) 1024 ∧
          on.cap_to.val = max (near (lines.cap.val * size.val / upem.val)) (on.x_to.val + 1024)) ∧
        (o = none ↔ ¬ Admits lines size upem) ⦄ := by
    intro no
    simp only [WP.spec_ok]
    exact ⟨fun _ h => by simp at h, by simp [no]⟩
  split
  case isFalse h =>
    exact refused (fun a => h (hl.2 ⟨a.1, a.2.1, a.2.2.1, a.2.2.2.1⟩))
  case isTrue h =>
    obtain ⟨xp, o0, xo, ct⟩ := hl.1 h
    split
    case isFalse h' =>
      exact refused (fun a => h' (hs.2 ⟨a.2.2.2.2.1, a.2.2.2.2.2.1, a.2.2.2.2.2.2.1,
        a.2.2.2.2.2.2.2.1⟩))
    case isTrue h' =>
      obtain ⟨u0, u1, s0, s1⟩ := hs.1 h'
      have pc := product_bound (a := lines.cap.val) (b := size.val) (A := 65536) (B := 16777216)
        (by omega) ct (by omega) s1 (by omega)
      have px := product_bound (a := lines.x.val) (b := size.val) (A := 65536) (B := 16777216)
        (by omega) (by omega) (by omega) s1 (by omega)
      have po := product_bound (a := lines.over.val) (b := size.val) (A := 65536) (B := 16777216)
        (by omega) (by omega) (by omega) s1 (by omega)
      have xc : lines.x.val * size.val / upem.val ≤ lines.cap.val * size.val / upem.val :=
        Int.ediv_le_ediv u0 (Int.mul_le_mul_of_nonneg_right (by omega) (by omega))
      have x0 : 0 ≤ lines.x.val * size.val / upem.val :=
        Int.ediv_nonneg (Int.mul_nonneg (by omega) (by omega)) (by omega)
      apply WP.spec_bind (times_spec _ _ (by rw [vc, vs]; omega) (by rw [vc, vs]; omega))
      intro i hi
      rw [vc, vs] at hi
      apply WP.spec_bind (floor_div_spec i _ (by rw [vu]; omega))
      intro cap_high hc
      rw [hi, vu] at hc
      split
      case isTrue big =>
        have : 1073741824 < cap_high.val := by scalar_tac
        exact refused (fun a => by
          have := a.2.2.2.2.2.2.2.2
          omega)
      case isFalse fits =>
        have capf : cap_high.val ≤ 1073741824 := by scalar_tac
        have admitted : Admits lines size upem :=
          ⟨xp, o0, xo, ct, u0, u1, s0, s1, by omega⟩
        apply WP.spec_bind (times_spec _ _ (by rw [vx, vs]; omega) (by rw [vx, vs]; omega))
        intro i1 h1
        rw [vx, vs] at h1
        apply WP.spec_bind (floor_div_spec i1 _ (by rw [vu]; omega))
        intro i2 h2
        rw [h1, vu] at h2
        apply WP.spec_bind (nearest_pixel_spec i2 (by omega) (by omega))
        intro x_near hn
        rw [h2] at hn
        apply WP.spec_bind (higher_spec x_near 1024#i64)
        intro x_to hx
        rw [k5, hn] at hx
        apply WP.spec_bind (nearest_pixel_spec cap_high (by omega) capf)
        intro i3 h3
        rw [hc] at h3
        have xt : 1024 ≤ x_to.val ∧ x_to.val ≤ 1073742336 ∧ x_to.val % 1024 = 0 := by
          rw [hx]; unfold near; omega
        have add4 := i64_sat_add x_to 1024#i64 (by rw [k5]; omega) (by rw [k5]; omega)
        rw [k5] at add4
        apply WP.spec_bind (higher_spec i3 _)
        intro cap_to hct
        rw [add4, h3] at hct
        have cc : x_to.val + 1024 ≤ cap_to.val ∧ cap_to.val ≤ 1073745408 ∧
            cap_to.val % 1024 = 0 := by
          rw [hct]; unfold near; omega
        apply WP.spec_bind (times_spec _ _ (by rw [vo, vs]; omega) (by rw [vo, vs]; omega))
        intro i5 h5
        rw [vo, vs] at h5
        apply WP.spec_bind (floor_div_spec i5 _ (by rw [vu]; omega))
        intro i6 h6
        rw [h5, vu] at h6
        have o_low : 0 ≤ lines.over.val * size.val / upem.val :=
          Int.ediv_nonneg (Int.mul_nonneg o0 (by omega)) (by omega)
        have o_high : lines.over.val * size.val / upem.val ≤
            lines.cap.val * size.val / upem.val :=
          Int.ediv_le_ediv u0 (Int.mul_le_mul_of_nonneg_right (by omega) (by omega))
        apply WP.spec_bind (times_spec i6 2#i64 (by rw [two]; omega) (by rw [two]; omega))
        intro i7 h7
        rw [two, h6] at h7
        -- Either band gives a fit that is made.
        have built : ∀ band : I64, 0 ≤ band.val → band.val ≤ lines.over.val →
            band.val * size.val < 512 * upem.val →
            band.val = (if level = true ∧ lines.over.val * size.val / upem.val * 2 < 1024
              then lines.over.val else 0) →
            (ok (some { x := core.convert.num.FromI64I32.from lines.x,
                        cap := core.convert.num.FromI64I32.from lines.cap,
                        band := band, size := core.convert.num.FromI64I32.from size,
                        upem := core.convert.num.FromI64I32.from upem,
                        x_to := x_to, cap_to := cap_to }) : Result (Option fit.Fit)) ⦃ o =>
              (∀ on, o = some on →
                Made on ∧ Admits lines size upem ∧
                on.x.val = lines.x.val ∧ on.cap.val = lines.cap.val ∧ on.size.val = size.val ∧
                on.upem.val = upem.val ∧
                on.band.val = (if level = true ∧ lines.over.val * size.val / upem.val * 2 < 1024
                  then lines.over.val else 0) ∧
                on.x_to.val = max (near (lines.x.val * size.val / upem.val)) 1024 ∧
                on.cap_to.val = max (near (lines.cap.val * size.val / upem.val))
                  (on.x_to.val + 1024)) ∧
              (o = none ↔ ¬ Admits lines size upem) ⦄ := by
          intro band n0 n1 small which
          simp only [WP.spec_ok]
          refine ⟨fun on e => ?_, by simp [admitted]⟩
          obtain rfl := Option.some.inj e
          refine ⟨⟨?_, n0, ?_, ?_, ?_, ?_, ?_, ?_, xt.1, cc.1, cc.2.1, xt.2.2, cc.2.2, ?_⟩,
            admitted, vx, vc, vs, vu, which, hx, hct⟩
          all_goals simp only [vx, vc, vs, vu]
          all_goals omega
        have none_band : (0#i64).val * size.val < 512 * upem.val := by
          rw [z, Int.zero_mul]; omega
        split
        case isTrue lv =>
          split
          case isTrue small =>
            have s2 : lines.over.val * size.val / upem.val * 2 < 1024 := by
              have : i7.val < (1024#i64).val := by scalar_tac
              omega
            refine built _ (by omega) (by omega) ?_
              (by rw [if_pos ⟨lv, s2⟩, vo])
            have e := Int.ediv_mul_add_emod (lines.over.val * size.val) upem.val
            have r := Int.emod_lt_of_pos (lines.over.val * size.val) u0
            have q : lines.over.val * size.val / upem.val ≤ 511 := by omega
            have := Int.mul_le_mul_of_nonneg_right q (Int.le_of_lt u0)
            rw [vo]
            omega
          case isFalse large =>
            have s2 : ¬ lines.over.val * size.val / upem.val * 2 < 1024 := by
              have : (1024#i64).val ≤ i7.val := by scalar_tac
              omega
            exact built 0#i64 (by omega) (by omega) none_band
              (by rw [if_neg (fun a => s2 a.2), z])
        case isFalse lv =>
          exact built 0#i64 (by omega) (by omega) none_band
            (by rw [if_neg (fun a => lv a.1), z])

/-- Both return for every input: `fit_lines` whatever it is given, and `fit` on every height
with anything `fit_lines` made. -/
theorem fit_total (lines : fit.Lines) (size upem : I32) (level : Bool) :
    fit.fit_lines lines size upem level ⦃ o => ∀ on, o = some on →
      Made on ∧ ∀ (height : I32) (takes : fit.Takes),
        (∃ r, fit.fit height on takes = ok r) ∧ (∃ r, fit.fit_top height on = ok r) ∧
        (∃ r, fit.fit_bottom height on = ok r) ⦄ := by
  refine WP.spec_mono (fit_lines_spec lines size upem level) (fun o h on e => ?_)
  have m := (h.1 on e).1
  refine ⟨m, fun height takes => ⟨?_, ?_, ?_⟩⟩
  · obtain ⟨r, er, _⟩ := returns (fit_spec height on takes m); exact ⟨r, er⟩
  · obtain ⟨r, er, _⟩ := returns (fit_top_spec height on m); exact ⟨r, er⟩
  · obtain ⟨r, er, _⟩ := returns (fit_bottom_spec height on m); exact ⟨r, er⟩

/-- `fit` never reverses two heights, for any letter. -/
theorem fit_monotone (on : fit.Fit) (takes : fit.Takes) (m : Made on) (a b x y : I32)
    (h : a.val ≤ b.val) (ha : fit.fit a on takes = ok x) (hb : fit.fit b on takes = ok y) :
    x.val ≤ y.val := by
  obtain ⟨x', ex, px⟩ := returns (fit_spec a on takes m)
  obtain ⟨y', ey, py⟩ := returns (fit_spec b on takes m)
  obtain rfl : x' = x := by simpa using ex.symm.trans ha
  obtain rfl : y' = y := by simpa using ey.symm.trans hb
  rw [px, py]
  exact fitted_mono m takes h

theorem fit_top_monotone (on : fit.Fit) (m : Made on) (a b x y : I32) (h : a.val ≤ b.val)
    (ha : fit.fit_top a on = ok x) (hb : fit.fit_top b on = ok y) : x.val ≤ y.val := by
  obtain ⟨x', ex, px⟩ := returns (fit_top_spec a on m)
  obtain ⟨y', ey, py⟩ := returns (fit_top_spec b on m)
  obtain rfl : x' = x := by simpa using ex.symm.trans ha
  obtain rfl : y' = y := by simpa using ey.symm.trans hb
  rw [px, py]
  have f := fun t => fitted_mono m t h
  have := f ⟨false, false⟩
  have := f ⟨true, false⟩
  have := f ⟨false, true⟩
  have := f ⟨true, true⟩
  unfold topV
  omega

theorem fit_bottom_monotone (on : fit.Fit) (m : Made on) (a b x y : I32) (h : a.val ≤ b.val)
    (ha : fit.fit_bottom a on = ok x) (hb : fit.fit_bottom b on = ok y) : x.val ≤ y.val := by
  obtain ⟨x', ex, px⟩ := returns (fit_bottom_spec a on m)
  obtain ⟨y', ey, py⟩ := returns (fit_bottom_spec b on m)
  obtain rfl : x' = x := by simpa using ex.symm.trans ha
  obtain rfl : y' = y := by simpa using ey.symm.trans hb
  rw [px, py]
  have f := fun t => fitted_mono m t h
  have := f ⟨false, false⟩
  have := f ⟨true, false⟩
  have := f ⟨false, true⟩
  have := f ⟨true, true⟩
  unfold bottomV
  omega

/-- Every letter's fit of a height lies between `fit_bottom` and `fit_top` of it. -/
theorem fit_bounds (on : fit.Fit) (takes : fit.Takes) (m : Made on) (h : I32) :
    fit.fit h on takes ⦃ r =>
      ∃ low high, fit.fit_bottom h on = ok low ∧ fit.fit_top h on = ok high ∧
        low.val ≤ r.val ∧ r.val ≤ high.val ⦄ := by
  refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
  obtain ⟨low, el, pl⟩ := returns (fit_bottom_spec h on m)
  obtain ⟨high, eh, ph⟩ := returns (fit_top_spec h on m)
  have := bottom_le_fitted on takes h.val
  unfold fitted at this
  exact ⟨low, high, el, eh, by omega, by omega⟩

/-- **The ink is inside what was checked.** A point of any letter whose height lies between `lo`
and `hi` is drawn between `fit_bottom lo` and `fit_top hi`. -/
theorem fit_covers (on : fit.Fit) (takes : fit.Takes) (m : Made on) (lo h hi : I32)
    (above : lo.val ≤ h.val) (below : h.val ≤ hi.val) :
    fit.fit h on takes ⦃ r =>
      ∃ low high, fit.fit_bottom lo on = ok low ∧ fit.fit_top hi on = ok high ∧
        low.val ≤ r.val ∧ r.val ≤ high.val ⦄ := by
  refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
  obtain ⟨low, el, pl⟩ := returns (fit_bottom_spec lo on m)
  obtain ⟨high, eh, ph⟩ := returns (fit_top_spec hi on m)
  refine ⟨low, high, el, eh, ?_, ?_⟩
  · have := (bottom_le_fitted on takes lo.val).1
    have := fitted_mono m takes above
    unfold fitted at *
    omega
  · have := (bottom_le_fitted on takes hi.val).2
    have := fitted_mono m takes below
    unfold fitted at *
    omega

theorem value_at_x {on : fit.Fit} (m : Made on) (c : Bool) {h : Int} (above : on.x.val ≤ h)
    (below : h ≤ on.x.val + on.band.val) : value on ⟨true, c⟩ h = on.x_to.val := by
  have xp := m.x_pos
  cases c <;> simp only [value, if_true, Bool.false_eq_true, if_false]
  · simp only [oneV, pastV]
    rw [if_neg (by omega), if_neg (by omega), if_pos below]
  · simp only [bothV]
    rw [if_neg (by omega), if_neg (by omega), if_pos below]

theorem value_at_cap {on : fit.Fit} (m : Made on) (x : Bool) {h : Int} (above : on.cap.val ≤ h)
    (below : h ≤ on.cap.val + on.band.val) : value on ⟨x, true⟩ h = on.cap_to.val := by
  have xp := m.x_pos
  have ln := m.lines
  have bn := m.band_nonneg
  cases x <;> simp only [value, if_true, Bool.false_eq_true, if_false]
  · simp only [oneV, pastV]
    rw [if_neg (by omega), if_neg (by omega), if_pos below]
  · simp only [bothV, pastV]
    rw [if_neg (by omega), if_neg (by omega), if_neg (by omega), if_neg (by omega), if_pos below]

theorem value_at_base {on : fit.Fit} (takes : fit.Takes) (some : takes.x = true ∨ takes.cap = true)
    {h : Int} (above : -on.band.val ≤ h) (below : h ≤ 0) : value on takes h = 0 := by
  obtain ⟨x, c⟩ := takes
  cases x <;> cases c <;> simp [value, oneV, bothV, underV, above, below] at some ⊢

/-- The baseline does not move; a line a letter takes goes to a whole pixel; the capitals' line
stays at least a pixel above the lowercase, which stays at least one above the baseline. -/
theorem fit_on_grid (on : fit.Fit) (takes : fit.Takes) (m : Made on) :
    on.x_to.val % 1024 = 0 ∧ on.cap_to.val % 1024 = 0 ∧
    0 < on.x_to.val ∧ on.x_to.val < on.cap_to.val ∧
    (∀ h : I32, h.val = 0 → fit.fit h on takes ⦃ r => r.val = 0 ⦄) ∧
    (takes.x = true → ∀ h : I32, h.val = on.x.val →
      fit.fit h on takes ⦃ r => r.val = on.x_to.val ⦄) ∧
    (takes.cap = true → ∀ h : I32, h.val = on.cap.val →
      fit.fit h on takes ⦃ r => r.val = on.cap_to.val ⦄) := by
  have xl := m.x_to_low
  have ap := m.apart
  have capt := m.cap_to_top
  have bn := m.band_nonneg
  refine ⟨m.x_whole, m.cap_whole, by omega, by omega, fun h e => ?_, fun t h e => ?_,
    fun t h e => ?_⟩
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    have zero : value on takes 0 = 0 := by
      obtain ⟨x, c⟩ := takes
      cases x <;> cases c <;> simp [value, oneV, bothV, underV, sc_zero, bn]
    rw [hr, e, zero, clamp_id (by omega) (by omega)]
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    obtain ⟨x, c⟩ := takes
    obtain rfl : x = true := t
    rw [hr, e, value_at_x m c (Int.le_refl _) (by omega), clamp_id (by omega) (by omega)]
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    obtain ⟨x, c⟩ := takes
    obtain rfl : c = true := t
    rw [hr, e, value_at_cap m x (Int.le_refl _) (by omega), clamp_id (by omega) (by omega)]

/-- An overshoot within the band lands on its line: on the lowercase's, on the capitals', and on
the baseline for a letter that takes either. -/
theorem fit_level (on : fit.Fit) (takes : fit.Takes) (m : Made on) (h : I32) :
    (takes.x = true → on.x.val ≤ h.val → h.val ≤ on.x.val + on.band.val →
      fit.fit h on takes ⦃ r => r.val = on.x_to.val ⦄) ∧
    (takes.cap = true → on.cap.val ≤ h.val → h.val ≤ on.cap.val + on.band.val →
      fit.fit h on takes ⦃ r => r.val = on.cap_to.val ⦄) ∧
    (takes.x = true ∨ takes.cap = true → -on.band.val ≤ h.val → h.val ≤ 0 →
      fit.fit h on takes ⦃ r => r.val = 0 ⦄) := by
  have xl := m.x_to_low
  have ap := m.apart
  have capt := m.cap_to_top
  refine ⟨fun t a b => ?_, fun t a b => ?_, fun t a b => ?_⟩
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    obtain ⟨x, c⟩ := takes
    obtain rfl : x = true := t
    rw [hr, value_at_x m c a b, clamp_id (by omega) (by omega)]
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    obtain ⟨x, c⟩ := takes
    obtain rfl : c = true := t
    rw [hr, value_at_cap m x a b, clamp_id (by omega) (by omega)]
  · refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
    rw [hr, value_at_base takes t a b, clamp_id (by omega) (by omega)]

/-! ### How far a height moves -/

/-- `v` sub-units is within the bound of the height `h`: at most half a pixel above where the
size alone puts it, and less than half a pixel, the levelled overshoot and a sub-unit below. -/
def Near (on : fit.Fit) (h v : Int) : Prop :=
  v * on.upem.val - h * on.size.val ≤ 512 * on.upem.val ∧
  -(513 * on.upem.val + on.band.val * on.size.val) < v * on.upem.val - h * on.size.val

/-- The same where a line or the baseline lands, a sub-unit tighter below: what two such ends
leave room for the division between them to drop. -/
def Node (on : fit.Fit) (h v : Int) : Prop :=
  v * on.upem.val - h * on.size.val ≤ 512 * on.upem.val ∧
  -(512 * on.upem.val + on.band.val * on.size.val) < v * on.upem.val - h * on.size.val

theorem Node.near {on : fit.Fit} (m : Made on) {h v : Int} (n : Node on h v) : Near on h v := by
  have u := m.upem_pos
  unfold Node at n
  unfold Near
  omega

theorem near_scaled {on : fit.Fit} (m : Made on) (h : Int) : Near on h (sc on h) := by
  have f := sc_floor m h
  have u := m.upem_pos
  have bs := Int.mul_nonneg m.band_nonneg (Int.le_of_lt m.size_pos)
  unfold Near
  omega

/-- A line on the pixel nearest to it is within half a pixel of where the size alone puts it. -/
theorem near_line {on : fit.Fit} (m : Made on) {line to' : Int} (e : to' = near (sc on line)) :
    to' * on.upem.val - line * on.size.val ≤ 512 * on.upem.val ∧
    -(512 * on.upem.val) < to' * on.upem.val - line * on.size.val := by
  have f := sc_floor m line
  have u := m.upem_pos
  have low : sc on line - 511 ≤ to' := by rw [e]; unfold near; omega
  have high : to' ≤ sc on line + 512 := by rw [e]; unfold near; omega
  have a := Int.mul_le_mul_of_nonneg_right low (Int.le_of_lt u)
  have b := Int.mul_le_mul_of_nonneg_right high (Int.le_of_lt u)
  rw [Int.sub_mul] at a
  rw [Int.add_mul] at b
  omega

theorem near_lerp {on : fit.Fit} (m : Made on) {low high lt ht h : Int} (wide : low < high)
    (above : low ≤ h) (below : h ≤ high) (first : Node on low lt)
    (second : Node on high ht) : Near on h (lerp low high lt ht h) := by
  have d : 0 < high - low := by omega
  have u := m.upem_pos
  have split := Int.ediv_mul_add_emod ((h - low) * (ht - lt)) (high - low)
  have r0 := Int.emod_nonneg ((h - low) * (ht - lt)) (Int.ne_of_gt d)
  have r1 := Int.emod_lt_of_pos ((h - low) * (ht - lt)) d
  unfold lerp
  generalize (h - low) * (ht - lt) / (high - low) = q at split
  generalize (h - low) * (ht - lt) % (high - low) = r at split r0 r1
  obtain ⟨a1, a2⟩ := first
  obtain ⟨b1, b2⟩ := second
  -- `d` times the error is the two errors weighted, less what the division drops.
  have key : ((lt + q) * on.upem.val - h * on.size.val) * (high - low) =
      (lt * on.upem.val - low * on.size.val) * (high - h) +
      (ht * on.upem.val - high * on.size.val) * (h - low) - r * on.upem.val := by
    have : r = (h - low) * (ht - lt) - q * (high - low) := by omega
    rw [this]; ring
  have drop0 : 0 ≤ r * on.upem.val := Int.mul_nonneg r0 (Int.le_of_lt u)
  have drop1 : r * on.upem.val < on.upem.val * (high - low) := by
    rw [Int.mul_comm on.upem.val]
    exact Int.mul_lt_mul_of_pos_right r1 u
  have w1 : 0 ≤ high - h := by omega
  have w2 : 0 ≤ h - low := by omega
  have up1 := Int.mul_le_mul_of_nonneg_right a1 w1
  have up2 := Int.mul_le_mul_of_nonneg_right b1 w2
  have down1 := Int.mul_le_mul_of_nonneg_right
    (show -(512 * on.upem.val + on.band.val * on.size.val) ≤
      lt * on.upem.val - low * on.size.val by omega) w1
  have down2 := Int.mul_le_mul_of_nonneg_right
    (show -(512 * on.upem.val + on.band.val * on.size.val) ≤
      ht * on.upem.val - high * on.size.val by omega) w2
  constructor
  · apply Int.le_of_mul_le_mul_right _ d
    rw [key]
    have : 512 * on.upem.val * (high - h) + 512 * on.upem.val * (h - low) =
        512 * on.upem.val * (high - low) := by ring
    omega
  · apply Int.lt_of_mul_lt_mul_right _ (Int.le_of_lt d)
    rw [key]
    have : -(512 * on.upem.val + on.band.val * on.size.val) * (high - h) +
        -(512 * on.upem.val + on.band.val * on.size.val) * (h - low) =
        -(513 * on.upem.val + on.band.val * on.size.val) * (high - low) +
        on.upem.val * (high - low) := by ring
    omega

theorem near_past {on : fit.Fit} (m : Made on) {line to' h : Int} (e : to' = near (sc on line))
    (above : line ≤ h) : Near on h (pastV on line to' h) := by
  have l := near_line m e
  have u := m.upem_pos
  have bs := Int.mul_nonneg m.band_nonneg (Int.le_of_lt m.size_pos)
  unfold pastV Near
  split
  · rename_i inside
    have a := Int.mul_le_mul_of_nonneg_right above (Int.le_of_lt m.size_pos)
    have b := Int.mul_le_mul_of_nonneg_right inside (Int.le_of_lt m.size_pos)
    rw [Int.add_mul] at b
    omega
  · have f := sc_floor m (h - line)
    rw [Int.sub_mul] at f
    rw [Int.add_mul]
    omega

theorem near_under {on : fit.Fit} (m : Made on) {h : Int} (top : h ≤ 0) :
    Near on h (underV on h) := by
  unfold underV
  split
  · rename_i inside
    have u := m.upem_pos
    have small := m.band_small
    have bs := Int.mul_nonneg m.band_nonneg (Int.le_of_lt m.size_pos)
    have a := Int.mul_le_mul_of_nonneg_right inside (Int.le_of_lt m.size_pos)
    have b := Int.mul_le_mul_of_nonneg_right top (Int.le_of_lt m.size_pos)
    rw [Int.neg_mul] at a
    rw [Int.zero_mul] at b
    unfold Near
    rw [Int.zero_mul]
    omega
  · exact near_scaled m h

theorem near_base {on : fit.Fit} (m : Made on) : Node on 0 0 := by
  have u := m.upem_pos
  have bs := Int.mul_nonneg m.band_nonneg (Int.le_of_lt m.size_pos)
  unfold Node
  simp only [Int.zero_mul]
  omega

/-- Where neither floor of a pixel applies, no height moves by more than half a pixel, plus the
levelled overshoot, which is itself under half a pixel, plus a sub-unit; and nothing below the
band moves at all. -/
theorem value_near {on : fit.Fit} (m : Made on) (takes : fit.Takes) (h : Int)
    (x_near : on.x_to.val = near (sc on on.x.val))
    (cap_near : on.cap_to.val = near (sc on on.cap.val)) :
    Near on h (value on takes h) := by
  have xp := m.x_pos
  have bn := m.band_nonneg
  have ln := m.lines
  have lx := near_line m x_near
  have lc := near_line m cap_near
  have u := m.upem_pos
  have bs := Int.mul_nonneg bn (Int.le_of_lt m.size_pos)
  have nx : Node on on.x.val on.x_to.val := by unfold Node; omega
  have nc : Node on on.cap.val on.cap_to.val := by unfold Node; omega
  have nb : Node on (on.x.val + on.band.val) on.x_to.val := by
    unfold Node; rw [Int.add_mul]; omega
  have one : ∀ line to' : Int, 0 < line → to' = near (sc on line) → Node on line to' →
      Near on h (oneV on line to' h) := by
    intro line to' pos e n
    unfold oneV
    split
    · exact near_under m (by assumption)
    · split
      · exact near_lerp m pos (by omega) (by omega) (near_base m) n
      · exact near_past m e (by omega)
  unfold value
  split
  · split
    · unfold bothV
      split
      · exact near_under m (by assumption)
      · split
        · exact near_lerp m xp (by omega) (by omega) (near_base m) nx
        · split
          · have a := Int.mul_le_mul_of_nonneg_right (show on.x.val ≤ h by omega)
              (Int.le_of_lt m.size_pos)
            have b := Int.mul_le_mul_of_nonneg_right
              (show h ≤ on.x.val + on.band.val by omega) (Int.le_of_lt m.size_pos)
            rw [Int.add_mul] at b
            unfold Near; omega
          · split
            · exact near_lerp m ln (by omega) (by omega) nb nc
            · exact near_past m cap_near (by omega)
    · exact one _ _ xp x_near nx
  · split
    · exact one _ _ (by omega) cap_near nc
    · exact near_scaled m h

/-- `fit_near`: the same of what `fit` returns, where the value fits an `i32`; and below the band
`fit` is the size alone. -/
theorem fit_near (on : fit.Fit) (takes : fit.Takes) (m : Made on) (h : I32)
    (x_near : on.x_to.val = near (sc on on.x.val))
    (cap_near : on.cap_to.val = near (sc on on.cap.val))
    (low : -2147483648 ≤ value on takes h.val) (high : value on takes h.val ≤ 2147483647) :
    fit.fit h on takes ⦃ r =>
      Near on h.val r.val ∧ on.band.val * on.size.val < 512 * on.upem.val ∧
      (h.val < -on.band.val → r.val = sc on h.val) ⦄ := by
  refine WP.spec_mono (fit_spec h on takes m) (fun r hr => ?_)
  rw [clamp_id low high] at hr
  refine ⟨hr ▸ value_near m takes h.val x_near cap_near, m.band_small, fun below => ?_⟩
  have xp := m.x_pos
  have bn := m.band_nonneg
  have le : h.val ≤ 0 := by omega
  have out : ¬ -on.band.val ≤ h.val := by omega
  rw [hr]
  obtain ⟨x, c⟩ := takes
  cases x <;> cases c <;> simp [value, oneV, bothV, underV, le, out]

end Tympan.Kernel
