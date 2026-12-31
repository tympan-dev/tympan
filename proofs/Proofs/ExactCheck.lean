import Proofs.ExactStroke
import Proofs.ExactOnce
import Proofs.ExactCurve

/-!
# What `check` reports is exact (T1c)

`check_exact` proves `CheckExact` of `Exact.lean`: every finding of `check` is faithful, and no
subject is reported twice. `check_complete` says that every violation no exception excuses is
among the findings, also when there are others. So for every rule of the checker there is neither
a missed fault nor a false one.

The claims come from the `ExactBox`, `ExactRoute` and `ExactStroke` theorems, that none is made
twice from `ExactOnce`, and what is left here is the exceptions.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- Two things proved of one call. -/
theorem spec_and {α : Type} {m : Result α} {p q : α → Prop} (h : WP.spec m p)
    (k : WP.spec m q) : WP.spec m (fun r => p r ∧ q r) := by
  obtain ⟨v, hv, hp⟩ := returns h
  obtain ⟨v', hv', hq⟩ := returns k
  obtain rfl : v' = v := by simpa using hv'.symm.trans hv
  rw [hv]
  exact (WP.spec_ok _).mpr ⟨hp, hq⟩

/-! ## Exceptions -/

/-- `names` is true exactly of a finding the exception names. -/
theorem names_exact (al : scene.Allow) (f : scene.Finding) :
    check.names al f ⦃ r => (r = true ↔ Names al f) ⦄ := by
  unfold check.names Names
  have straight : (if al.a = f.a then scene.same_index al.b f.b else ok false)
      ⦃ r => (r = true ↔ al.a = f.a ∧ al.b = f.b) ⦄ := by
    split
    · refine WP.spec_mono (same_index_spec _ _) (fun r hr => ?_)
      rw [hr]; exact ⟨fun h => ⟨by assumption, h⟩, fun h => h.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro h; exact absurd h (by assumption)
  apply WP.spec_bind straight
  intro x hx
  apply WP.spec_bind (either_order_spec f.rule)
  intro e he
  have swapped : (if e = true then do
        let b1 ← scene.same_index al.b (some f.a)
        if b1 = true then scene.same_index f.b (some al.a) else ok false
      else ok false)
      ⦃ r => (r = true ↔ EitherOrder f.rule ∧ al.b = some f.a ∧ f.b = some al.a) ⦄ := by
    split
    swap
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro h; exact absurd (he.mpr h) (by assumption)
    have either : EitherOrder f.rule := he.mp (by assumption)
    apply WP.spec_bind (same_index_spec al.b (some f.a))
    intro b hb
    split
    · have first : al.b = some f.a := hb.mp (by assumption)
      refine WP.spec_mono (same_index_spec _ _) (fun r hr => ?_)
      rw [hr]; exact ⟨fun h => ⟨either, first, h⟩, fun h => h.2.2⟩
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
      intro _ h; exact absurd (hb.mpr h) (by assumption)
  apply WP.spec_bind swapped
  intro y hy
  apply WP.spec_bind (rule_eq_spec al.rule f.rule)
  intro c hc
  rw [← hx, ← hy, ← hc]
  cases c <;> cases x <;> cases y <;> simp [WP.spec_ok]

theorem is_excused_exact (s : scene.Scene) (f : scene.Finding) :
    check.is_excused s f ⦃ r => r = false → ∀ al ∈ s.allows.val, ¬Names al f ⦄ := by
  unfold check.is_excused check.is_excused_loop
  apply loop.spec_decr_nat (measure := fun (k : Usize) => s.allows.val.length - k.val)
    (inv := fun (k : Usize) => ∀ (n : Nat) al, n < k.val → s.allows.val[n]? = some al →
      ¬Names al f)
  · intro k hinv
    unfold check.is_excused_loop.body
    dsimp only
    split
    case isFalse =>
      have past : s.allows.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _ al hal
      obtain ⟨n, hn⟩ := List.mem_iff_getElem?.mp hal
      have := (List.getElem?_eq_some_iff.mp hn).1
      exact hinv n al (by omega) hn
    have hlt : k.val < s.allows.val.length := by scalar_tac
    have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
    apply WP.spec_bind (names_exact _ f)
    intro b hb
    split
    · simp [WP.spec_ok]
    · have no : ¬Names s.allows.val[k.val] f := fun h => absurd (hb.mpr h) (by assumption)
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨fun n al h1 h2 => ?_, by omega⟩
      by_cases h : n = k.val
      · subst h
        rw [List.getElem?_eq_getElem hlt] at h2
        cases h2
        exact no
      · exact hinv n al (by omega) h2
  · intro n al h
    simp at h

