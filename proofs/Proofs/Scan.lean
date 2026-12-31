import Aeneas
import Extracted.TympanKernel
import Proofs.Std

/-!
# Loops that append findings

Every rule of the checker is a loop that appends findings to a vector. `Appends` is what such a
function does: it keeps what was there, adds at most `k` findings, and among them reports
everything `need` asks for. `scan_spec` proves it for a loop from the property of one turn.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- What a finding is about: its rule and its items. -/
abbrev Subject := scene.Rule × Nat × Option Nat

/-- What a finding is about, without its amounts. -/
def subjectOf (f : scene.Finding) : Subject := (f.rule, f.a.val, f.b.map (·.val))

def NoAmount (f : scene.Finding) : Prop := f.dx.val = 0 ∧ f.dy.val = 0

/-- Some finding of the list is about `v`. -/
def Reports (ys : List scene.Finding) (v : Subject) : Prop :=
  ∃ f ∈ ys, f.rule = v.1 ∧ f.a.val = v.2.1 ∧ f.b.map (·.val) = v.2.2

theorem Reports.mono {ys zs : List scene.Finding} {v : Subject} (h : Reports ys v)
    (hs : ∀ f ∈ ys, f ∈ zs) : Reports zs v := by
  obtain ⟨f, hf, h⟩ := h
  exact ⟨f, hs f hf, h⟩

def Appends (out r : List scene.Finding) (k : Nat) (need : Subject → Prop) : Prop :=
  ∃ ys, r = out ++ ys ∧ ys.length ≤ k ∧ ∀ v, need v → Reports ys v

theorem Appends.refl {out : List scene.Finding} {k : Nat} {need : Subject → Prop}
    (h : ∀ v, ¬need v) : Appends out out k need :=
  ⟨[], by simp, by simp, fun v hv => absurd hv (h v)⟩

theorem Appends.length_le {out r : List scene.Finding} {k : Nat} {need : Subject → Prop}
    (h : Appends out r k need) : r.length ≤ out.length + k := by
  obtain ⟨ys, rfl, hy, _⟩ := h
  simp; omega

theorem Appends.weaken {out r : List scene.Finding} {k k' : Nat} {need need' : Subject → Prop}
    (h : Appends out r k need) (hk : k ≤ k') (hn : ∀ v, need' v → need v) :
    Appends out r k' need' := by
  obtain ⟨ys, rfl, hy, hr⟩ := h
  exact ⟨ys, rfl, by omega, fun v hv => hr v (hn v hv)⟩

