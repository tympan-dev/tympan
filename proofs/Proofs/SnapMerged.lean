import Proofs.Sound
import Proofs.Snap

/-!
# Snapped merges (settled rules in the kernel)

`snap.check_merged before on_grid` returns for every pair of admitted scenes, and returns
exactly the unexcused foreign `(Box|Label, Box|Label)` pairs `(i, j)` (`i < j`) of equal-length
scenes that were parted (or both `Label`) in `before` and touch or overlap in `on_grid`.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- Two items were parted in `before` (`gap_x > 0 ∨ gap_y > 0`), or both are labels. -/
def WasApart (a b : scene.Item) : Prop :=
  (¬Contact a.rect b.rect) ∨ (a.role = .Label ∧ b.role = .Label)

/-- Two items are a foreign `(Box|Label, Box|Label)` pair in `s`. -/
def MustPart (s : scene.Scene) (i : Nat) (a : scene.Item) (j : Nat) (b : scene.Item) : Prop :=
  match a.role, b.role with
  | .Box, .Box | .Box, .Label => ¬Anc s i j
  | .Label, .Box => ¬Anc s j i
  | .Label, .Label => True
  | _, _ => False

/-- Some exception of `s` names the pair `(i, j)` in either order. -/
def PairExcused (s : scene.Scene) (i j : Nat) : Prop :=
  ∃ (k : Nat) (al : scene.Allow), s.allows.val[k]? = some al ∧
    ((al.a.val = i ∧ al.b.map (·.val) = some j) ∨
      (al.a.val = j ∧ al.b.map (·.val) = some i))

/-- Pair `(i, j)` (`i < j`) merged between `was` and `now`. -/
def MergedPair (was now : scene.Scene) (i j : Nat) : Prop :=
  i < j ∧ ∃ a b sa sb,
    was.items.val[i]? = some a ∧ was.items.val[j]? = some b ∧
    now.items.val[i]? = some sa ∧ now.items.val[j]? = some sb ∧
    WasApart a b ∧ Contact sa.rect sb.rect ∧ MustPart was i a j b ∧ ¬PairExcused was i j

