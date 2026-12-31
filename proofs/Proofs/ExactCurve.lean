import Proofs.ExactOnce

/-!
# What the rules about curves report is exact (T1c)

`check_curves_spec` already says that the pass reports each violation once and nothing else.
Here that is put in the terms the other rules use.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- What each finding of the pass claims. -/
def CurveClaim (s : scene.Scene) (f : scene.Finding) : Prop :=
  NoAmount f ∧ ViolatesCurve s (subjectOf f)

theorem Exactly.adds {s : scene.Scene} {m : Nat} {out r : List scene.Finding}
    (h : Exactly m (ViolatesCurve s) out r) : Adds (CurveClaim s) m out r := by
  obtain ⟨ys, rfl, l, k, _⟩ := h
  refine ⟨by simp; omega, fun f hf => ?_⟩
  exact (List.mem_append.mp hf).imp id (k f)

/-- The place of the rule of a violation about curves. -/
theorem curve_rank (s : scene.Scene) (f : scene.Finding) (h : ViolatesCurve s (subjectOf f)) :
    14 ≤ rank f.rule ∧ rank f.rule < 21 := by
  have at_rule : ∀ rule, (subjectOf f).1 = rule → 14 ≤ rank rule → rank rule < 21 →
      14 ≤ rank f.rule ∧ rank f.rule < 21 := by
    intro rule e l u
    have : f.rule = rule := e
    rw [this]; exact ⟨l, u⟩
  rcases h with ⟨_, _, _, _, _, _, _, e⟩ | ⟨_, _, _, _, _, _, _, e⟩ | ⟨_, _, _, _, _, _, _, e⟩ |
    ⟨_, _, _, _, _, _, _, _, e⟩ | ⟨_, _, _, _, _, _, _, _, _, _, _, _, _, e⟩ | ⟨_, _, _, _, e⟩ |
    ⟨_, _, _, _, _, _, e⟩
  all_goals exact at_rule _ (congrArg (·.1) e) (by simp [rank]) (by simp [rank])

theorem Exactly.keyed {s : scene.Scene} {m : Nat} {out r : List scene.Finding}
    (h : Exactly m (ViolatesCurve s) out r) :
    Keyed m (fun f => 14 ≤ rank f.rule ∧ rank f.rule < 21) out r := by
  obtain ⟨ys, e, l, k, n, _⟩ := h
  exact ⟨ys, e, l, n, fun f hf => curve_rank s f (k f hf).2⟩

/-- A claimed violation about curves that no exception names is faithful. -/
theorem faithful_of_curve (s : scene.Scene) (f : scene.Finding) (amount : NoAmount f)
    (h : ViolatesCurve s (subjectOf f)) (free : ¬Excused s f.rule f.a.val (f.b.map (·.val))) :
    Faithful s f ∧ f.rule ≠ .UnusedAllow := by
  have low := (curve_rank s f h).2
  have last : f.rule ≠ .UnusedAllow := by intro e; rw [e] at low; simp [rank] at low
  refine ⟨?_, last⟩
  unfold Faithful
  have rule : ∀ r, (subjectOf f).1 = r → f.rule = r := fun _ e => e
  rcases h with h | h | h | h | h | h | h
  · have r := rule _ (by obtain ⟨_, _, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, by rw [ClaimsCurveOnItem, r]; exact ⟨h, amount⟩⟩
  · have r := rule _ (by obtain ⟨_, _, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, by rw [ClaimsCurveOnItem, r]; exact ⟨h, amount⟩⟩
  · have r := rule _ (by obtain ⟨_, _, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, by rw [ClaimsCurveOnItem, r]; exact ⟨h, amount⟩⟩
  · have r := rule _ (by obtain ⟨_, _, _, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, h, amount⟩
  · have r := rule _ (by
      obtain ⟨_, _, _, _, _, _, _, _, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, h, amount⟩
  · have r := rule _ (by obtain ⟨_, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, h, amount⟩
  · have r := rule _ (by obtain ⟨_, _, _, _, _, _, e⟩ := h; exact congrArg (·.1) e)
    rw [r] at free ⊢; exact ⟨free, h, amount⟩

end Tympan.Kernel
