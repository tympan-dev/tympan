import Extracted.TympanKernel

/-!
# The type size of a printed figure (T6)

`print_size_exact`: the kernel's answer is the inequality itself, in integers, for every input.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

theorem print_times_spec (a b : I128)
    (low : -170141183460469231731687303715884105728 ≤ a.val * b.val)
    (high : a.val * b.val ≤ 170141183460469231731687303715884105727) :
    print.times a b ⦃ p => p.val = a.val * b.val ⦄ := by
  unfold print.times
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

theorem i128_from_i32 (x : I32) : (core.convert.num.FromI128I32.from x).val = x.val := by
  show (x.bv.signExtend 128).toInt = x.bv.toInt
  exact BitVec.toInt_signExtend_of_le (by decide)

/-- The product of two numbers of the size of an `i32` is at most `2^62` in magnitude. -/
theorem product_i32 (a b : I32) :
    -4611686018427387904 ≤ a.val * b.val ∧ a.val * b.val ≤ 4611686018427387904 := by
  have ha : a.val.natAbs ≤ 2147483648 := by
    have : -2147483648 ≤ a.val ∧ a.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
    omega
  have hb : b.val.natAbs ≤ 2147483648 := by
    have : -2147483648 ≤ b.val ∧ b.val ≤ 2147483647 := ⟨by scalar_tac, by scalar_tac⟩
    omega
  have h := Nat.mul_le_mul ha hb
  rw [← Int.natAbs_mul] at h
  omega

/-- The declared type size is decided exactly: the answer is `true` when and only when
`em * width_mm * 720 >= min_pt * canvas * 254`. It returns for every input. -/
theorem print_size_exact (em width_mm min_pt canvas : I32) :
    print.print_size_holds em width_mm min_pt canvas ⦃ holds =>
      holds = true ↔ em.val * width_mm.val * 720 ≥ min_pt.val * canvas.val * 254 ⦄ := by
  unfold print.print_size_holds
  have h1 := product_i32 em width_mm
  have h2 := product_i32 min_pt canvas
  have k720 : (720#i128).val = 720 := by simp
  have k254 : (254#i128).val = 254 := by simp
  simp only [lift, Std.bind_ok]
  have e1 := i128_from_i32 em
  have e2 := i128_from_i32 width_mm
  have e3 := i128_from_i32 min_pt
  have e4 := i128_from_i32 canvas
  apply WP.spec_bind (print_times_spec _ _ (by rw [e1, e2]; omega) (by rw [e1, e2]; omega))
  intro i2 v2
  rw [e1, e2] at v2
  apply WP.spec_bind (print_times_spec _ _ (by rw [v2, k720]; omega) (by rw [v2, k720]; omega))
  intro have' vh
  rw [v2, k720] at vh
  apply WP.spec_bind (print_times_spec _ _ (by rw [e3, e4]; omega) (by rw [e3, e4]; omega))
  intro i5 v5
  rw [e3, e4] at v5
  apply WP.spec_bind (print_times_spec _ _ (by rw [v5, k254]; omega) (by rw [v5, k254]; omega))
  intro need vn
  rw [v5, k254] at vn
  simp only [WP.spec_ok, decide_eq_true_eq, ge_iff_le, IScalar.le_equiv, vh, vn]

end Tympan.Kernel
