import Proofs.ExactStroke

/-!
# No subject is found twice (T1c)

Each rule function appends findings with different subjects. `Keyed` says that of one call: the
findings appended are pairwise different in rule and indexes, and each satisfies `K`, which pins
down enough of its indexes that the findings of different turns differ too.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- What one call appends: at most `m` findings, no two about the same, each satisfying `K`. -/
def Keyed (m : Nat) (K : scene.Finding → Prop) (out r : List scene.Finding) : Prop :=
  ∃ ys, r = out ++ ys ∧ ys.length ≤ m ∧ (ys.map subjectOf).Nodup ∧ ∀ f ∈ ys, K f

theorem Keyed.refl (m : Nat) (K : scene.Finding → Prop) (out : List scene.Finding) :
    Keyed m K out out :=
  ⟨[], by simp, by simp, by simp, by simp⟩

theorem Keyed.push {K : scene.Finding → Prop} {out r : List scene.Finding} {g : scene.Finding}
    (hr : r = out ++ [g]) (hg : K g) : Keyed 1 K out r :=
  ⟨[g], hr, by simp, by simp, by simpa using hg⟩

theorem Keyed.mono {m m' : Nat} {K K' : scene.Finding → Prop} {out r : List scene.Finding}
    (h : Keyed m K out r) (hm : m ≤ m') (hk : ∀ f, K f → K' f) : Keyed m' K' out r := by
  obtain ⟨ys, e, l, n, a⟩ := h
  exact ⟨ys, e, by omega, n, fun f hf => hk f (a f hf)⟩

theorem Keyed.length_le {m : Nat} {K : scene.Finding → Prop} {out r : List scene.Finding}
    (h : Keyed m K out r) : r.length ≤ out.length + m := by
  obtain ⟨ys, rfl, l, _⟩ := h
  simp; omega

