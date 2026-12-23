import Proofs.Geom

/-!
# Arithmetic the kernel does in a wider type

`snap::times` and the saturating operations, for the rules that compute in `i64` (strokes,
snapping). Each is exact where the true result fits, or says how it is clamped.
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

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

theorem i32_sat_add (a b : I32) :
    (core.num.I32.saturating_add a b).val = clamp (a.val + b.val) := by
  unfold core.num.I32.saturating_add IScalar.saturating_add clamp
  show (BitVec.ofInt 32 (max (IScalar.min .I32) (min (IScalar.max .I32) (a.val + b.val)))).toInt = _
  have hmin : IScalar.min .I32 = -2147483648 := by scalar_tac
  have hmax : IScalar.max .I32 = 2147483647 := by scalar_tac
  rw [hmin, hmax, BitVec.toInt_ofInt]
  exact Int.bmod_eq_of_le (by omega) (by omega)

end Tympan.Kernel