theorem Appends.trans {a b c : List scene.Finding} {k k' : Nat} {need need' : Subject → Prop}
    (h : Appends a b k need) (h' : Appends b c k' need') :
    Appends a c (k + k') (fun v => need v ∨ need' v) := by
  obtain ⟨ys, rfl, hy, hr⟩ := h
  obtain ⟨zs, rfl, hz, hr'⟩ := h'
  refine ⟨ys ++ zs, by simp, by simp; omega, fun v hv => ?_⟩
  rcases hv with hv | hv
  · exact (hr v hv).mono (by simp +contextual)
  · exact (hr' v hv).mono (by simp +contextual)

/-- The end of a turn: what the turn appended, then the next index. -/
theorem turn_tail (part : Result (alloc.vec.Vec scene.Finding)) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) (n K : Nat) (need : Subject → Prop) (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => Appends o.val r.val K need ⦄) :
    (do
      let o' ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (o', i') : ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Appends o.val o'.val K need ⦄ := by
  apply WP.spec_bind h
  intro o' ho'
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hlt, this, ho'⟩

/-- A loop whose turn `i` appends at most `K` findings, among them those `need i` asks for,
appends at most `(n - k) * K`, among them everything asked for by a turn from `k` on. -/
theorem scan_spec
    (body : alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n K : Nat) (need : Nat → Subject → Prop)
    (hk : k.val ≤ n) (room : out.val.length + (n - k.val) * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), i.val ≤ n →
      (i.val < n → o.val.length + K ≤ Usize.max) →
      body o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Appends o.val o'.val K (need i.val) ⦄) :
    loop (fun (o, i) => body o i) (out, k)
      ⦃ r => Appends out.val r.val ((n - k.val) * K)
        (fun v => ∃ i, k.val ≤ i ∧ i < n ∧ need i v) ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize) => n - p.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
      k.val ≤ p.2.val ∧ p.2.val ≤ n ∧
        Appends out.val p.1.val ((p.2.val - k.val) * K)
          (fun v => ∃ i, k.val ≤ i ∧ i < p.2.val ∧ need i v))
  · rintro ⟨o, i⟩ ⟨h1, h2, h3⟩
    dsimp only at h1 h2 h3 ⊢
    have hroom : i.val < n → o.val.length + K ≤ Usize.max := by
      intro hi
      have hl := h3.length_le
      have : (i.val - k.val) * K + K ≤ (n - k.val) * K := by
        rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
      omega
    apply WP.spec_mono (turn o i h2 hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have : i.val = n := by omega
      rw [this] at h3
      exact h3
    | cont p =>
      obtain ⟨o', i'⟩ := p
      obtain ⟨hi, hi', happ⟩ := hr
      dsimp only
      refine ⟨⟨by omega, by omega, ?_⟩, by omega⟩
      refine (h3.trans happ).weaken ?_ ?_
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        simp [this, Nat.succ_mul]
      · rintro v ⟨j, hj1, hj2, hj⟩
        by_cases hji : j = i.val
        · subst hji; exact Or.inr hj
        · exact Or.inl ⟨j, hj1, by omega, hj⟩
  · refine ⟨le_rfl, hk, Appends.refl ?_⟩
    rintro v ⟨i, h1, h2, _⟩
    dsimp only at h2
    omega

/-- `turn_tail` for a loop that also carries a value. -/
theorem turn_tail_carry {C : Type} (c : C) (part : Result (C × alloc.vec.Vec scene.Finding))
    (o : alloc.vec.Vec scene.Finding) (i : Usize) (n K : Nat) (need : Subject → Prop)
    (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => r.1 = c ∧ Appends o.val r.2.val K need ⦄) :
    (do
      let (c', o') ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (c', o', i') :
        ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') =>
          c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Appends o.val o'.val K need ⦄ := by
  apply WP.spec_bind h
  rintro ⟨c', o'⟩ ⟨hc, ho'⟩
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hc, hlt, this, ho'⟩

/-- `scan_spec` for a loop that also carries a value it never changes.

A loop whose turn `i` appends at most `K` findings, among them those `need i` asks for,
appends at most `(n - k) * K`, among them everything asked for by a turn from `k` on. -/
theorem scan_carry_spec {C : Type} (c : C)
    (body : C → alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n K : Nat) (need : Nat → Subject → Prop)
    (hk : k.val ≤ n) (room : out.val.length + (n - k.val) * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), i.val ≤ n →
      (i.val < n → o.val.length + K ≤ Usize.max) →
      body c o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') => c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Appends o.val o'.val K (need i.val) ⦄) :
    loop (fun (c, o, i) => body c o i) (c, out, k)
      ⦃ r => Appends out.val r.val ((n - k.val) * K)
        (fun v => ∃ i, k.val ≤ i ∧ i < n ∧ need i v) ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => n - p.2.2.val)
    (inv := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => p.1 = c ∧
      k.val ≤ p.2.2.val ∧ p.2.2.val ≤ n ∧
        Appends out.val p.2.1.val ((p.2.2.val - k.val) * K)
          (fun v => ∃ i, k.val ≤ i ∧ i < p.2.2.val ∧ need i v))
  · rintro ⟨c1, o, i⟩ ⟨hc, h1, h2, h3⟩
    dsimp only at hc h1 h2 h3 ⊢
    subst c1
    have hroom : i.val < n → o.val.length + K ≤ Usize.max := by
      intro hi
      have hl := h3.length_le
      have : (i.val - k.val) * K + K ≤ (n - k.val) * K := by
        rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
      omega
    apply WP.spec_mono (turn o i h2 hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have : i.val = n := by omega
      rw [this] at h3
      exact h3
    | cont p =>
      obtain ⟨c', o', i'⟩ := p
      obtain ⟨hc', hi, hi', happ⟩ := hr
      dsimp only
      refine ⟨⟨hc', by omega, by omega, ?_⟩, by omega⟩
      refine (h3.trans happ).weaken ?_ ?_
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        simp [this, Nat.succ_mul]
      · rintro v ⟨j, hj1, hj2, hj⟩
        by_cases hji : j = i.val
        · subst hji; exact Or.inr hj
        · exact Or.inl ⟨j, hj1, by omega, hj⟩
  · refine ⟨rfl, le_rfl, hk, Appends.refl ?_⟩
    rintro v ⟨i, h1, h2, _⟩
    dsimp only at h2
    omega

end Tympan.Kernel