theorem Keyed.append {m m' : Nat} {K K' : scene.Finding → Prop} {a b c : List scene.Finding}
    (h : Keyed m K a b) (h' : Keyed m' K' b c)
    (apart : ∀ f g, K f → K' g → subjectOf f ≠ subjectOf g) :
    Keyed (m + m') (fun f => K f ∨ K' f) a c := by
  obtain ⟨ys, rfl, l, n, k⟩ := h
  obtain ⟨zs, rfl, l', n', k'⟩ := h'
  refine ⟨ys ++ zs, by simp, by simp; omega, ?_, fun f hf => ?_⟩
  · rw [List.map_append]
    refine List.nodup_append.mpr ⟨n, n', fun x hx y hy e => ?_⟩
    obtain ⟨f, hf, rfl⟩ := List.mem_map.mp hx
    obtain ⟨g, hg, rfl⟩ := List.mem_map.mp hy
    exact apart f g (k f hf) (k' g hg) e
  · exact (List.mem_append.mp hf).imp (k f) (k' f)

/-! ## Rules in the order of the report -/

/-- A rule's place in the order in which `check` runs the rules. -/
def rank : scene.Rule → Nat
  | .OutsideCanvas => 0
  | .OutsideParent => 1
  | .BoxOverlap => 2
  | .LabelOverflow => 3
  | .LabelCollision => 4
  | .EdgeThroughBox => 5
  | .EdgeOverlap => 6
  | .EdgeOverLabel => 7
  | .RouteBroken => 8
  | .StrokeOutsideCanvas => 9
  | .StrokeOutsideParent => 10
  | .LabelOnStroke => 11
  | .StrokeThroughBox => 12
  | .StrokeBroken => 13
  | .CurveThroughBox => 14
  | .CurveOverRoute => 15
  | .CurveOverLabel => 16
  | .CurvesMeet => 17
  | .RouteOffOutline => 18
  | .CurveBroken => 19
  | .ShapeOverflow => 20
  | .UnusedAllow => 21

/-- What two runs over different ranges of rules append differs. -/
theorem Keyed.trans {m m' lo mid hi : Nat} {a b c : List scene.Finding}
    (h : Keyed m (fun f => lo ≤ rank f.rule ∧ rank f.rule < mid) a b)
    (h' : Keyed m' (fun f => mid ≤ rank f.rule ∧ rank f.rule < hi) b c)
    (l : lo ≤ mid) (u : mid ≤ hi) :
    Keyed (m + m') (fun f => lo ≤ rank f.rule ∧ rank f.rule < hi) a c := by
  have apart : ∀ f g : scene.Finding, (lo ≤ rank f.rule ∧ rank f.rule < mid) →
      (mid ≤ rank g.rule ∧ rank g.rule < hi) → subjectOf f ≠ subjectOf g := by
    intro f g x y e
    have same : f.rule = g.rule := congrArg (·.1) e
    rw [same] at x
    omega
  exact (h.append h' apart).mono le_rfl (fun f o => by omega)

/-- The end of a turn: what the turn appended, then the next index. -/
theorem keyed_tail (part : Result (alloc.vec.Vec scene.Finding)) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) (n m : Nat) (K : scene.Finding → Prop) (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => Keyed m K o.val r.val ⦄) :
    (do
      let o' ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (o', i') : ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Keyed m K o.val o'.val ⦄ := by
  apply WP.spec_bind h
  intro o' ho'
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hlt, this, ho'⟩

/-- A loop whose turns append findings that differ, within a turn and between turns. -/
theorem scan_keyed
    (body : alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n m : Nat)
    (K : Nat → scene.Finding → Prop) (hk : k.val ≤ n)
    (room : out.val.length + (n - k.val) * m ≤ Usize.max)
    (sep : ∀ i j f g, K i f → K j g → subjectOf f = subjectOf g → i = j)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), k.val ≤ i.val → i.val ≤ n →
      (i.val < n → o.val.length + m ≤ Usize.max) →
      body o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Keyed m (K i.val) o.val o'.val ⦄) :
    loop (fun (o, i) => body o i) (out, k)
      ⦃ r => Keyed ((n - k.val) * m) (fun f => ∃ i, k.val ≤ i ∧ i < n ∧ K i f)
        out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize) => n - p.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
      k.val ≤ p.2.val ∧ p.2.val ≤ n ∧
        Keyed ((p.2.val - k.val) * m) (fun f => ∃ i, k.val ≤ i ∧ i < p.2.val ∧ K i f)
          out.val p.1.val)
  · rintro ⟨o, i⟩ ⟨h1, h2, h3⟩
    dsimp only at h1 h2 h3 ⊢
    have hroom : i.val < n → o.val.length + m ≤ Usize.max := by
      intro hi
      have hl := h3.length_le
      have : (i.val - k.val) * m + m ≤ (n - k.val) * m := by
        rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
      omega
    apply WP.spec_mono (turn o i h1 h2 hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have : i.val = n := by omega
      rw [this] at h3
      exact h3
    | cont p =>
      obtain ⟨o', i'⟩ := p
      obtain ⟨hi, hi', step⟩ := hr
      dsimp only
      refine ⟨⟨by omega, by omega, ?_⟩, by omega⟩
      have apart : ∀ f g, (∃ j, k.val ≤ j ∧ j < i.val ∧ K j f) → K i.val g →
          subjectOf f ≠ subjectOf g := by
        rintro f g ⟨j, _, hj, kf⟩ kg e
        have := sep j i.val f g kf kg e
        omega
      refine (h3.append step apart).mono ?_ ?_
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        rw [this, Nat.succ_mul]
      · rintro f (⟨j, a, b, c⟩ | c)
        · exact ⟨j, a, by omega, c⟩
        · exact ⟨i.val, h1, by omega, c⟩
  · exact ⟨le_rfl, hk, Keyed.refl _ _ _⟩

/-- `keyed_tail` for a loop that also carries a value it never changes. -/
theorem keyed_tail_carry {C : Type} (c : C) (part : Result (C × alloc.vec.Vec scene.Finding))
    (o : alloc.vec.Vec scene.Finding) (i : Usize) (n m : Nat) (K : scene.Finding → Prop)
    (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => r.1 = c ∧ Keyed m K o.val r.2.val ⦄) :
    (do
      let (c', o') ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (c', o', i') :
        ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') =>
          c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Keyed m K o.val o'.val ⦄ := by
  apply WP.spec_bind h
  rintro ⟨c', o'⟩ ⟨hc, ho'⟩
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hc, hlt, this, ho'⟩

/-- `scan_keyed` for a loop that also carries a value it never changes. -/
theorem scan_keyed_carry {C : Type} (c : C)
    (body : C → alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n m : Nat)
    (K : Nat → scene.Finding → Prop) (hk : k.val ≤ n)
    (room : out.val.length + (n - k.val) * m ≤ Usize.max)
    (sep : ∀ i j f g, K i f → K j g → subjectOf f = subjectOf g → i = j)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), k.val ≤ i.val → i.val ≤ n →
      (i.val < n → o.val.length + m ≤ Usize.max) →
      body c o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') =>
          c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Keyed m (K i.val) o.val o'.val ⦄) :
    loop (fun (c, o, i) => body c o i) (c, out, k)
      ⦃ r => Keyed ((n - k.val) * m) (fun f => ∃ i, k.val ≤ i ∧ i < n ∧ K i f)
        out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => n - p.2.2.val)
    (inv := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => p.1 = c ∧
      k.val ≤ p.2.2.val ∧ p.2.2.val ≤ n ∧
        Keyed ((p.2.2.val - k.val) * m) (fun f => ∃ i, k.val ≤ i ∧ i < p.2.2.val ∧ K i f)
          out.val p.2.1.val)
  · rintro ⟨c1, o, i⟩ ⟨hc, h1, h2, h3⟩
    dsimp only at hc h1 h2 h3 ⊢
    subst c1
    have hroom : i.val < n → o.val.length + m ≤ Usize.max := by
      intro hi
      have hl := h3.length_le
      have : (i.val - k.val) * m + m ≤ (n - k.val) * m := by
        rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
      omega
    apply WP.spec_mono (turn o i h1 h2 hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have : i.val = n := by omega
      rw [this] at h3
      exact h3
    | cont p =>
      obtain ⟨c', o', i'⟩ := p
      obtain ⟨hc', hi, hi', step⟩ := hr
      dsimp only
      refine ⟨⟨hc', by omega, by omega, ?_⟩, by omega⟩
      have apart : ∀ f g, (∃ j, k.val ≤ j ∧ j < i.val ∧ K j f) → K i.val g →
          subjectOf f ≠ subjectOf g := by
        rintro f g ⟨j, _, hj, kf⟩ kg e
        have := sep j i.val f g kf kg e
        omega
      refine (h3.append step apart).mono ?_ ?_
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        rw [this, Nat.succ_mul]
      · rintro f (⟨j, a, b, c⟩ | c)
        · exact ⟨j, a, by omega, c⟩
        · exact ⟨i.val, h1, by omega, c⟩
  · exact ⟨rfl, le_rfl, hk, Keyed.refl _ _ _⟩

/-! ## The helpers that push one finding -/

/-- The finding has this rule and these indexes. -/
def At (rule : scene.Rule) (a : Usize) (b : Option Usize) (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = a ∧ f.b = b

theorem require_inside_once (rule : scene.Rule) (a : Usize) (b : Option Usize)
    (outer inner : geom.Rect) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) :
    check.require_inside rule a b outer inner out
      ⦃ r => Keyed 1 (At rule a b) out.val r.val ⦄ := by
  unfold check.require_inside
  obtain ⟨c, hc, _⟩ := returns (contains_spec outer inner)
  simp only [hc, Std.bind_ok]
  split
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _
  · apply WP.spec_bind (excess_total _ _ _ _)
    intro dx _
    apply WP.spec_bind (excess_total _ _ _ _)
    intro dy _
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    exact Keyed.push hr ⟨rfl, rfl, rfl⟩

theorem require_apart_once (c : I32) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.require_apart c i j a b out
      ⦃ r => Keyed 1 (At .BoxOverlap i (some j)) out.val r.val ⦄ := by
  unfold check.require_apart
  apply WP.spec_bind (gap_x_spec a b)
  intro gx _
  apply WP.spec_bind (gap_y_spec a b)
  intro gy _
  split
  · split
    · simp only [lift, Std.bind_ok]
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      exact Keyed.push hr ⟨rfl, rfl, rfl⟩
    · simp only [WP.spec_ok]; exact Keyed.refl _ _ _
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

theorem require_clear_once (rule : scene.Rule) (least : I32) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_clear rule least i j a b out
      ⦃ r => Keyed 1 (At rule i (some j)) out.val r.val ⦄ := by
  unfold route.require_clear
  apply WP.spec_bind (gap_x_spec a b)
  intro gx _
  apply WP.spec_bind (gap_y_spec a b)
  intro gy _
  obtain ⟨m, hm, _⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, _⟩ := returns (has_area_spec b)
  simp only [hm, hn, Std.bind_ok, lift]
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Keyed 1 (At rule i (some j)) out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  cases m with
  | false => exact quiet
  | true =>
    cases n with
    | false => exact quiet
    | true =>
      simp only [ite_true]
      split
      swap
      · exact quiet
      split
      swap
      · exact quiet
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      exact Keyed.push hr ⟨rfl, rfl, rfl⟩

theorem require_separated_once (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_separated rule i j a b out
      ⦃ r => Keyed 1 (At rule i (some j)) out.val r.val ⦄ := by
  unfold route.require_separated
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro _ _
  split
  swap
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro _ _
  split
  swap
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  apply WP.spec_bind (intersection_spec a b)
  intro o _
  apply WP.spec_bind (Pₘ := fun _ : I32 × I32 => True)
  · cases o with
    | none => simp [WP.spec_ok]
    | some c =>
      apply WP.spec_bind (width_spec c)
      intro _ _
      apply WP.spec_bind (height_spec c)
      intro _ _
      simp [WP.spec_ok]
  rintro ⟨dx, dy⟩ _
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  exact Keyed.push hr ⟨rfl, rfl, rfl⟩

theorem require_disjoint_once (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_disjoint rule i j a b out
      ⦃ r => Keyed 1 (At rule i (some j)) out.val r.val ⦄ := by
  unfold route.require_disjoint
  apply WP.spec_bind (intersection_spec a b)
  intro o _
  cases o with
  | none => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  | some c =>
    apply WP.spec_bind (width_spec c)
    intro dx _
    apply WP.spec_bind (height_spec c)
    intro dy _
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    exact Keyed.push hr ⟨rfl, rfl, rfl⟩

theorem push_broken_once (a : Usize) (b : Option Usize) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) :
    (do
      let f ← route.chain.broken a b
      alloc.vec.Vec.push out f)
      ⦃ r => Keyed 1 (At .RouteBroken a b) out.val r.val ⦄ := by
  unfold route.chain.broken
  simp only [Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  exact Keyed.push hr ⟨rfl, rfl, rfl⟩

/-! ## Telling turns apart -/

/-- The rule, and the first index. -/
def First (rule : scene.Rule) (i : Nat) (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a.val = i

/-- The rule, and both indexes. -/
def Both (rule : scene.Rule) (a : Usize) (j : Nat) (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = a ∧ f.b.map (·.val) = some j

theorem first_sep (rule : scene.Rule) (i j : Nat) (f g : scene.Finding) (h : First rule i f)
    (k : First rule j g) (e : subjectOf f = subjectOf g) : i = j := by
  have := congrArg (·.2.1) e
  simp only [subjectOf] at this
  exact h.2.symm.trans (this.trans k.2)

theorem both_sep (rule : scene.Rule) (a : Usize) (i j : Nat) (f g : scene.Finding)
    (h : Both rule a i f) (k : Both rule a j g) (e : subjectOf f = subjectOf g) : i = j := by
  have := congrArg (·.2.2) e
  simp only [subjectOf] at this
  rw [h.2.2, k.2.2] at this
  exact Option.some.inj this

/-! ## Boxes and labels -/

theorem outside_canvas_once (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_canvas s out
      ⦃ r => Keyed s.items.val.length (fun f => 0 ≤ rank f.rule ∧ rank f.rule < 1)
        out.val r.val ⦄ := by
  unfold check.outside_canvas check.outside_canvas_loop
  refine WP.spec_mono (scan_keyed (check.outside_canvas_loop.body s) out 0#usize
    s.items.val.length 1 (First .OutsideCanvas) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold check.outside_canvas_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  apply WP.spec_bind (room_spec it)
  rintro _ rfl
  exact WP.spec_mono (require_inside_once _ _ _ _ _ _ (ho hlt))
    (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, by rw [h.2.1]⟩))

theorem inside_parent_once (s : scene.Scene) (i : Usize) (it : scene.Item)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.inside_parent s i it out
      ⦃ r => Keyed 1 (First .OutsideParent i.val) out.val r.val ⦄ := by
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Keyed 1 (First .OutsideParent i.val) out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  have child :
      (match it.parent with
        | none => ok out
        | some p => do
          let s1 := alloc.vec.Vec.deref s.items
          let o ← core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice scene.Item) s1 p
          match o with
          | none => ok out
          | some parent => do
            let r ← check.room it
            check.require_inside scene.Rule.OutsideParent i it.parent parent.slot r out)
      ⦃ r => Keyed 1 (First .OutsideParent i.val) out.val r.val ⦄ := by
    cases it.parent with
    | none => exact quiet
    | some p =>
      simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
      cases s.items.val[p.val]? with
      | none => exact quiet
      | some parent =>
        apply WP.spec_bind (room_spec it)
        rintro _ rfl
        exact WP.spec_mono (require_inside_once _ _ _ _ _ _ room)
          (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, by rw [h.2.1]⟩))
  unfold check.inside_parent
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact child
  · obtain ⟨c, hc, _⟩ := returns (role_eq_spec it.role .Label)
    simp only [hc, Std.bind_ok]
    split
    · exact child
    · exact quiet

theorem outside_parent_once (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_parent s out
      ⦃ r => Keyed s.items.val.length (fun f => 1 ≤ rank f.rule ∧ rank f.rule < 2)
        out.val r.val ⦄ := by
  unfold check.outside_parent check.outside_parent_loop
  refine WP.spec_mono (scan_keyed (check.outside_parent_loop.body s) out 0#usize
    s.items.val.length 1 (First .OutsideParent) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold check.outside_parent_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  exact inside_parent_once s i it o (ho hlt)

theorem overlaps_of_once (s : scene.Scene) (w : WellFormed s) (i : Usize) (rect : geom.Rect)
    (hi : i.val < s.items.val.length) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.overlaps_of s i rect out
      ⦃ r => Keyed s.items.val.length (First .BoxOverlap i.val) out.val r.val ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold check.overlaps_of check.overlaps_of_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_keyed (check.overlaps_of_loop.body s i rect) out k
    s.items.val.length 1 (Both .BoxOverlap i) (by omega) (by omega) (both_sep _ _) ?_)
    (fun r hr => hr.mono (by omega) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold check.overlaps_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec other.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · obtain ⟨c, hc, _⟩ := returns (is_ancestor_spec s parents i j)
    simp only [hc, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Keyed.refl _ _ _
    · exact WP.spec_mono (require_apart_once _ _ _ _ _ _ (ho hlt))
        (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩))
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

theorem box_overlap_once (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.box_overlap s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 2 ≤ rank f.rule ∧ rank f.rule < 3) out.val r.val ⦄ := by
  unfold check.box_overlap check.box_overlap_loop
  refine WP.spec_mono (scan_keyed (check.box_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .BoxOverlap) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold check.box_overlap_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact overlaps_of_once s w i it.rect hlt o (ho hlt)
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

theorem label_overflow_once (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.label_overflow s out
      ⦃ r => Keyed s.items.val.length (fun f => 3 ≤ rank f.rule ∧ rank f.rule < 4)
        out.val r.val ⦄ := by
  unfold check.label_overflow check.label_overflow_loop
  refine WP.spec_mono (scan_keyed (check.label_overflow_loop.body s) out 0#usize
    s.items.val.length 1 (First .LabelOverflow) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold check.label_overflow_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · exact WP.spec_mono (require_inside_once _ _ _ _ _ _ (ho hlt))
      (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, by rw [h.2.1]⟩))
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

theorem collisions_of_once (s : scene.Scene) (w : WellFormed s) (i : Usize) (label : geom.Rect)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.collisions_of s i label out
      ⦃ r => Keyed s.items.val.length (First .LabelCollision i.val) out.val r.val ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  unfold check.collisions_of check.collisions_of_loop
  refine WP.spec_mono (scan_keyed (check.collisions_of_loop.body s i label) out 0#usize
    s.items.val.length 1 (Both .LabelCollision i) (by simp) (by simpa using room)
    (both_sep _ _) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold check.collisions_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (obstructs_spec s parents i j other.role)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec other)
    rintro _ rfl
    apply WP.spec_bind (intersection_spec label (roomOf other))
    intro common _
    cases common with
    | none => simp only [WP.spec_ok]; exact Keyed.refl _ _ _
    | some c =>
      apply WP.spec_bind (width_spec c)
      intro dx _
      apply WP.spec_bind (height_spec c)
      intro dy _
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by have := ho hlt; omega))
      intro r hr
      exact Keyed.push hr ⟨rfl, rfl, rfl⟩
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

theorem label_collision_once (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.label_collision s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 4 ≤ rank f.rule ∧ rank f.rule < 5) out.val r.val ⦄ := by
  unfold check.label_collision check.label_collision_loop
  refine WP.spec_mono (scan_keyed (check.label_collision_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .LabelCollision) (by simp)
    (by simpa using room) (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold check.label_collision_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec it)
    rintro _ rfl
    exact collisions_of_once s w i (roomOf it) o (ho hlt)
  · simp only [WP.spec_ok]; exact Keyed.refl _ _ _

/-! ## Routes -/

theorem box_met_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (j : Usize) (other : scene.Item)
    (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.box_met s (i, item) edge (j, other) out
      ⦃ r => Keyed 1 (At .EdgeThroughBox i (some j)) out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have rr := (w.items _ _ hother).rectInRange
  have rs := (w.items _ _ hother).slotInRange
  have inRun : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  unfold route.box_met
  obtain ⟨x, hx, _⟩ := returns (holds_an_end_spec s hs j edge)
  obtain ⟨y, hy, _⟩ := returns (role_eq_spec item.role .Segment)
  change (do
    let b ← route.holds_an_end s j edge
    if b = true then do
        let b1 ← scene.Role.Insts.CoreCmpPartialEqRole.eq item.role scene.Role.Segment
        if b1 = true then do
            let o ← route.run_along item.rect other.rect other.slot
            match o with
              | none => ok out
              | some side =>
                route.require_clear scene.Rule.EdgeThroughBox INK_GAP i j item.rect side out
          else ok out
      else do
        let least ← route.least_from_box i item.role edge j
        route.require_clear scene.Rule.EdgeThroughBox least i j item.rect other.rect out)
    ⦃ r => Keyed 1 (At .EdgeThroughBox i (some j)) out.val r.val ⦄
  simp only [hx, Std.bind_ok]
  split
  · simp only [hy, Std.bind_ok]
    split
    · obtain ⟨o, ho, _⟩ := returns (run_along_spec item.rect other.rect other.slot ri rr rs)
      simp only [ho, Std.bind_ok]
      cases o with
      | none => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
      | some side => exact require_clear_once _ _ _ _ _ _ _ room
    · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  · apply WP.spec_bind (least_from_box_spec s i item.role edge j inRun)
    intro least _
    exact require_clear_once _ _ _ _ _ _ _ room

theorem boxes_met_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.boxes_met s i item edge out
      ⦃ r => Keyed s.items.val.length (First .EdgeThroughBox i.val) out.val r.val ⦄ := by
  unfold route.boxes_met route.boxes_met_loop
  refine WP.spec_mono (scan_keyed (route.boxes_met_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (Both .EdgeThroughBox i) (by simp) (by simpa using room)
    (both_sep _ _) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold route.boxes_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec other.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact WP.spec_mono (box_met_once s w hs i item hit edge hedge j other hother o (ho hlt))
      (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩))
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem edge_through_box_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_through_box s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 5 ≤ rank f.rule ∧ rank f.rule < 6) out.val r.val ⦄ := by
  unfold route.edge_through_box route.edge_through_box_loop
  refine WP.spec_mono (scan_keyed (route.edge_through_box_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .EdgeThroughBox) (by simp)
    (by simpa using room) (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold route.edge_through_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_spec it.role)
  obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
  simp only [hb, he, Std.bind_ok]
  split
  · cases e with
    | none => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
    | some edge => exact boxes_met_once s w hs i it hit edge he'.symm o (ho hlt)
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem overlapped_after_once (s : scene.Scene) (w : WellFormed s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.overlap.overlapped_after s i item out
      ⦃ r => Keyed s.items.val.length (First .EdgeOverlap i.val) out.val r.val ⦄ := by
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have ri := (w.items _ _ hit).rectInRange
  unfold route.overlap.overlapped_after route.overlap.overlapped_after_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_keyed_carry item (route.overlap.overlapped_after_loop.body s i) out k
    s.items.val.length 1 (Both .EdgeOverlap i) (by omega) (by omega) (both_sep _ _) ?_)
    (fun r hr => hr.mono (by omega) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold route.overlap.overlapped_after_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail_carry item _ _ _ _ _ _ hlt hmax
  have ro := (w.items _ _ hother).rectInRange
  have quiet : (ok (item, o) : Result (scene.Item × alloc.vec.Vec scene.Finding))
      ⦃ r => r.1 = item ∧ Keyed 1 (Both .EdgeOverlap i j.val) o.val r.2.val ⦄ :=
    (WP.spec_ok _).mpr ⟨rfl, Keyed.refl _ _ _⟩
  obtain ⟨b, hb, _⟩ := returns (painted_spec other.role)
  obtain ⟨x, hx, _⟩ := returns (same_index_iff other.edge item.edge)
  obtain ⟨y, hy, _⟩ := returns (share_trunk_spec s w i j item other hit hother)
  obtain ⟨z, hz, _⟩ := returns (is_crossing_spec item other ri ro)
  simp only [hb, Std.bind_ok]
  cases b with
  | false => exact quiet
  | true =>
    simp only [ite_true, hx, Std.bind_ok]
    cases x with
    | true => simpa only [ite_true, Std.bind_ok] using quiet
    | false =>
      simp only [Bool.false_eq_true, ite_false, hy, Std.bind_ok]
      cases y with
      | true => simpa only [ite_true, Std.bind_ok] using quiet
      | false =>
        simp only [Bool.false_eq_true, ite_false, hz, Std.bind_ok]
        cases z with
        | true => simpa only [ite_true, Std.bind_ok] using quiet
        | false =>
          simp only [Bool.false_eq_true, ite_false]
          apply WP.spec_bind (require_clear_once _ _ _ _ _ _ o (ho hlt))
          intro r hr
          exact (WP.spec_ok _).mpr
            ⟨rfl, hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩)⟩

theorem edge_overlap_once (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.overlap.edge_overlap s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 6 ≤ rank f.rule ∧ rank f.rule < 7) out.val r.val ⦄ := by
  unfold route.overlap.edge_overlap route.overlap.edge_overlap_loop
  refine WP.spec_mono (scan_keyed (route.overlap.edge_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .EdgeOverlap) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold route.overlap.edge_overlap_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_spec it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact overlapped_after_once s w i it hit o (ho hlt)
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem labels_met_once (s : scene.Scene) (i : Usize) (ink : geom.Rect)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.labels_met s i ink out
      ⦃ r => Keyed s.items.val.length (First .EdgeOverLabel i.val) out.val r.val ⦄ := by
  unfold route.labels_met route.labels_met_loop
  refine WP.spec_mono (scan_keyed (route.labels_met_loop.body s i ink) out 0#usize
    s.items.val.length 1 (Both .EdgeOverLabel i) (by simp) (by simpa using room)
    (both_sep _ _) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold route.labels_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec other.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec other)
    rintro _ rfl
    exact WP.spec_mono (require_clear_once _ _ _ _ _ _ o (ho hlt))
      (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩))
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem edge_over_label_once (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_over_label s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 7 ≤ rank f.rule ∧ rank f.rule < 8) out.val r.val ⦄ := by
  unfold route.edge_over_label route.edge_over_label_loop
  refine WP.spec_mono (scan_keyed (route.edge_over_label_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .EdgeOverLabel) (by simp)
    (by simpa using room) (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold route.edge_over_label_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_spec it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact labels_met_once s i it.rect o (ho hlt)
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem break_between_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.break_between s i item edge j other out
      ⦃ r => Keyed 1 (At .RouteBroken i (some j)) out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have run : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Keyed 1 (At .RouteBroken i (some j)) out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  unfold route.chain.break_between
  simp only [lift, Std.bind_ok]
  cases other.role <;> dsimp only
  case Label => exact quiet
  case Curve => exact quiet
  case Mark => exact quiet
  case Box =>
    obtain ⟨l, hl, _⟩ := returns (last_of_spec s edge run)
    have atFrom : (if i = edge.first then ok (decide (j = edge.«from»)) else ok false)
        ⦃ _ => True ⦄ := by split <;> simp [WP.spec_ok]
    have atTo : (if i = l then ok (decide (j = edge.to)) else ok false)
        ⦃ _ => True ⦄ := by split <;> simp [WP.spec_ok]
    apply WP.spec_bind atFrom
    intro af _
    simp only [hl, Std.bind_ok]
    apply WP.spec_bind atTo
    intro at_ _
    have starts := starts_on_spec s w hs item.rect ri edge run
    have ends := ends_on_spec s w hs item.rect ri edge run
    have first : (if af = true then do
          let b ← route.chain.starts_on s item.rect edge
          ok (item, decide ¬(b = true))
        else ok (item, false)) ⦃ p => p.1 = item ⦄ := by
      split
      · apply WP.spec_bind starts
        intro b _
        simp [WP.spec_ok]
      · simp [WP.spec_ok]
    apply WP.spec_bind first
    rintro ⟨item1, loose⟩ e1
    dsimp only at e1 ⊢
    subst item1
    have second : (if at_ = true then do
          let b ← route.chain.ends_on s item.rect edge
          ok (decide ¬(b = true))
        else ok false) ⦃ _ => True ⦄ := by
      split
      · apply WP.spec_bind ends
        intro b _
        simp [WP.spec_ok]
      · simp [WP.spec_ok]
    apply WP.spec_bind second
    intro loose_end _
    split
    · exact push_broken_once i (some j) out room
    split
    · exact push_broken_once i (some j) out room
    exact quiet
  case Segment =>
    obtain ⟨b, hb, _⟩ := returns (same_index_iff other.edge item.edge)
    obtain ⟨c, hc, _⟩ := returns (join_spec item.rect other.rect ri ro)
    simp only [hb, hc, Std.bind_ok]
    cases b with
    | false =>
      simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
      exact quiet
    | true =>
      have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
        have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
        have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
        rw [sat_add_val]; have : (1#usize).val = 1 := by simp
        omega
      have eqj : (j = core.num.Usize.saturating_add i 1#usize) ↔ j.val = i.val + 1 := by
        rw [← next]; constructor <;> intro t <;> scalar_tac
      have gtj : (j > core.num.Usize.saturating_add i 1#usize) ↔ i.val + 1 < j.val := by
        rw [← next]; constructor <;> intro t <;> scalar_tac
      simp only [ite_true, eqj, gtj]
      by_cases h1 : j.val = i.val + 1
      · have h2 : ¬i.val + 1 < j.val := by omega
        simp only [if_pos h1, if_neg h2]
        cases c with
        | true =>
          simp only [ite_true, Std.bind_ok, lt_irrefl, ite_false]
          exact quiet
        | false =>
          simp only [Bool.false_eq_true, ite_false, lt_irrefl]
          exact WP.spec_bind (push_broken_once i (some j) out room)
            (fun r hr => (WP.spec_ok _).mpr hr)
      · simp only [if_neg h1, Std.bind_ok]
        by_cases h2 : i.val + 1 < j.val
        · simp only [if_pos h2]
          exact require_disjoint_once _ i j _ _ out room
        · simp only [if_neg h2]
          exact quiet

theorem breaks_of_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.breaks_of s i item edge out
      ⦃ r => Keyed s.items.val.length (First .RouteBroken i.val) out.val r.val ⦄ := by
  unfold route.chain.breaks_of route.chain.breaks_of_loop
  refine WP.spec_mono (scan_keyed (route.chain.breaks_of_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (Both .RouteBroken i) (by simp) (by simpa using room)
    (both_sep _ _) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold route.chain.breaks_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  exact WP.spec_mono (break_between_once s w hs i item hit edge hedge j other hother o (ho hlt))
    (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩))

theorem loose_mark_once (s : scene.Scene) (i : Usize) (ink : geom.Rect) (edge : scene.Edge)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.loose_mark s i ink edge out
      ⦃ r => Keyed 1 (First .RouteBroken i.val) out.val r.val ⦄ := by
  unfold route.chain.loose_mark route.chain.loose_mark_loop
  simp only [lift, Std.bind_ok]
  generalize core.num.Usize.saturating_add edge.first edge.count = last
  apply loop.spec_decr_nat (measure := fun k : Usize => last.val - k.val)
    (inv := fun _ : Usize => True)
  · intro k _
    unfold route.chain.loose_mark_loop.body
    split
    swap
    · have push := push_broken_once i none out room
      unfold route.chain.broken at push ⊢
      simp only [Std.bind_ok] at push ⊢
      exact WP.spec_bind push (fun r hr => (WP.spec_ok _).mpr
        (hr.mono le_rfl (fun f h => ⟨h.1, by rw [h.2.1]⟩)))
    have below : k.val < last.val := by scalar_tac
    have next : (do
          let s2 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont s2 : ControlFlow Usize (alloc.vec.Vec scene.Finding)))
          ⦃ r => match r with
            | .done y => Keyed 1 (First .RouteBroken i.val) out.val y.val
            | .cont k' => True ∧ last.val - k'.val < last.val - k.val ⦄ := by
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      exact (WP.spec_ok _).mpr ⟨trivial, by omega⟩
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
    cases s.items.val[k.val]? with
    | none =>
      dsimp only
      refine WP.spec_mono next (fun r hr => ?_)
      cases r <;> exact hr
    | some segment =>
      obtain ⟨b, hb, _⟩ := returns (intersects_iff ink segment.rect)
      simp only [hb, Std.bind_ok]
      split
      · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
      · exact WP.spec_mono next (fun r hr => by cases r <;> exact hr)
  · trivial

theorem mark_break_between_once (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (edge : scene.Edge) (g : GoodEdge s edge)
    (lo hi : Usize) (hlo : lo.val + 1 ≤ Usize.max)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.mark_break_between s (i, item) edge (lo, hi) (j, other) out
      ⦃ r => Keyed 1 (At .RouteBroken i (some j)) out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Keyed 1 (At .RouteBroken i (some j)) out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  unfold route.chain.mark_break_between
  apply WP.spec_bind (same_index_iff other.edge item.edge)
  intro b _
  cases b with
  | false => simp only [Bool.false_eq_true, ite_false]; exact quiet
  | true =>
    simp only [ite_true]
    cases other.role <;> dsimp only
    case Box => exact quiet
    case Label => exact quiet
    case Curve => exact quiet
    case Segment =>
      apply WP.spec_bind (outside_span_spec j lo hi hlo)
      intro _ _
      split
      · exact require_separated_once _ i j item.rect other.rect ri ro out room
      · exact quiet
    case Mark =>
      split
      swap
      · exact quiet
      obtain ⟨o2, ho2, _⟩ := returns (stands_on_spec s j other edge g)
      simp only [ho2, Std.bind_ok]
      cases o2 with
      | none => exact quiet
      | some p =>
        obtain ⟨lo2, hi2⟩ := p
        dsimp only
        apply WP.spec_bind (marks_must_part_spec s item other edge g ri ro lo hi lo2 hi2)
        intro _ _
        split
        · exact require_separated_once _ i j item.rect other.rect ri ro out room
        · exact quiet

theorem own_mark_breaks_once (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (edge : scene.Edge) (g : GoodEdge s edge)
    (lo hi : Usize) (hlo : lo.val + 1 ≤ Usize.max)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.own_mark_breaks s i item edge (lo, hi) out
      ⦃ r => Keyed s.items.val.length (First .RouteBroken i.val) out.val r.val ⦄ := by
  unfold route.chain.own_mark_breaks route.chain.own_mark_breaks_loop
  refine WP.spec_mono (scan_keyed (route.chain.own_mark_breaks_loop.body s i item edge (lo, hi)) out 0#usize
    s.items.val.length 1 (Both .RouteBroken i) (by simp) (by simpa using room)
    (both_sep _ _) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => ⟨h.1, by rw [h.2.1]⟩))
  intro o j _ hj ho
  unfold route.chain.own_mark_breaks_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  exact WP.spec_mono (mark_break_between_once s w i item hit edge g lo hi hlo j other hother o
    (ho hlt)) (fun r hr => hr.mono le_rfl (fun f h => ⟨h.1, h.2.1, by rw [h.2.2]; rfl⟩))

theorem route_broken_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.chain.route_broken s out
      ⦃ r => Keyed (s.items.val.length * s.items.val.length)
        (fun f => 8 ≤ rank f.rule ∧ rank f.rule < 9) out.val r.val ⦄ := by
  unfold route.chain.route_broken route.chain.route_broken_loop
  refine WP.spec_mono (scan_keyed (route.chain.route_broken_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (First .RouteBroken) (by simp) (by simpa using room)
    (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold route.chain.route_broken_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  have one : 1 ≤ s.items.val.length := by omega
  obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
  simp only [he, Std.bind_ok]
  cases e with
  | none => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  | some edge =>
    dsimp only
    have g : GoodEdge s edge := good_edge s w it edge he'.symm
    cases hrole : it.role <;> dsimp only
    case Box => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
    case Label => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
    case Curve => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
    case Segment => exact breaks_of_once s w hs i it hit edge he'.symm o (ho hlt)
    case Mark =>
      obtain ⟨o2, ho2, ho2'⟩ := returns (stands_on_spec s i it edge g)
      simp only [ho2, Std.bind_ok]
      cases o2 with
      | none =>
        exact WP.spec_mono (loose_mark_once s i it.rect edge o (by have := ho hlt; omega))
          (fun r hr => hr.mono one (fun f h => h))
      | some p =>
        obtain ⟨lo, hi⟩ := p
        dsimp only
        have hst : StandsOn s i.val it edge lo.val hi.val :=
          (ho2' lo.val hi.val).mpr ⟨lo, hi, rfl, rfl, rfl⟩
        have hlo : lo.val + 1 ≤ Usize.max := by
          rcases hst with ⟨hs', _⟩ | ⟨_, tl, _⟩
          · rw [hrole] at hs'; cases hs'
          · have : lo.val < edge.first.val + edge.count.val := tl.2.1
            have := g.inItems
            omega
        exact own_mark_breaks_once s w i it hit edge g lo hi hlo o (ho hlt)

theorem check_routes_once (a : scene.Admitted) (w : WellFormed a.scene)
    (hs : ParentsEarlier a.scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 5 * (a.scene.items.val.length * a.scene.items.val.length)
      ≤ Usize.max) :
    route.check_routes a out ⦃ r =>
      Keyed (5 * (a.scene.items.val.length * a.scene.items.val.length))
        (fun f => 5 ≤ rank f.rule ∧ rank f.rule < 9) out.val r.val ⦄ := by
  unfold route.check_routes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (edge_through_box_once a.scene w hs out (by omega))
  intro o1 k1
  have l1 := k1.length_le
  apply WP.spec_bind (edge_overlap_once a.scene w o1 (by omega))
  intro o2 k2
  have l2 := k2.length_le
  apply WP.spec_bind (edge_over_label_once a.scene o2 (by omega))
  intro o3 k3
  have l3 := k3.length_le
  apply WP.spec_mono (route_broken_once a.scene w hs o3 (by omega))
  intro r k4
  exact (((k1.trans k2 (by omega) (by omega)).trans k3 (by omega) (by omega)).trans k4
    (by omega) (by omega)).mono (by omega) (fun f h => h)

/-! ## Strokes -/

/-- A pass over the strokes that appends at most one finding a turn, each with a key at least the
first group not yet reported, which it then moves past. -/
theorem group_scan_keyed (n : Nat)
    (body : alloc.vec.Vec scene.Finding → Usize → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
        (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (K : scene.Finding → Prop) (key : scene.Finding → Nat)
    (room : out.val.length + n ≤ Usize.max)
    (sep : ∀ f g, K f → K g → subjectOf f = subjectOf g → key f = key g)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (u k : Usize), k.val ≤ n →
      (k.val < n → o.val.length + 1 ≤ Usize.max) →
      body o u k ⦃ r => match r with
        | .done o' => n ≤ k.val ∧ o' = o
        | .cont (o', u', k') => k.val < n ∧ k'.val = k.val + 1 ∧
            ((o' = o ∧ u' = u) ∨
              ∃ f, o'.val = o.val ++ [f] ∧ K f ∧ u.val ≤ key f ∧ u'.val = key f + 1) ⦄) :
    loop (fun (o, u, k) => body o u k) (out, 0#usize, 0#usize)
      ⦃ r => Keyed n K out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) => n - p.2.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) => p.2.2.val ≤ n ∧
      Keyed p.2.2.val (fun f => K f ∧ key f < p.2.1.val) out.val p.1.val)
  · rintro ⟨o, u, k⟩ ⟨hk, hkeyed⟩
    dsimp only at hk hkeyed ⊢
    have hroom : k.val < n → o.val.length + 1 ≤ Usize.max := by
      intro h
      have := hkeyed.length_le
      omega
    apply WP.spec_mono (turn o u k hk hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨_, rfl⟩ := hr
      exact hkeyed.mono hk (fun f h => h.1)
    | cont p =>
      obtain ⟨o', u', k'⟩ := p
      obtain ⟨hlt, hk', step⟩ := hr
      dsimp only
      refine ⟨⟨by omega, ?_⟩, by omega⟩
      rcases step with ⟨rfl, rfl⟩ | ⟨f, ho', kf, low, hu⟩
      · exact hkeyed.mono (by omega) (fun f h => h)
      · have one : Keyed 1 (fun g => g = f) o.val o'.val := Keyed.push ho' rfl
        have apart : ∀ g h, (K g ∧ key g < u.val) → h = f → subjectOf g ≠ subjectOf h := by
          rintro g h ⟨kg, lt⟩ rfl e
          have := sep g h kg kf e
          omega
        refine (hkeyed.append one apart).mono (by omega) ?_
        rintro g (⟨kg, lt⟩ | rfl)
        · exact ⟨kg, by omega⟩
        · exact ⟨kf, by omega⟩
  · exact ⟨by simp, Keyed.refl _ _ _⟩

/-- Push one finding and move past its group. -/
theorem report_group_once (o : alloc.vec.Vec scene.Finding) (rule : scene.Rule) (a : Usize)
    (b : Option Usize) (g : Usize) (room : o.val.length + 1 ≤ Usize.max) (hg : g.val < 1024) :
    (do
      let f ← stroke.finding rule a b
      let out ← alloc.vec.Vec.push o f
      let u ← lift (core.num.Usize.saturating_add g 1#usize)
      ok (out, u))
      ⦃ r => r.2.val = g.val + 1 ∧ ∃ f, r.1.val = o.val ++ [f] ∧ At rule a b f ⦄ := by
  unfold stroke.finding
  simp only [Std.bind_ok]
  apply WP.spec_bind (alloc.vec.Vec.push_spec _ _ (by omega))
  intro out hout
  apply WP.spec_bind (sat_add_spec g 1#usize)
  intro u hu
  simp only [WP.spec_ok]
  exact ⟨by scalar_tac, _, hout, rfl, rfl, rfl⟩

/-- The end of a turn: what the turn made of the findings, then the next stroke. -/
theorem keyed_stroke_tail (K : scene.Finding → Prop) (key : scene.Finding → Nat) (n : Nat)
    (part : Result (alloc.vec.Vec scene.Finding × Usize))
    (o : alloc.vec.Vec scene.Finding) (u k : Usize) (hlt : k.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => (r.1 = o ∧ r.2 = u) ∨
      ∃ f, r.1.val = o.val ++ [f] ∧ K f ∧ u.val ≤ key f ∧ r.2.val = key f + 1 ⦄) :
    (do
      let (o', u') ← part
      let k' ← lift (core.num.Usize.saturating_add k 1#usize)
      ok (cont (o', u', k') : ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
        (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ k.val ∧ o' = o
        | .cont (o', u', k') => k.val < n ∧ k'.val = k.val + 1 ∧
            ((o' = o ∧ u' = u) ∨
              ∃ f, o'.val = o.val ++ [f] ∧ K f ∧ u.val ≤ key f ∧ u'.val = key f + 1) ⦄ := by
  apply WP.spec_bind h
  rintro ⟨o', u'⟩ h'
  apply WP.spec_bind (sat_add_spec k 1#usize)
  intro k' hk'
  have : k'.val = k.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hlt, this, h'⟩

theorem key_of_first (rule : scene.Rule) (f g : scene.Finding) (_ : f.rule = rule)
    (_ : g.rule = rule) (e : subjectOf f = subjectOf g) : f.a.val = g.a.val :=
  congrArg (·.2.1) e

theorem outside_canvas_strokes_once (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_canvas s out
      ⦃ r => Keyed s.strokes.val.length (fun f => 9 ≤ rank f.rule ∧ rank f.rule < 10)
        out.val r.val ⦄ := by
  unfold stroke.outside_canvas stroke.outside_canvas_loop
  refine WP.spec_mono (group_scan_keyed s.strokes.val.length (stroke.outside_canvas_loop.body s)
    out (fun f => f.rule = .StrokeOutsideCanvas) (fun f => f.a.val) room (key_of_first _) ?_)
    (fun r hr => hr.mono le_rfl (fun f h => by rw [h]; simp [rank]))
  intro o u k hk ho
  unfold stroke.outside_canvas_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply keyed_stroke_tail _ _ _ _ _ _ _ hlt hmax
  split
  · have low : u.val ≤ st.group.val := by scalar_tac
    apply WP.spec_bind (ink_spec st sok.aInRange sok.bInRange sok.halfNonneg sok.halfSmall)
    intro ink _
    obtain ⟨b, hb, _⟩ := returns (contains_spec s.canvas ink)
    simp only [hb, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩
    · refine WP.spec_mono (report_group_once o _ _ _ st.group (ho hlt) sok.group)
        (fun r ⟨hu, f, hf, at_⟩ => Or.inr ⟨f, hf, at_.1, ?_, ?_⟩)
      · rw [at_.2.1]; exact low
      · rw [at_.2.1]; exact hu
  · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩

theorem outside_parent_strokes_once (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_parent s out
      ⦃ r => Keyed s.strokes.val.length (fun f => 10 ≤ rank f.rule ∧ rank f.rule < 11)
        out.val r.val ⦄ := by
  unfold stroke.outside_parent stroke.outside_parent_loop
  refine WP.spec_mono (group_scan_keyed s.strokes.val.length (stroke.outside_parent_loop.body s)
    out (fun f => f.rule = .StrokeOutsideParent) (fun f => f.a.val) room (key_of_first _) ?_)
    (fun r hr => hr.mono le_rfl (fun f h => by rw [h]; simp [rank]))
  intro o u k hk ho
  unfold stroke.outside_parent_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply keyed_stroke_tail _ _ _ _ _ _ _ hlt hmax
  split
  · have low : u.val ≤ st.group.val := by scalar_tac
    obtain ⟨b, hb, _⟩ := returns (held_spec s st sok.aInRange sok.bInRange sok.halfNonneg
      sok.halfSmall)
    simp only [hb, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩
    · refine WP.spec_mono (report_group_once o _ _ _ st.group (ho hlt) sok.group)
        (fun r ⟨hu, f, hf, at_⟩ => Or.inr ⟨f, hf, at_.1, ?_, ?_⟩)
      · rw [at_.2.1]; exact low
      · rw [at_.2.1]; exact hu
  · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩

theorem strokes_on_once (s : scene.Scene) (w : WellFormed s) (i : Usize) (label : geom.Rect)
    (hl : InRange label) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on s i label out
      ⦃ r => Keyed s.strokes.val.length (First .LabelOnStroke i.val) out.val r.val ⦄ := by
  unfold stroke.strokes_on stroke.strokes_on_loop
  refine WP.spec_mono (group_scan_keyed s.strokes.val.length
    (stroke.strokes_on_loop.body s i label) out (First .LabelOnStroke i.val)
    (fun f => (f.b.map (·.val)).getD 0) room
    (fun f g _ _ e => by
      have := congrArg (·.2.2) e
      simp only [subjectOf] at this
      rw [this]) ?_) (fun r hr => hr)
  intro o u k hk ho
  unfold stroke.strokes_on_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply keyed_stroke_tail _ _ _ _ _ _ _ hlt hmax
  split
  · have low : u.val ≤ st.group.val := by scalar_tac
    obtain ⟨b, hb, _⟩ := returns (stroke_meets_iff st label sok.aInRange sok.bInRange hl
      sok.halfNonneg sok.halfSmall)
    simp only [hb, Std.bind_ok]
    split
    · refine WP.spec_mono (report_group_once o _ _ _ st.group (ho hlt) sok.group)
        (fun r ⟨hu, f, hf, at_⟩ => Or.inr ⟨f, hf, ⟨at_.1, by rw [at_.2.1]⟩, ?_, ?_⟩)
      · rw [at_.2.2]; exact low
      · rw [at_.2.2]; exact hu
    · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩
  · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩

theorem on_labels_once (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_labels s out
      ⦃ r => Keyed (s.items.val.length * s.strokes.val.length)
        (fun f => 11 ≤ rank f.rule ∧ rank f.rule < 12) out.val r.val ⦄ := by
  unfold stroke.on_labels stroke.on_labels_loop
  refine WP.spec_mono (scan_keyed (stroke.on_labels_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length (First .LabelOnStroke) (by simp)
    (by simpa using room) (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold stroke.on_labels_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec it)
    rintro _ rfl
    have item := w.items _ _ hit
    exact strokes_on_once s w i (roomOf it)
      (roomOf_inRange item.rectInRange item.slotInRange) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem strokes_on_box_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (boxed : geom.Rect) (hb : InRange boxed) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on_box s i boxed out
      ⦃ r => Keyed s.strokes.val.length (First .StrokeThroughBox i.val) out.val r.val ⦄ := by
  unfold stroke.strokes_on_box stroke.strokes_on_box_loop
  refine WP.spec_mono (group_scan_keyed s.strokes.val.length
    (stroke.strokes_on_box_loop.body s i boxed) out (First .StrokeThroughBox i.val)
    (fun f => (f.b.map (·.val)).getD 0) room
    (fun f g _ _ e => by
      have := congrArg (·.2.2) e
      simp only [subjectOf] at this
      rw [this]) ?_) (fun r hr => hr)
  intro o u k hk ho
  unfold stroke.strokes_on_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply keyed_stroke_tail _ _ _ _ _ _ _ hlt hmax
  split
  · have low : u.val ≤ st.group.val := by scalar_tac
    obtain ⟨bb, hbb, _⟩ := returns (blocks_boxes_spec s w st.group)
    simp only [hbb, Std.bind_ok]
    cases bb with
    | false => simp only [Bool.false_eq_true, ite_false, WP.spec_ok]; exact Or.inl ⟨trivial, trivial⟩
    | true =>
      simp only [ite_true]
      obtain ⟨hh, hhh, _⟩ := returns (holds_stroke_spec s hs i st.parent)
      simp only [hhh, Std.bind_ok]
      cases hh with
      | true => simp only [ite_true, WP.spec_ok]; exact Or.inl ⟨trivial, trivial⟩
      | false =>
        simp only [Bool.false_eq_true, ite_false]
        obtain ⟨cm, hcm, _⟩ := returns (stroke_meets_iff st boxed sok.aInRange sok.bInRange hb
          sok.halfNonneg sok.halfSmall)
        simp only [hcm, Std.bind_ok]
        cases cm with
        | false => simp only [Bool.false_eq_true, ite_false, WP.spec_ok]; exact Or.inl ⟨trivial, trivial⟩
        | true =>
          simp only [ite_true]
          refine WP.spec_mono (report_group_once o _ _ _ st.group (ho hlt) sok.group)
            (fun r ⟨hu, f, hf, at_⟩ => Or.inr ⟨f, hf, ⟨at_.1, by rw [at_.2.1]⟩, ?_, ?_⟩)
          · rw [at_.2.2]; exact low
          · rw [at_.2.2]; exact hu
  · simp only [WP.spec_ok]; exact Or.inl ⟨by simp, by simp⟩

theorem on_boxes_once (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_boxes s out
      ⦃ r => Keyed (s.items.val.length * s.strokes.val.length)
        (fun f => 12 ≤ rank f.rule ∧ rank f.rule < 13) out.val r.val ⦄ := by
  unfold stroke.on_boxes stroke.on_boxes_loop
  refine WP.spec_mono (scan_keyed (stroke.on_boxes_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length (First .StrokeThroughBox) (by simp)
    (by simpa using room) (first_sep _) ?_) (fun r hr => hr.mono (by simp)
      (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o i _ hi ho
  unfold stroke.on_boxes_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · have item := w.items _ _ hit
    exact strokes_on_box_once s w hs i it.rect item.rectInRange o (ho hlt)
  · exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)

theorem broken_arrows_once (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.groups.val.length ≤ Usize.max) :
    stroke.broken_arrows s out
      ⦃ r => Keyed s.groups.val.length
        (fun f => 13 ≤ rank f.rule ∧ rank f.rule < 14) out.val r.val ⦄ := by
  unfold stroke.broken_arrows stroke.broken_arrows_loop
  refine WP.spec_mono (scan_keyed (stroke.broken_arrows_loop.body s) out 0#usize
    s.groups.val.length 1
    (fun k f => f.rule = .StrokeBroken ∧ ∃ entry, s.groups.val[k]? = some entry ∧
      f.a = entry.group) (by simp) (by simpa using room)
    (fun i j f g ⟨_, e1, h1, ha1⟩ ⟨_, e2, h2, ha2⟩ he => by
      have : f.a.val = g.a.val := congrArg (·.2.1) he
      rw [ha1, ha2] at this
      by_contra hne
      rcases Nat.lt_or_gt_of_ne hne with hlt | hlt
      · have := groups_strict w i j e1 e2 hlt h1 h2; omega
      · have := groups_strict w j i e2 e1 hlt h2 h1; omega) ?_)
    (fun r hr => hr.mono (by simp) (fun f ⟨_, _, _, h⟩ => by rw [h.1]; simp [rank]))
  intro o k _ hk ho
  unfold stroke.broken_arrows_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨entry, hentry, hlt, hmax, hget⟩ := group_at s k (by assumption)
  simp only [hget, Std.bind_ok]
  apply keyed_tail _ _ _ _ _ _ hlt hmax
  cases entry.kind with
  | Line => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  | PassBox => exact (WP.spec_ok _).mpr (Keyed.refl _ _ _)
  | Arrow fg tg =>
    obtain ⟨b, hb, _⟩ := returns (arrow_joined_spec s w entry.group fg tg)
    simp only [hb, Std.bind_ok]
    cases b with
    | true => simp only [ite_true, WP.spec_ok]; exact Keyed.refl _ _ _
    | false =>
      simp only [Bool.false_eq_true, ite_false]
      unfold stroke.finding
      simp only [Std.bind_ok]
      apply WP.spec_mono (alloc.vec.Vec.push_spec o _ (by have := ho hlt; omega))
      intro r hr
      exact Keyed.push hr ⟨rfl, entry, hentry, rfl⟩

theorem check_strokes_once (a : scene.Admitted) (w : WellFormed a.scene)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 537003008 ≤ Usize.max) :
    stroke.check_strokes a out
      ⦃ r => Keyed 537003008 (fun f => 9 ≤ rank f.rule ∧ rank f.rule < 14) out.val r.val ⦄ := by
  have hs_p : ParentsEarlier a.scene :=
    fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hn := w.itemCount
  have hs := w.strokeCount
  have hg := w.groupCount
  have product : a.scene.items.val.length * a.scene.strokes.val.length ≤ 268435456 :=
    Nat.mul_le_mul hn hs
  unfold stroke.check_strokes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (outside_canvas_strokes_once a.scene w out (by omega))
  intro o1 k1
  have l1 := k1.length_le
  apply WP.spec_bind (outside_parent_strokes_once a.scene w o1 (by omega))
  intro o2 k2
  have l2 := k2.length_le
  apply WP.spec_bind (on_labels_once a.scene w o2 (by omega))
  intro o3 k3
  have l3 := k3.length_le
  apply WP.spec_bind (on_boxes_once a.scene w hs_p o3 (by omega))
  intro o4 k4
  have l4 := k4.length_le
  apply WP.spec_mono (broken_arrows_once a.scene w o4 (by omega))
  intro r k5
  exact ((((k1.trans k2 (by omega) (by omega)).trans k3 (by omega) (by omega)).trans
    k4 (by omega) (by omega)).trans k5 (by omega) (by omega)).mono (by omega) (fun f h => h)

end Tympan.Kernel