/-- `unexcused` keeps violations, in their order, and none that an exception names. -/
theorem unexcused_exact (s : scene.Scene) (violations : Slice scene.Finding) :
    check.unexcused s violations ⦃ r =>
      r.val.Sublist violations.val ∧ ∀ f ∈ r.val, ∀ al ∈ s.allows.val, ¬Names al f ⦄ := by
  unfold check.unexcused check.unexcused_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize) => violations.val.length - p.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
      p.2.val ≤ violations.val.length ∧ p.1.val.Sublist (violations.val.take p.2.val) ∧
      ∀ f ∈ p.1.val, ∀ al ∈ s.allows.val, ¬Names al f)
  · rintro ⟨o, n⟩ ⟨h1, h2, h3⟩
    dsimp only at h1 h2 h3 ⊢
    unfold check.unexcused_loop.body
    dsimp only
    have hmax : violations.val.length ≤ Usize.max := by scalar_tac
    split
    case isFalse =>
      simp only [WP.spec_ok]
      exact ⟨h2.trans (List.take_sublist _ _), h3⟩
    have hlt : n.val < violations.val.length := by scalar_tac
    have olen : o.val.length ≤ n.val := le_trans h2.length_le (by simp)
    have grow : violations.val.take (n.val + 1) =
        violations.val.take n.val ++ [violations.val[n.val]] := by
      rw [List.take_add_one, List.getElem?_eq_getElem hlt]; rfl
    simp only [slice_get_eq, Std.bind_ok, List.getElem?_eq_getElem hlt]
    have part : (do
          let b ← check.is_excused s violations.val[n.val]
          if b = true then ok o else alloc.vec.Vec.push o violations.val[n.val])
        ⦃ o' => o'.val.Sublist (violations.val.take (n.val + 1)) ∧
          ∀ f ∈ o'.val, ∀ al ∈ s.allows.val, ¬Names al f ⦄ := by
      apply WP.spec_bind (is_excused_exact s _)
      intro b hb
      split
      · simp only [WP.spec_ok]
        rw [grow]
        exact ⟨h2.trans (List.sublist_append_left _ _), h3⟩
      · have clean := hb (by simpa using (by assumption : ¬b = true))
        apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
        intro o' ho'
        rw [ho', grow]
        refine ⟨h2.append (List.Sublist.refl _), fun f hf => ?_⟩
        rcases List.mem_append.mp hf with h | h
        · exact h3 f h
        · rw [List.mem_singleton.mp h]; exact clean
    apply WP.spec_bind part
    rintro o' ⟨hsub, hclean⟩
    apply WP.spec_bind (sat_add_spec n 1#usize)
    intro n' hn'
    have e : n'.val = n.val + 1 := by scalar_tac
    simp only [WP.spec_ok]
    refine ⟨⟨by omega, by rw [e]; exact hsub, hclean⟩, by omega⟩
  · exact ⟨by simp, by simp, fun f hf => by simp at hf⟩

theorem is_used_exact (al : scene.Allow) (violations : Slice scene.Finding) :
    check.is_used al violations ⦃ r => r = false → ∀ f ∈ violations.val, ¬Names al f ⦄ := by
  unfold check.is_used check.is_used_loop
  apply loop.spec_decr_nat (measure := fun (k : Usize) => violations.val.length - k.val)
    (inv := fun (k : Usize) => ∀ (n : Nat) f, n < k.val → violations.val[n]? = some f →
      ¬Names al f)
  · intro k hinv
    unfold check.is_used_loop.body
    dsimp only
    have hmax : violations.val.length ≤ Usize.max := by scalar_tac
    split
    case isFalse =>
      have past : violations.val.length ≤ k.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _ f hf
      obtain ⟨n, hn⟩ := List.mem_iff_getElem?.mp hf
      have := (List.getElem?_eq_some_iff.mp hn).1
      exact hinv n f (by omega) hn
    have hlt : k.val < violations.val.length := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, List.getElem?_eq_getElem hlt]
    apply WP.spec_bind (names_exact al _)
    intro b hb
    split
    · simp [WP.spec_ok]
    · have no : ¬Names al violations.val[k.val] := fun h => absurd (hb.mpr h) (by assumption)
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨fun n f h1 h2 => ?_, by omega⟩
      by_cases h : n = k.val
      · subst h
        rw [List.getElem?_eq_getElem hlt] at h2
        cases h2
        exact no
      · exact hinv n f (by omega) h2
  · intro n f h
    simp at h

/-- An A001 finding whose exception names none of the violations found. -/
def Idle (s : scene.Scene) (violations : List scene.Finding) (f : scene.Finding) : Prop :=
  f.rule = .UnusedAllow ∧ f.b = none ∧ NoAmount f ∧
  ∃ al, s.allows.val[f.a.val]? = some al ∧ ∀ g ∈ violations, ¬Names al g

theorem unused_allows_exact (s : scene.Scene) (violations : Slice scene.Finding)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.allows.val.length ≤ Usize.max) :
    check.unused_allows s violations out
      ⦃ r => Keyed s.allows.val.length (Idle s violations.val) out.val r.val ⦄ := by
  unfold check.unused_allows check.unused_allows_loop
  refine WP.spec_mono (scan_keyed (check.unused_allows_loop.body s violations) out 0#usize
    s.allows.val.length 1 (fun k f => Idle s violations.val f ∧ f.a.val = k) (by simp)
    (by simpa using room) (fun i j f g h h' e => ?_) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => h.1))
  · have := congrArg (·.2.1) e
    simp only [subjectOf] at this
    exact h.2.symm.trans (this.trans h'.2)
  intro o k _ hk ho
  unfold check.unused_allows_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  have hlt : k.val < s.allows.val.length := by scalar_tac
  have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  apply WP.spec_bind (is_used_exact _ violations)
  intro b hb
  split
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _
  · have idle := hb (by simpa using (by assumption : ¬b = true))
    have := ho hlt
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    exact Keyed.push hr ⟨⟨rfl, rfl, by simp [NoAmount], _, List.getElem?_eq_getElem hlt, idle⟩,
      rfl⟩

/-! ## The indexes of an exception -/

/-- A finding that an exception names is excused. -/
theorem names_excused (s : scene.Scene) (al : scene.Allow) (f : scene.Finding)
    (hal : al ∈ s.allows.val) (h : Names al f) :
    Excused s f.rule f.a.val (f.b.map (·.val)) := by
  obtain ⟨hr, h⟩ := h
  refine ⟨al, hal, hr, ?_⟩
  rcases h with ⟨h1, h2⟩ | ⟨either, h1, h2⟩
  · exact Or.inl ⟨by rw [h1], by rw [h2]⟩
  · exact Or.inr ⟨either, by rw [h1]; rfl, by rw [h2]; rfl⟩

theorem index_of_val {a b : Option Usize} (h : a.map (·.val) = b.map (·.val)) : a = b := by
  cases a <;> cases b <;> simp at h ⊢
  exact UScalar.eq_of_val_eq h

/-- What is excused is named by an exception. -/
theorem excused_names (s : scene.Scene) (f : scene.Finding)
    (h : Excused s f.rule f.a.val (f.b.map (·.val))) : ∃ al ∈ s.allows.val, Names al f := by
  obtain ⟨al, hal, hr, h⟩ := h
  refine ⟨al, hal, hr, ?_⟩
  rcases h with ⟨h1, h2⟩ | ⟨either, h1, h2⟩
  · exact Or.inl ⟨UScalar.eq_of_val_eq h1, index_of_val h2⟩
  · exact Or.inr ⟨either, index_of_val (b := some f.a) h1,
      index_of_val (b := some al.a) h2⟩

theorem allowNames_names (al : scene.Allow) (f : scene.Finding)
    (h : AllowNames al (subjectOf f)) : Names al f := by
  obtain ⟨hr, h⟩ := h
  refine ⟨hr, ?_⟩
  rcases h with ⟨h1, h2⟩ | ⟨either, h1, h2⟩
  · exact Or.inl ⟨UScalar.eq_of_val_eq h1, index_of_val h2⟩
  · exact Or.inr ⟨either, index_of_val (b := some f.a) h1,
      index_of_val (b := some al.a) h2⟩

/-! ## The whole check -/

/-- A violation that makes the claim of its rule. -/
def Claimed (s : scene.Scene) (f : scene.Finding) : Prop :=
  (f.rule = .OutsideCanvas ∧ ClaimsOutsideCanvas s f) ∨
  (f.rule = .OutsideParent ∧ ClaimsOutsideParent s f) ∨
  (f.rule = .BoxOverlap ∧ ClaimsBoxOverlap s f) ∨
  (f.rule = .LabelOverflow ∧ ClaimsLabelOverflow s f) ∨
  (f.rule = .LabelCollision ∧ ClaimsLabelCollision s f) ∨
  RouteClaim s f ∨ StrokeClaim s f ∨ CurveClaim s f

/-- A claimed violation that no exception names is faithful. -/
theorem faithful_of_claimed (s : scene.Scene) (f : scene.Finding) (h : Claimed s f)
    (free : ¬Excused s f.rule f.a.val (f.b.map (·.val))) : Faithful s f ∧ f.rule ≠ .UnusedAllow := by
  unfold Claimed RouteClaim StrokeClaim at h
  rcases h with ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ |
      (⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩) | (⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩ | ⟨r, c⟩) | h
  case inr.inr.inr.inr.inr.inr.inr => exact faithful_of_curve s f h.1 h.2 free
  all_goals
    unfold Faithful
    rw [r] at free ⊢
    exact ⟨⟨free, c⟩, by simp⟩

theorem check_exact_spec (a : scene.Admitted) (w : WellFormed a.scene) :
    check.check a ⦃ r => (∀ f ∈ r.val, Faithful a.scene f) ∧ (r.val.map subjectOf).Nodup ∧
      ∀ v, Violates a.scene v → ¬Excused a.scene v.1 v.2.1 v.2.2 → Reports r.val v ⦄ := by
  have parents : ParentsEarlier a.scene :=
    fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hn := w.itemCount
  have hallow := w.allowCount
  have hsq : a.scene.items.val.length * a.scene.items.val.length ≤ 16777216 :=
    Nat.mul_le_mul hn hn
  have hmax : (4294967295 : Nat) ≤ Usize.max := by scalar_tac
  unfold check.check scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  have start : (alloc.vec.Vec.new scene.Finding).val = [] := by simp
  have start' : (alloc.vec.Vec.new scene.Finding).val.length = 0 := by simp
  apply WP.spec_bind (spec_and (spec_and (outside_canvas_exact a.scene w _ (by omega))
    (outside_canvas_spec a.scene _ (by omega))) (outside_canvas_once a.scene _ (by omega)))
  rintro o1 ⟨⟨c1, a1⟩, k1⟩
  have l1 := a1.length_le
  apply WP.spec_bind (spec_and (spec_and (outside_parent_exact a.scene w o1 (by omega))
    (outside_parent_spec a.scene o1 (by omega))) (outside_parent_once a.scene o1 (by omega)))
  rintro o2 ⟨⟨c2, a2⟩, k2⟩
  have l2 := a2.length_le
  apply WP.spec_bind (spec_and (spec_and (box_overlap_exact a.scene w o2 (by omega))
    (box_overlap_spec a.scene w o2 (by omega))) (box_overlap_once a.scene w o2 (by omega)))
  rintro o3 ⟨⟨c3, a3⟩, k3⟩
  have l3 := a3.length_le
  apply WP.spec_bind (spec_and (spec_and (label_overflow_exact a.scene w o3 (by omega))
    (label_overflow_spec a.scene o3 (by omega))) (label_overflow_once a.scene o3 (by omega)))
  rintro o4 ⟨⟨c4, a4⟩, k4⟩
  have l4 := a4.length_le
  apply WP.spec_bind (spec_and (spec_and (label_collision_exact a.scene w o4 (by omega))
    (label_collision_spec a.scene w o4 (by omega))) (label_collision_once a.scene w o4 (by omega)))
  rintro o5 ⟨⟨c5, a5⟩, k5⟩
  have l5 := a5.length_le
  apply WP.spec_bind (spec_and (spec_and (check_routes_exact a w parents o5 (by omega))
    (check_routes_spec a w parents o5 (by omega))) (check_routes_once a w parents o5 (by omega)))
  rintro o6 ⟨⟨c6, a6⟩, k6⟩
  have l6 := a6.length_le
  apply WP.spec_bind (spec_and (spec_and (check_strokes_exact a w o6 (by omega))
    (check_strokes_spec a w o6 (by omega))) (check_strokes_once a w o6 (by omega)))
  rintro o7 ⟨⟨c7, a7⟩, k7⟩
  have l7 := a7.length_le
  apply WP.spec_bind (check_curves_spec a w parents o7 (by unfold curveFindings; omega))
  intro o8 e8
  have c8 := e8.adds
  have a8 := e8.appends
  have k8 := e8.keyed
  have l8 := a8.length_le
  unfold curveFindings at l8 k8
  -- Every violation makes its claim.
  have claims : ∀ f ∈ o8.val, Claimed a.scene f := by
    have d1 := c1.mono (Q := Claimed a.scene) (fun f h => Or.inl h)
    have d2 := c2.mono (Q := Claimed a.scene) (fun f h => Or.inr (Or.inl h))
    have d3 := c3.mono (Q := Claimed a.scene) (fun f h => Or.inr (Or.inr (Or.inl h)))
    have d4 := c4.mono (Q := Claimed a.scene) (fun f h => Or.inr (Or.inr (Or.inr (Or.inl h))))
    have d5 := c5.mono (Q := Claimed a.scene)
      (fun f h => Or.inr (Or.inr (Or.inr (Or.inr (Or.inl h)))))
    have d6 := c6.mono (Q := Claimed a.scene)
      (fun f h => Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl h))))))
    have d7 := c7.mono (Q := Claimed a.scene)
      (fun f h => Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl h)))))))
    have d8 := c8.mono (Q := Claimed a.scene)
      (fun f h => Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr h)))))))
    have all := ((((((d1.trans d2).trans d3).trans d4).trans d5).trans d6).trans d7).trans d8
    intro f hf
    exact (all.2 f hf).resolve_left (by simp [start])
  -- No subject is found twice.
  have once : (o8.val.map subjectOf).Nodup := by
    have all := ((((((k1.trans k2 (by omega) (by omega)).trans k3 (by omega) (by omega)).trans k4
      (by omega) (by omega)).trans k5 (by omega) (by omega)).trans k6 (by omega) (by omega)).trans
      k7 (by omega) (by omega)).trans k8 (by omega) (by omega)
    obtain ⟨ys, hys, _, nodup, _⟩ := all
    rw [hys, start]; simpa using nodup
  -- Every violation is among them.
  have complete : ∀ v, Violates a.scene v → Reports o8.val v := by
    intro v hv
    obtain ⟨ys, hys, _, hrep⟩ :=
      ((((((a1.trans a2).trans a3).trans a4).trans a5).trans a6).trans a7).trans a8
    have : Reports ys v := hrep v (by
      rcases hv with (h | h | h | h | h) | h | h | h
      · exact Or.inl (Or.inl (Or.inl (Or.inl (Or.inl (Or.inl (Or.inl h))))))
      · exact Or.inl (Or.inl (Or.inl (Or.inl (Or.inl (Or.inl (Or.inr h))))))
      · exact Or.inl (Or.inl (Or.inl (Or.inl (Or.inl (Or.inr h)))))
      · exact Or.inl (Or.inl (Or.inl (Or.inl (Or.inr h))))
      · exact Or.inl (Or.inl (Or.inl (Or.inr h)))
      · exact Or.inl (Or.inl (Or.inr h))
      · exact Or.inl (Or.inr h)
      · exact Or.inr h)
    exact this.mono (fun f hf => by rw [hys]; exact List.mem_append_right _ hf)
  apply WP.spec_bind (spec_and (unexcused_exact a.scene (alloc.vec.Vec.deref o8))
    (unexcused_spec a.scene (alloc.vec.Vec.deref o8)))
  rintro findings ⟨⟨sub, clean⟩, _, hkept⟩
  rw [vec_deref_val] at sub hkept
  have flen := sub.length_le
  apply WP.spec_mono (unused_allows_exact a.scene _ findings (by omega))
  rintro r ⟨extra, hr, _, nodup, idle⟩
  rw [vec_deref_val] at idle
  have kept : ∀ f ∈ findings.val, Faithful a.scene f ∧ f.rule ≠ .UnusedAllow := by
    intro f hf
    refine faithful_of_claimed _ _ (claims f (sub.subset hf)) (fun h => ?_)
    obtain ⟨al, hal, hnames⟩ := excused_names _ _ h
    exact clean f hf al hal hnames
  refine ⟨fun f hf => ?_, ?_, fun v hv free => ?_⟩
  · rw [hr] at hf
    rcases List.mem_append.mp hf with h | h
    · exact (kept f h).1
    · obtain ⟨hrule, hb, amount, al, hal, none⟩ := idle f h
      unfold Faithful
      rw [hrule]
      refine ⟨hb, amount, al, hal, fun v hv named => ?_⟩
      obtain ⟨g, hg, g1, g2, g3⟩ := complete v hv
      have : subjectOf g = v := by
        unfold subjectOf
        rw [g1, g2, g3]
      exact none g hg (allowNames_names al g (this ▸ named))
  · rw [hr, List.map_append]
    refine List.nodup_append.mpr ⟨once.sublist (sub.map _), nodup, fun x hx y hy e => ?_⟩
    obtain ⟨f, hf, rfl⟩ := List.mem_map.mp hx
    obtain ⟨g, hg, rfl⟩ := List.mem_map.mp hy
    have same : f.rule = g.rule := congrArg (·.1) e
    exact (kept f hf).2 (same.trans (idle g hg).1)
  · obtain ⟨g, hg, g1, g2, g3⟩ := complete v hv
    refine ⟨g, ?_, g1, g2, g3⟩
    rw [hr]
    refine List.mem_append_left _ (hkept g hg (fun al hal named => free ?_))
    rw [← g1, ← g2, ← g3]
    exact names_excused _ al g hal named

/-- **T1c.** Every finding of `check` is faithful, and no subject is reported twice. -/
theorem check_exact : CheckExact := by
  intro s a v ha hc
  obtain ⟨hs, w⟩ := admitted s a ha
  obtain ⟨v', hv', h⟩ := returns (check_exact_spec a (hs ▸ w))
  obtain rfl : v' = v := by simpa using hv'.symm.trans hc
  subst hs
  exact ⟨h.1, h.2.1⟩

/-- Every violation that no exception excuses is among the findings. -/
theorem check_complete (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding)
    (ha : scene.admit s = ok (.Ok a)) (hc : check.check a = ok v)
    (rule : scene.Rule) (i : Nat) (j : Option Nat) (h : Violates s (rule, i, j))
    (free : ¬Excused s rule i j) : Reports v.val (rule, i, j) := by
  obtain ⟨hs, w⟩ := admitted s a ha
  obtain ⟨v', hv', h'⟩ := returns (check_exact_spec a (hs ▸ w))
  obtain rfl : v' = v := by simpa using hv'.symm.trans hc
  subst hs
  exact h'.2.2 _ h free

end Tympan.Kernel
