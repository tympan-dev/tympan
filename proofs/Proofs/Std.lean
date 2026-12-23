import Aeneas

/-!
# What the loops of the kernel use from the Aeneas library

Step specifications for `slice.get`, `usize::saturating_add` and `usize::saturating_sub`.
-/

open Aeneas Aeneas.Std Result

namespace Tympan.Kernel

@[simp]
theorem vec_deref_val {α : Type} (v : alloc.vec.Vec α) : (alloc.vec.Vec.deref v).val = v.val := by
  simp [alloc.vec.Vec.deref]

@[step]
theorem slice_get_spec {α : Type} (s : Slice α) (i : Usize) :
    core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice α) s i
      ⦃ o => o = s.val[i.val]? ⦄ := by
  simp only [core.slice.Slice.get, core.slice.index.SliceIndexUsizeSlice,
    core.slice.index.Usize.get, WP.spec_ok]
  rfl

theorem slice_get_eq {α : Type} (s : Slice α) (i : Usize) :
    core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice α) s i = ok (s.val[i.val]?) := by
  simp only [core.slice.Slice.get, core.slice.index.SliceIndexUsizeSlice,
    core.slice.index.Usize.get]
  rfl

theorem sat_add_val (a b : Usize) :
    (core.num.Usize.saturating_add a b).val = min Usize.max (a.val + b.val) := by
  unfold core.num.Usize.saturating_add UScalar.saturating_add
  show (BitVec.ofNat _ (min (UScalar.max .Usize) (a.val + b.val))).toNat = _
  have h : UScalar.max .Usize = Usize.max := by scalar_tac
  rw [h, BitVec.toNat_ofNat]
  apply Nat.mod_eq_of_lt
  have : Usize.max < 2 ^ UScalarTy.Usize.numBits := by scalar_tac
  omega

@[step]
theorem sat_add_spec (a b : Usize) :
    lift (core.num.Usize.saturating_add a b) ⦃ c => c.val = min Usize.max (a.val + b.val) ⦄ := by
  simp only [lift, WP.spec_ok]
  exact sat_add_val a b

theorem sat_sub_val (a b : Usize) :
    (core.num.Usize.saturating_sub a b).val = a.val - b.val := by
  unfold core.num.Usize.saturating_sub UScalar.saturating_sub
  show (BitVec.ofNat _ (a.val - b.val)).toNat = _
  rw [BitVec.toNat_ofNat]
  apply Nat.mod_eq_of_lt
  have : a.val < 2 ^ UScalarTy.Usize.numBits := by scalar_tac
  omega

/-- A property of every entry below `i`, and of entry `i`, holds of every entry below `i + 1`. -/
theorem extend_below {α : Type} {P : Nat → α → Prop} {l : List α} {i : Nat}
    (h : ∀ k x, k < i → l[k]? = some x → P k x) (hi : ∀ x, l[i]? = some x → P i x) :
    ∀ k x, k < i + 1 → l[k]? = some x → P k x := by
  intro k x hk hx
  by_cases hki : k = i
  · subst hki; exact hi x hx
  · exact h k x (by omega) hx

/-- A property of every entry below a bound past the end holds of every entry. -/
theorem all_below {α : Type} {P : Nat → α → Prop} {l : List α} {i : Nat}
    (h : ∀ k x, k < i → l[k]? = some x → P k x) (hi : l.length ≤ i) :
    ∀ k x, l[k]? = some x → P k x := by
  intro k x hx
  have : k < l.length := by
    rcases List.getElem?_eq_some_iff.mp hx with ⟨hk, _⟩
    exact hk
  exact h k x (by omega) hx

end Tympan.Kernel
