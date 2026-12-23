import Aeneas
import Proofs.TautenAssumption

/-!
# The allocation bound (`ALLOC.object-size`)

One self-contained file, vendored like `Tauten.Total` and `Tauten.Machine`
(`cargo tauten init --proofs` writes it as `Proofs/TautenAlloc.lean`).
`cargo tauten check` credits a function whose `total` theorem has, as its
only hypotheses, instances of these two propositions over the function's own
input collections, as *subsumed under `ALLOC.object-size`*: counted apart
from an unconditional proof, and never called proved.

The assumption is a statement about Rust and its allocator, trusted and
listed in `proofs/TRUST.md`, never a Lean axiom: no allocated object, and so
no slice or `Vec` of a type whose size is at least 1, occupies more than
`isize::MAX` bytes. It is false for zero-sized element types, which is why
`elemBytes` must be positive.

`elemBytes` is a numeral that must be at most `size_of::<T>()` for the Rust
element type on every target the project builds for. tauten does not check
it: it is reviewed text. Keep a compiler-decided form next to the function:

    const _: () = assert!(core::mem::size_of::<Interval>() >= 16);

Edit nothing here: the CLI compares the file byte for byte with its own and
gives no credit to an edited copy.
-/

open Aeneas Aeneas.Std

namespace Tauten.Alloc

/-- A slice of elements that each occupy at least `elemBytes` bytes occupies
at most `isize::MAX` bytes. -/
@[tauten_assumption "ALLOC.object-size"]
def SliceFits {α : Type} (elemBytes : Nat) (s : Slice α) : Prop :=
  0 < elemBytes ∧ elemBytes * s.length ≤ Isize.max

/-- A vector of elements that each occupy at least `elemBytes` bytes occupies
at most `isize::MAX` bytes. -/
@[tauten_assumption "ALLOC.object-size"]
def VecFits {α : Type} (elemBytes : Nat) (v : alloc.vec.Vec α) : Prop :=
  0 < elemBytes ∧ elemBytes * v.length ≤ Isize.max

/-- `isize::MAX < usize::MAX` on every target. -/
theorem isize_max_lt_usize_max : Isize.max < Usize.max := by
  simp only [Isize.max, Usize.max, Isize.numBits, Usize.numBits,
    IScalarTy.numBits, UScalarTy.numBits]
  rcases System.Platform.numBits_eq with h | h <;> rw [h] <;> norm_num

/-- A slice that fits is shorter than `usize::MAX`: the room a `push` onto a
vector no longer than it needs. -/
theorem SliceFits.length_lt {α : Type} {elemBytes : Nat} {s : Slice α}
    (h : SliceFits elemBytes s) : s.length < Usize.max := by
  obtain ⟨hpos, h⟩ := h
  have hle : s.length ≤ elemBytes * s.length := Nat.le_mul_of_pos_left _ hpos
  have := isize_max_lt_usize_max
  omega

/-- A vector that fits is shorter than `usize::MAX`. -/
theorem VecFits.length_lt {α : Type} {elemBytes : Nat} {v : alloc.vec.Vec α}
    (h : VecFits elemBytes v) : v.length < Usize.max := by
  obtain ⟨hpos, h⟩ := h
  have hle : v.length ≤ elemBytes * v.length := Nat.le_mul_of_pos_left _ hpos
  have := isize_max_lt_usize_max
  omega

/-- Witness: the assumptions can hold (the empty slice and vector). -/
theorem satisfiable : ∃ (s : Slice Unit) (v : alloc.vec.Vec Unit),
    SliceFits 1 s ∧ VecFits 1 v := by
  refine ⟨Slice.from [] (by simp), alloc.vec.Vec.from [] (by simp), ?_, ?_⟩
  · simp [SliceFits, Slice.length]; scalar_tac
  · simp [VecFits, alloc.vec.Vec.length]; scalar_tac

end Tauten.Alloc