theorem names_pair_spec (al : scene.Allow) (i j : Usize) :
    snap.names_pair al i j ⦃ b =>
      (b = true ↔ (al.a.val = i.val ∧ al.b.map (·.val) = some j.val) ∨
        (al.a.val = j.val ∧ al.b.map (·.val) = some i.val)) ⦄ := by
  have opt_eq : ∀ (x : Option Usize) (y : Usize),
      x = some y ↔ x.map (·.val) = some y.val := by
    intro x y
    cases x with
    | none => simp
    | some z =>
      simp only [Option.map_some, Option.some.injEq]
      constructor
      · intro h; rw [h]
      · intro h; scalar_tac
  unfold snap.names_pair
  by_cases h1 : al.a = i
  · simp only [if_pos h1]
    obtain ⟨b1, hb1, hb1'⟩ := returns (same_index_iff al.b (some j))
    simp only [hb1, Std.bind_ok]
    cases b1 with
    | true =>
      simp only [ite_true, WP.spec_ok, true_iff]
      exact Or.inl ⟨by scalar_tac, (opt_eq _ _).mp (hb1'.mp rfl)⟩
    | false =>
      simp only [Bool.false_eq_true, ite_false]
      by_cases h2 : al.a = j
      · simp only [if_pos h2]
        obtain ⟨b2, hb2, hb2'⟩ := returns (same_index_iff al.b (some i))
        simp only [hb2, WP.spec_ok]
        rw [hb2', opt_eq]
        constructor
        · intro h; exact Or.inr ⟨by scalar_tac, h⟩
        · rintro (⟨_, hj⟩ | ⟨_, hi⟩)
          · exact absurd (hb1'.mpr ((opt_eq _ _).mpr hj)) (by simp)
          · exact hi
      · simp only [if_neg h2, WP.spec_ok, Bool.false_eq_true, false_iff, not_or, not_and]
        refine ⟨fun _ hj => absurd (hb1'.mpr ((opt_eq _ _).mpr hj)) (by simp),
          fun hj _ => h2 (by scalar_tac)⟩
  · simp only [if_neg h1]
    by_cases h2 : al.a = j
    · simp only [if_pos h2]
      obtain ⟨b2, hb2, hb2'⟩ := returns (same_index_iff al.b (some i))
      simp only [hb2, WP.spec_ok]
      rw [hb2', opt_eq]
      constructor
      · intro h; exact Or.inr ⟨by scalar_tac, h⟩
      · rintro (⟨hi, _⟩ | ⟨_, hi⟩)
        · exact absurd (by scalar_tac : al.a = i) h1
        · exact hi
    · simp only [if_neg h2, WP.spec_ok, Bool.false_eq_true, false_iff, not_or, not_and]
      exact ⟨fun hi _ => h1 (by scalar_tac), fun hj _ => h2 (by scalar_tac)⟩

theorem pair_excused_spec (s : scene.Scene) (i j : Usize) :
    snap.pair_excused s i j ⦃ b => (b = true ↔ PairExcused s i.val j.val) ⦄ := by
  unfold snap.pair_excused snap.pair_excused_loop
  apply loop.spec_decr_nat
    (measure := fun k : Usize => s.allows.val.length - k.val)
    (inv := fun k : Usize => k.val ≤ s.allows.val.length ∧
      ∀ n al, n < k.val → s.allows.val[n]? = some al →
        ¬((al.a.val = i.val ∧ al.b.map (·.val) = some j.val) ∨
          (al.a.val = j.val ∧ al.b.map (·.val) = some i.val)))
  · intro k ⟨hk, hinv⟩
    unfold snap.pair_excused_loop.body
    dsimp only
    split
    swap
    · have hge : s.allows.val.length ≤ k.val := by
        have : ¬k.val < (alloc.vec.Vec.len s.allows).val := by scalar_tac
        simpa using this
      simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨n, al, hn, hmatch⟩
      have hlt : n < s.allows.val.length := (List.getElem?_eq_some_iff.mp hn).1
      exact hinv n al (by omega) hn hmatch
    have hlt : k.val < s.allows.val.length := by
      have : k.val < (alloc.vec.Vec.len s.allows).val := by scalar_tac
      simpa using this
    have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
    have hget : s.allows.val[k.val]? = some s.allows.val[k.val] := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, vec_deref_val, hget, Std.bind_ok]
    obtain ⟨b, hb, hb'⟩ := returns (names_pair_spec s.allows.val[k.val] i j)
    simp only [hb, Std.bind_ok]
    cases b with
    | true =>
      simp only [ite_true, WP.spec_ok, true_iff]
      exact ⟨k.val, s.allows.val[k.val], hget, hb'.mp rfl⟩
    | false =>
      simp only [Bool.false_eq_true, ite_false]
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have ek : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, fun n al hn hgetn hmatch => ?_⟩, by omega⟩
      by_cases heq : n = k.val
      · subst heq
        cases hget.symm.trans hgetn
        exact absurd (hb'.mpr hmatch) (by simp)
      · exact hinv n al (by omega) hgetn hmatch
  · exact ⟨Nat.zero_le _, fun _ _ h => by simp at h⟩

theorem must_part_spec (s : scene.Scene) (hs : ParentsEarlier s)
    (i : Usize) (a : scene.Item) (j : Usize) (b : scene.Item) :
    snap.must_part s i a j b ⦃ r => (r = true ↔ MustPart s i.val a j.val b) ⦄ := by
  unfold snap.must_part MustPart
  cases a.role <;> cases b.role <;> dsimp only
  case Box.Box =>
    apply WP.spec_bind (is_ancestor_spec s hs i j)
    intro r hr; simp only [WP.spec_ok]; cases r <;> simp_all
  case Box.Label =>
    apply WP.spec_bind (is_ancestor_spec s hs i j)
    intro r hr; simp only [WP.spec_ok]; cases r <;> simp_all
  case Label.Box =>
    apply WP.spec_bind (is_ancestor_spec s hs j i)
    intro r hr; simp only [WP.spec_ok]; cases r <;> simp_all
  case Label.Label => simp [WP.spec_ok]
  all_goals simp [WP.spec_ok]

theorem now_merged_spec (a b : scene.Item) (ha : InRange a.rect) (hb : InRange b.rect) :
    snap.now_merged a b ⦃ r => (r = true ↔ Contact a.rect b.rect) ⦄ := by
  unfold snap.now_merged Contact
  apply WP.spec_bind (gap_x_exact a.rect b.rect ha hb)
  intro gx hgx
  split
  · apply WP.spec_bind (gap_y_exact a.rect b.rect ha hb)
    intro gy hgy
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

theorem was_apart_spec (a b : scene.Item) (ha : InRange a.rect) (hb : InRange b.rect) :
    snap.was_apart a b ⦃ r => (r = true ↔ WasApart a b) ⦄ := by
  unfold snap.was_apart WasApart Contact
  apply WP.spec_bind (gap_x_exact a.rect b.rect ha hb)
  intro gx hgx
  split
  · simp only [WP.spec_ok, true_iff]
    left
    have : 0 < gx.val := by scalar_tac
    omega
  apply WP.spec_bind (gap_y_exact a.rect b.rect ha hb)
  intro gy hgy
  split
  · simp only [WP.spec_ok, true_iff]
    left
    have : 0 < gy.val := by scalar_tac
    omega
  have hgx0 : gx.val ≤ 0 := by scalar_tac
  have hgy0 : gy.val ≤ 0 := by scalar_tac
  have hcont : b.rect.x0.val ≤ a.rect.x1.val ∧ a.rect.x0.val ≤ b.rect.x1.val ∧
      b.rect.y0.val ≤ a.rect.y1.val ∧ a.rect.y0.val ≤ b.rect.y1.val := by omega
  apply WP.spec_bind (role_eq_spec a.role .Label)
  intro c1 hc1
  split
  · apply WP.spec_mono (role_eq_spec b.role .Label)
    intro c2 hc2
    rw [hc2]
    constructor
    · intro h2; exact Or.inr ⟨hc1.mp (by assumption), h2⟩
    · rintro (hnc | ⟨_, h2⟩)
      · exact absurd hcont hnc
      · exact h2
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro (hnc | ⟨h1, _⟩)
    · exact absurd hcont hnc
    · exact absurd (hc1.mpr h1) (by assumption)

theorem merged_after_spec (was now : scene.Scene) (w1 : WellFormed was) (hs1 : ParentsEarlier was)
    (w2 : WellFormed now) (hlen : was.items.val.length = now.items.val.length)
    (i : Usize) (a sa : scene.Item)
    (ha : was.items.val[i.val]? = some a) (hsa : now.items.val[i.val]? = some sa)
    (out : alloc.vec.Vec (Usize × Usize))
    (room : out.val.length + was.items.val.length ≤ Usize.max) :
    snap.merged_after was now i a sa out ⦃ r =>
      r.val.length ≤ out.val.length + was.items.val.length ∧
      (∀ p : Usize × Usize, p ∈ r.val ↔
        p ∈ out.val ∨ (p.1 = i ∧ MergedPair was now i.val p.2.val)) ∧
      ((∀ p ∈ out.val, p.1.val < i.val) → out.val.Nodup → r.val.Nodup) ⦄ := by
  have hmax : was.items.val.length ≤ Usize.max := by scalar_tac
  have hilt : i.val < was.items.val.length := (List.getElem?_eq_some_iff.mp ha).1
  have ria := (w1.items _ _ ha).rectInRange
  have risa := (w2.items _ _ hsa).rectInRange
  unfold snap.merged_after snap.merged_after_loop
  simp only [lift, Std.bind_ok]
  have hj0 : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
    rw [sat_add_val]
    have : (1#usize).val = 1 := by simp
    omega
  generalize hstart : core.num.Usize.saturating_add i 1#usize = j0 at hj0
  apply loop.spec_decr_nat
    (measure := fun (t : scene.Scene × alloc.vec.Vec (Usize × Usize) × Usize) =>
      was.items.val.length - t.2.2.val)
    (inv := fun (t : scene.Scene × alloc.vec.Vec (Usize × Usize) × Usize) =>
      t.1 = now ∧ i.val + 1 ≤ t.2.2.val ∧ t.2.2.val ≤ was.items.val.length ∧
      t.2.1.val.length ≤ out.val.length + (t.2.2.val - (i.val + 1)) ∧
      (∀ p : Usize × Usize, p ∈ t.2.1.val ↔
        p ∈ out.val ∨ (p.1 = i ∧ p.2.val < t.2.2.val ∧ MergedPair was now i.val p.2.val)) ∧
      ((∀ p ∈ out.val, p.1.val < i.val) → out.val.Nodup → t.2.1.val.Nodup))
  · rintro ⟨now', o, j⟩ ⟨hnow, hjlo, hjhi, hleno, hmem, hnd⟩
    dsimp only at hnow hjlo hjhi hleno hmem hnd ⊢
    subst now'
    unfold snap.merged_after_loop.body
    dsimp only
    split
    swap
    · have hge : was.items.val.length ≤ j.val := by
        have : ¬j.val < (alloc.vec.Vec.len was.items).val := by scalar_tac
        simpa using this
      have hjeq : j.val = was.items.val.length := by omega
      simp only [WP.spec_ok]
      refine ⟨by omega, fun p => ?_, hnd⟩
      rw [hmem p, hjeq]
      constructor
      · rintro (h | ⟨h1, _, hm⟩)
        · exact Or.inl h
        · exact Or.inr ⟨h1, hm⟩
      · rintro (h | ⟨h1, hm⟩)
        · exact Or.inl h
        · have hm' := hm
          obtain ⟨_, _, _, _, _, _, hjb, _⟩ := hm'
          exact Or.inr ⟨h1, (List.getElem?_eq_some_iff.mp hjb).1, hm⟩
    have hjlt : j.val < was.items.val.length := by
      have : j.val < (alloc.vec.Vec.len was.items).val := by scalar_tac
      simpa using this
    have hb : was.items.val[j.val]? = some was.items.val[j.val] := List.getElem?_eq_getElem hjlt
    have hsb : now.items.val[j.val]? = some now.items.val[j.val] :=
      List.getElem?_eq_getElem (by omega)
    set b := was.items.val[j.val]
    set sb := now.items.val[j.val]
    have rib := (w1.items _ _ hb).rectInRange
    have risb := (w2.items _ _ hsb).rectInRange
    simp only [slice_get_eq, vec_deref_val, hb, hsb, Std.bind_ok]
    have step_ok : ∀ (o' : alloc.vec.Vec (Usize × Usize)),
        (o' = o ∧ ¬MergedPair was now i.val j.val) ∨
        (o'.val = o.val ++ [(i, j)] ∧ MergedPair was now i.val j.val) →
        (do
          let j1 ← lift (core.num.Usize.saturating_add j 1#usize)
          ok (cont (now, o', j1) :
            ControlFlow (scene.Scene × alloc.vec.Vec (Usize × Usize) × Usize)
              (alloc.vec.Vec (Usize × Usize))))
          ⦃ r => match r with
            | .done _ => False
            | .cont t => (t.1 = now ∧ i.val + 1 ≤ t.2.2.val ∧ t.2.2.val ≤ was.items.val.length ∧
                t.2.1.val.length ≤ out.val.length + (t.2.2.val - (i.val + 1)) ∧
                (∀ p : Usize × Usize, p ∈ t.2.1.val ↔
                  p ∈ out.val ∨ (p.1 = i ∧ p.2.val < t.2.2.val ∧ MergedPair was now i.val p.2.val)) ∧
                ((∀ p ∈ out.val, p.1.val < i.val) → out.val.Nodup → t.2.1.val.Nodup)) ∧
              was.items.val.length - t.2.2.val < was.items.val.length - j.val ⦄ := by
      intro o' hstep
      apply WP.spec_bind (sat_add_spec j 1#usize)
      intro j1 hj1
      have ej1 : j1.val = j.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      rcases hstep with ⟨rfl, hnot⟩ | ⟨hpush, hmp⟩
      · refine ⟨⟨trivial, by omega, by omega, by omega, fun p => ?_, hnd⟩, by omega⟩
        rw [hmem p]
        constructor
        · rintro (h | ⟨h1, hlt', hm⟩)
          · exact Or.inl h
          · exact Or.inr ⟨h1, by omega, hm⟩
        · rintro (h | ⟨h1, hlt', hm⟩)
          · exact Or.inl h
          · by_cases heq : p.2.val = j.val
            · rw [heq] at hm; exact absurd hm hnot
            · exact Or.inr ⟨h1, by omega, hm⟩
      · refine ⟨⟨trivial, by omega, by omega, by rw [hpush, List.length_append]; simp; omega,
            fun p => ?_, fun hall hnodup => ?_⟩, by omega⟩
        · rw [hpush, List.mem_append, List.mem_singleton, hmem p]
          constructor
          · rintro ((h | ⟨h1, hlt', hm⟩) | rfl)
            · exact Or.inl h
            · exact Or.inr ⟨h1, by omega, hm⟩
            · exact Or.inr ⟨rfl, by dsimp only; omega, hmp⟩
          · rintro (h | ⟨h1, hlt', hm⟩)
            · exact Or.inl (Or.inl h)
            · by_cases heq : p.2.val = j.val
              · right; cases p with
                | mk p1 p2 =>
                  dsimp only at h1 heq
                  subst h1
                  have : p2 = j := by scalar_tac
                  subst this; rfl
              · exact Or.inl (Or.inr ⟨h1, by omega, hm⟩)
        · rw [hpush, List.nodup_append]
          refine ⟨hnd hall hnodup, List.nodup_singleton _, fun p hp q hq heq => ?_⟩
          rw [List.mem_singleton] at hq; subst hq; subst heq
          rcases (hmem (i, j)).mp hp with hin | ⟨_, hlt', _⟩
          · have := hall (i, j) hin; dsimp only at this; omega
          · dsimp only at hlt'; omega
    have no_mp : ¬(WasApart a b ∧ Contact sa.rect sb.rect ∧ MustPart was i.val a j.val b ∧
        ¬PairExcused was i.val j.val) → ¬MergedPair was now i.val j.val := by
      intro hn ⟨_, a', b', sa', sb', ha', hb', hsa', hsb', hwa, hcm, hmp, hpe⟩
      cases ha.symm.trans ha'; cases hb.symm.trans hb'
      cases hsa.symm.trans hsa'; cases hsb.symm.trans hsb'
      exact hn ⟨hwa, hcm, hmp, hpe⟩
    apply WP.spec_bind (Pₘ := fun p : scene.Scene × alloc.vec.Vec (Usize × Usize) =>
      p.1 = now ∧ ((p.2 = o ∧ ¬MergedPair was now i.val j.val) ∨
        (p.2.val = o.val ++ [(i, j)] ∧ MergedPair was now i.val j.val)))
    · apply WP.spec_bind (Pₘ := fun o' : alloc.vec.Vec (Usize × Usize) =>
        (o' = o ∧ ¬MergedPair was now i.val j.val) ∨
        (o'.val = o.val ++ [(i, j)] ∧ MergedPair was now i.val j.val))
      · obtain ⟨b1, hb1, hb1'⟩ := returns (was_apart_spec a b ria rib)
        simp only [hb1, Std.bind_ok]
        cases b1 with
        | false =>
          simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
          exact Or.inl ⟨trivial, no_mp (fun h => by have := hb1'.mpr h.1; cases this)⟩
        | true =>
          simp only [ite_true]
          obtain ⟨b2, hb2, hb2'⟩ := returns (now_merged_spec sa sb risa risb)
          simp only [hb2, Std.bind_ok]
          cases b2 with
          | false =>
            simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
            exact Or.inl ⟨trivial, no_mp (fun h => by have := hb2'.mpr h.2.1; cases this)⟩
          | true =>
            simp only [ite_true]
            obtain ⟨b3, hb3, hb3'⟩ := returns (must_part_spec was hs1 i a j b)
            simp only [hb3, Std.bind_ok]
            cases b3 with
            | false =>
              simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
              exact Or.inl ⟨trivial, no_mp (fun h => by have := hb3'.mpr h.2.2.1; cases this)⟩
            | true =>
              simp only [ite_true]
              obtain ⟨b4, hb4, hb4'⟩ := returns (pair_excused_spec was i j)
              simp only [hb4, Std.bind_ok]
              cases b4 with
              | true =>
                simp only [ite_true, WP.spec_ok]
                exact Or.inl ⟨trivial, no_mp (fun h => h.2.2.2 (hb4'.mp rfl))⟩
              | false =>
                simp only [Bool.false_eq_true, ite_false]
                apply WP.spec_mono (alloc.vec.Vec.push_spec o (i, j) (by omega))
                intro o' ho'
                exact Or.inr ⟨ho', ⟨by omega, a, b, sa, sb, ha, hb, hsa, hsb, hb1'.mp rfl,
                  hb2'.mp rfl, hb3'.mp rfl, fun he => by have := hb4'.mpr he; cases this⟩⟩
      intro o' ho'
      simp only [WP.spec_ok]
      exact ⟨trivial, ho'⟩
    rintro ⟨now1, o'⟩ ⟨rfl, hstep⟩
    exact WP.spec_mono (step_ok o' hstep)
      (fun r hr => by cases r with | done _ => exact hr.elim | cont _ => exact hr)
  · dsimp only
    refine ⟨rfl, by omega, by omega, by omega, fun p => ?_, fun _ h => h⟩
    constructor
    · intro h; exact Or.inl h
    · rintro (h | ⟨_, hlt', hm⟩)
      · exact h
      · have := hm.1; omega

theorem check_merged_spec (s1 s2 : scene.Scene) (a1 a2 : scene.Admitted)
    (h1 : scene.admit s1 = ok (.Ok a1)) (h2 : scene.admit s2 = ok (.Ok a2)) :
    snap.check_merged a1 a2 ⦃ pairs =>
      pairs.val.Nodup ∧
      (∀ p : Usize × Usize, p ∈ pairs.val ↔
        s1.items.val.length = s2.items.val.length ∧ MergedPair s1 s2 p.1.val p.2.val) ⦄ := by
  obtain ⟨e1, w1⟩ := admitted s1 a1 h1
  obtain ⟨e2, w2⟩ := admitted s2 a2 h2
  have hs1 : ParentsEarlier s1 :=
    fun k x p hk hp => ((w1.items k x hk).parentIsEarlierBox p hp).1
  unfold snap.check_merged scene.Admitted.impl.scene
  simp only [Std.bind_ok, e1, e2]
  split
  · have hne : s1.items.val.length ≠ s2.items.val.length := by
      have : (alloc.vec.Vec.len s1.items).val ≠ (alloc.vec.Vec.len s2.items).val := by scalar_tac
      simpa using this
    simp only [WP.spec_ok]
    exact ⟨by simp, fun p => by simp [hne]⟩
  have hlen : s1.items.val.length = s2.items.val.length := by
    have : (alloc.vec.Vec.len s1.items).val = (alloc.vec.Vec.len s2.items).val := by scalar_tac
    simpa using this
  have hcap : s1.items.val.length ≤ 4096 := w1.itemCount
  have hsq : s1.items.val.length * s1.items.val.length ≤ Usize.max := by
    have : s1.items.val.length * s1.items.val.length ≤ 4096 * 4096 := Nat.mul_le_mul hcap hcap
    scalar_tac
  unfold snap.check_merged_loop
  apply loop.spec_decr_nat
    (measure := fun (t : alloc.vec.Vec (Usize × Usize) × Usize) => s1.items.val.length - t.2.val)
    (inv := fun (t : alloc.vec.Vec (Usize × Usize) × Usize) =>
      t.2.val ≤ s1.items.val.length ∧
      t.1.val.length ≤ t.2.val * s1.items.val.length ∧
      t.1.val.Nodup ∧
      (∀ p : Usize × Usize, p ∈ t.1.val ↔
        p.1.val < t.2.val ∧ MergedPair s1 s2 p.1.val p.2.val))
  · rintro ⟨pairs, i⟩ ⟨hi, hlenp, hnd, hmem⟩
    dsimp only at hi hlenp hnd hmem ⊢
    unfold snap.check_merged_loop.body
    dsimp only
    split
    swap
    · have hge : s1.items.val.length ≤ i.val := by
        have : ¬i.val < (alloc.vec.Vec.len s1.items).val := by scalar_tac
        simpa using this
      have hieq : i.val = s1.items.val.length := by omega
      simp only [WP.spec_ok]
      refine ⟨hnd, fun p => ?_⟩
      rw [hmem p, hieq]
      constructor
      · rintro ⟨_, hm⟩; exact ⟨hlen, hm⟩
      · rintro ⟨_, hm⟩
        have hm' := hm
        obtain ⟨_, _, _, _, _, ha, _⟩ := hm'
        exact ⟨(List.getElem?_eq_some_iff.mp ha).1, hm⟩
    have hilt : i.val < s1.items.val.length := by
      have : i.val < (alloc.vec.Vec.len s1.items).val := by scalar_tac
      simpa using this
    have hmax : s1.items.val.length ≤ Usize.max := by scalar_tac
    have ha : s1.items.val[i.val]? = some s1.items.val[i.val] := List.getElem?_eq_getElem hilt
    have hsa : s2.items.val[i.val]? = some s2.items.val[i.val] :=
      List.getElem?_eq_getElem (by omega)
    simp only [slice_get_eq, vec_deref_val, ha, hsa, Std.bind_ok]
    have hmul : i.val * s1.items.val.length + s1.items.val.length =
        (i.val + 1) * s1.items.val.length := by rw [Nat.add_mul, Nat.one_mul]
    have hle_sq : (i.val + 1) * s1.items.val.length ≤ s1.items.val.length * s1.items.val.length :=
      Nat.mul_le_mul_right _ (by omega)
    apply WP.spec_bind (merged_after_spec s1 s2 w1 hs1 w2 hlen i
      s1.items.val[i.val] s2.items.val[i.val] ha hsa pairs (by omega))
    intro pairs1 ⟨hlen1, hmem1, hnd1⟩
    apply WP.spec_bind (sat_add_spec i 1#usize)
    intro i1 hi1
    have ei1 : i1.val = i.val + 1 := by scalar_tac
    simp only [WP.spec_ok]
    refine ⟨⟨by omega, by rw [ei1]; omega,
      hnd1 (fun p hp => ((hmem p).mp hp).1) hnd, fun p => ?_⟩, by omega⟩
    rw [hmem1 p, hmem p, ei1]
    constructor
    · rintro (⟨hlt', hm⟩ | ⟨rfl, hm⟩)
      · exact ⟨by omega, hm⟩
      · exact ⟨by omega, hm⟩
    · rintro ⟨hlt', hm⟩
      by_cases heq : p.1.val = i.val
      · right
        have : p.1 = i := by scalar_tac
        exact ⟨this, by rw [← heq]; exact hm⟩
      · left; exact ⟨by omega, hm⟩
  · simp

/-- `check_merged` returns for every pair of admitted scenes. -/
theorem check_merged_total (s1 s2 : scene.Scene) (a1 a2 : scene.Admitted)
    (h1 : scene.admit s1 = ok (.Ok a1)) (h2 : scene.admit s2 = ok (.Ok a2)) :
    ∃ v, snap.check_merged a1 a2 = ok v := by
  obtain ⟨v, hv, _⟩ := returns (check_merged_spec s1 s2 a1 a2 h1 h2)
  exact ⟨v, hv⟩

/-- Soundness of `check_merged`: if it returns `[]` on equal-length admitted scenes, every
unexcused foreign `(Box|Label, Box|Label)` pair `(i, j)` (`i < j`) that was parted (or both
`Label`) in `before` stays parted (`gap_x > 0 ∨ gap_y > 0`, hence `!intersects`) in `on_grid`. -/
theorem check_merged_sound (s1 s2 : scene.Scene) (a1 a2 : scene.Admitted)
    (v : alloc.vec.Vec (Usize × Usize))
    (h1 : scene.admit s1 = ok (.Ok a1)) (h2 : scene.admit s2 = ok (.Ok a2))
    (hc : snap.check_merged a1 a2 = ok v) (hempty : v.val = [])
    (hlen : s1.items.val.length = s2.items.val.length)
    (i j : Nat) (hij : i < j) (a b sa sb : scene.Item)
    (ha : s1.items.val[i]? = some a) (hb : s1.items.val[j]? = some b)
    (hsa : s2.items.val[i]? = some sa) (hsb : s2.items.val[j]? = some sb)
    (hwas : WasApart a b) (hmust : MustPart s1 i a j b) (hallow : ¬PairExcused s1 i j) :
    ¬Contact sa.rect sb.rect ∧ ¬Meet sa.rect sb.rect := by
  obtain ⟨v', hv', _, hmem⟩ := returns (check_merged_spec s1 s2 a1 a2 h1 h2)
  obtain rfl : v = v' := by simpa using hc.symm.trans hv'
  have hmax : s1.items.val.length ≤ Usize.max := by scalar_tac
  have hbits : Usize.max < 2 ^ UScalarTy.Usize.numBits := by scalar_tac
  have hi : i < s1.items.val.length := (List.getElem?_eq_some_iff.mp ha).1
  have hj : j < s1.items.val.length := (List.getElem?_eq_some_iff.mp hb).1
  let iu : Usize := UScalar.ofNatCore i (by omega)
  let ju : Usize := UScalar.ofNatCore j (by omega)
  have hnc : ¬Contact sa.rect sb.rect := by
    intro hcont
    have hin : (iu, ju) ∈ v.val := (hmem (iu, ju)).mpr ⟨hlen, hij, a, b, sa, sb, ha, hb, hsa, hsb,
      hwas, hcont, hmust, hallow⟩
    rw [hempty] at hin
    cases hin
  refine ⟨hnc, fun hmeet => hnc ?_⟩
  obtain ⟨x, y, hx1, hx2⟩ := hmeet
  unfold Mem at hx1 hx2
  exact ⟨by omega, by omega, by omega, by omega⟩

/-- Exactness of `check_merged`: every returned pair is a real unexcused foreign merge, no pair
is reported twice, and returning `[]` is exact. -/
theorem check_merged_exact (s1 s2 : scene.Scene) (a1 a2 : scene.Admitted)
    (v : alloc.vec.Vec (Usize × Usize))
    (h1 : scene.admit s1 = ok (.Ok a1)) (h2 : scene.admit s2 = ok (.Ok a2))
    (hc : snap.check_merged a1 a2 = ok v) :
    v.val.Nodup ∧
    (∀ p ∈ v.val, s1.items.val.length = s2.items.val.length ∧
      MergedPair s1 s2 p.1.val p.2.val) ∧
    (v.val = [] ↔ ∀ i j, s1.items.val.length = s2.items.val.length → ¬MergedPair s1 s2 i j) := by
  obtain ⟨v', hv', hnd, hmem⟩ := returns (check_merged_spec s1 s2 a1 a2 h1 h2)
  obtain rfl : v = v' := by simpa using hc.symm.trans hv'
  refine ⟨hnd, fun p hp => (hmem p).mp hp, ?_⟩
  constructor
  · intro hempty i j hlen hm
    have hmax : s1.items.val.length ≤ Usize.max := by scalar_tac
    have hbits : Usize.max < 2 ^ UScalarTy.Usize.numBits := by scalar_tac
    have hm' := hm
    obtain ⟨_, _, _, _, _, ha, hb, _⟩ := hm'
    have hi : i < s1.items.val.length := (List.getElem?_eq_some_iff.mp ha).1
    have hj : j < s1.items.val.length := (List.getElem?_eq_some_iff.mp hb).1
    let iu : Usize := UScalar.ofNatCore i (by omega)
    let ju : Usize := UScalar.ofNatCore j (by omega)
    have hin : (iu, ju) ∈ v.val := (hmem (iu, ju)).mpr ⟨hlen, hm⟩
    rw [hempty] at hin
    cases hin
  · intro hnone
    cases hv : v.val with
    | nil => rfl
    | cons p ps =>
      have hp : p ∈ v.val := by rw [hv]; exact List.mem_cons_self
      obtain ⟨hlen, hm⟩ := (hmem p).mp hp
      exact absurd hm (hnone p.1.val p.2.val hlen)

end Tympan.Kernel
