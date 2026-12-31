import Proofs.CurvesOwn

/-!
# What the pass over the curves reports

`Exactly m K out r` says all there is to say of a function that appends findings: it keeps what
was there and adds at most `m` findings without amounts, one for each subject that `K` holds of
and no other, and none twice. `scan_exactly` proves it for a loop from its turns, so every rule
about curves has one proof where the older rules have three (`_spec`, `_exact`, `_once`).
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

def Exactly (m : Nat) (K : Subject → Prop) (out r : List scene.Finding) : Prop :=
  ∃ ys, r = out ++ ys ∧ ys.length ≤ m ∧ (∀ f ∈ ys, NoAmount f ∧ K (subjectOf f)) ∧
    (ys.map subjectOf).Nodup ∧ ∀ v, K v → Reports ys v

theorem Exactly.none {K : Subject → Prop} (m : Nat) (out : List scene.Finding)
    (h : ∀ v, ¬K v) : Exactly m K out out :=
  ⟨[], by simp, by simp, by simp, by simp, fun v hv => absurd hv (h v)⟩

theorem Exactly.push {K : Subject → Prop} {out r : List scene.Finding} {g : scene.Finding}
    (hr : r = out ++ [g]) (amount : NoAmount g) (h : ∀ v, K v ↔ v = subjectOf g) :
    Exactly 1 K out r :=
  ⟨[g], hr, by simp, by simpa using ⟨amount, (h _).mpr rfl⟩, by simp,
    fun v hv => ⟨g, by simp, by rw [(h v).mp hv]; exact ⟨rfl, rfl, rfl⟩⟩⟩

theorem Exactly.mono {m m' : Nat} {K K' : Subject → Prop} {out r : List scene.Finding}
    (h : Exactly m K out r) (hm : m ≤ m') (hk : ∀ v, K v ↔ K' v) : Exactly m' K' out r := by
  obtain ⟨ys, e, l, c, n, a⟩ := h
  exact ⟨ys, e, by omega, fun f hf => ⟨(c f hf).1, (hk _).mp (c f hf).2⟩, n,
    fun v hv => a v ((hk v).mpr hv)⟩

theorem Exactly.length_le {m : Nat} {K : Subject → Prop} {out r : List scene.Finding}
    (h : Exactly m K out r) : r.length ≤ out.length + m := by
  obtain ⟨ys, rfl, l, _⟩ := h
  simp; omega

theorem Exactly.trans {m m' : Nat} {K K' : Subject → Prop} {a b c : List scene.Finding}
    (h : Exactly m K a b) (h' : Exactly m' K' b c) (apart : ∀ v, K v → ¬K' v) :
    Exactly (m + m') (fun v => K v ∨ K' v) a c := by
  obtain ⟨ys, rfl, l, k, n, r⟩ := h
  obtain ⟨zs, rfl, l', k', n', r'⟩ := h'
  refine ⟨ys ++ zs, by simp, by simp; omega, fun f hf => ?_, ?_, fun v hv => ?_⟩
  · rcases List.mem_append.mp hf with t | t
    · exact ⟨(k f t).1, Or.inl (k f t).2⟩
    · exact ⟨(k' f t).1, Or.inr (k' f t).2⟩
  · rw [List.map_append]
    refine List.nodup_append.mpr ⟨n, n', fun x hx y hy e => ?_⟩
    obtain ⟨f, hf, rfl⟩ := List.mem_map.mp hx
    obtain ⟨g, hg, rfl⟩ := List.mem_map.mp hy
    exact apart _ (k f hf).2 (e ▸ (k' g hg).2)
  · rcases hv with hv | hv
    · exact (r v hv).mono (by simp +contextual)
    · exact (r' v hv).mono (by simp +contextual)

/-- It reports everything `K` holds of. -/
theorem Exactly.appends {m : Nat} {K : Subject → Prop} {out r : List scene.Finding}
    (h : Exactly m K out r) : Appends out r m K := by
  obtain ⟨ys, e, l, _, _, a⟩ := h
  exact ⟨ys, e, l, a⟩

/-- What the turn at index `i` of a loop that has found `o` gives. -/
def Went {σ : Type} (outOf : σ → alloc.vec.Vec scene.Finding) (idx : σ → Usize)
    (good : σ → Prop) (n m : Nat) (K : Subject → Prop) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) : ControlFlow σ (alloc.vec.Vec scene.Finding) → Prop
  | .done o' => n ≤ i.val ∧ o' = o
  | .cont st' => good st' ∧ i.val < n ∧ (idx st').val = i.val + 1 ∧
      Exactly m K o.val (outOf st').val

/-- A loop over `idx` that appends to `out`, whatever else its state carries: turn `i` reports
exactly `K i`, and no two turns report the same. -/
theorem scan_exactly {σ : Type} (body : σ → Result (ControlFlow σ (alloc.vec.Vec scene.Finding)))
    (st0 : σ) (outOf : σ → alloc.vec.Vec scene.Finding) (idx : σ → Usize) (good : σ → Prop)
    (n m : Nat) (K : Nat → Subject → Prop) (start : good st0) (hk : (idx st0).val ≤ n)
    (room : (outOf st0).val.length + (n - (idx st0).val) * m ≤ Usize.max)
    (sep : ∀ i j v, K i v → K j v → i = j)
    (turn : ∀ st, good st → (idx st0).val ≤ (idx st).val → (idx st).val ≤ n →
      ((idx st).val < n → (outOf st).val.length + m ≤ Usize.max) →
      body st ⦃ r => Went outOf idx good n m (K (idx st).val) (outOf st) (idx st) r ⦄) :
    loop body st0
      ⦃ r => Exactly ((n - (idx st0).val) * m)
        (fun v => ∃ i, (idx st0).val ≤ i ∧ i < n ∧ K i v) (outOf st0).val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun st : σ => n - (idx st).val)
    (inv := fun st : σ => good st ∧ (idx st0).val ≤ (idx st).val ∧ (idx st).val ≤ n ∧
      Exactly (((idx st).val - (idx st0).val) * m)
        (fun v => ∃ i, (idx st0).val ≤ i ∧ i < (idx st).val ∧ K i v)
        (outOf st0).val (outOf st).val)
  · rintro st ⟨g, h1, h2, h3⟩
    have hroom : (idx st).val < n → (outOf st).val.length + m ≤ Usize.max := by
      intro hi
      have hl := h3.length_le
      have : ((idx st).val - (idx st0).val) * m + m ≤ (n - (idx st0).val) * m := by
        rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
      omega
    apply WP.spec_mono (turn st g h1 h2 hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨hn, rfl⟩ := hr
      have : (idx st).val = n := by omega
      rw [this] at h3
      exact h3
    | cont st' =>
      obtain ⟨g', hi, hi', app⟩ := hr
      refine ⟨⟨g', by omega, by omega, ?_⟩, by omega⟩
      have all := h3.trans app (fun v ⟨i, _, h, k⟩ k' => by
        have := sep _ _ v k k'; omega)
      refine all.mono ?_ (fun v => ?_)
      · have : (idx st').val - (idx st0).val = ((idx st).val - (idx st0).val) + 1 := by omega
        rw [this, Nat.succ_mul]
      · constructor
        · rintro (⟨i, a, b, k⟩ | k)
          · exact ⟨i, a, by omega, k⟩
          · exact ⟨_, h1, by omega, k⟩
        · rintro ⟨i, a, b, k⟩
          by_cases e : i = (idx st).val
          · subst e; exact Or.inr k
          · exact Or.inl ⟨i, a, by omega, k⟩
  · refine ⟨start, le_rfl, hk, Exactly.none _ _ ?_⟩
    rintro v ⟨i, h1, h2, _⟩; omega

/-- The end of a turn: what it appended, then the next index. -/
theorem went_tail (part : Result (alloc.vec.Vec scene.Finding)) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) (n m : Nat) (K : Subject → Prop) (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => Exactly m K o.val r.val ⦄) :
    (do
      let o' ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (o', i') : ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => Went (·.1) (·.2) (fun _ => True) n m K o i r ⦄ := by
  apply WP.spec_bind h; intro o' ho'
  apply WP.spec_bind (sat_add_spec i 1#usize); intro i' hi'
  exact (WP.spec_ok _).mpr ⟨trivial, hlt, by scalar_tac, ho'⟩

/-- `went_tail` for a loop that also carries a value it never changes. -/
theorem went_tail_carry {C : Type} (c : C) (part : Result (C × alloc.vec.Vec scene.Finding))
    (o : alloc.vec.Vec scene.Finding) (i : Usize) (n m : Nat) (K : Subject → Prop)
    (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => r.1 = c ∧ Exactly m K o.val r.2.val ⦄) :
    (do
      let (c', o') ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (c', o', i') :
        ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => Went (·.2.1) (·.2.2) (·.1 = c) n m K o i r ⦄ := by
  apply WP.spec_bind h; rintro ⟨c', o'⟩ ⟨hc, ho'⟩
  apply WP.spec_bind (sat_add_spec i 1#usize); intro i' hi'
  exact (WP.spec_ok _).mpr ⟨hc, hlt, by scalar_tac, ho'⟩

theorem went_done {σ : Type} (outOf : σ → alloc.vec.Vec scene.Finding) (idx : σ → Usize)
    (good : σ → Prop) (n m : Nat) (K : Subject → Prop) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) (h : n ≤ i.val) :
    (ok (done o) : Result (ControlFlow σ (alloc.vec.Vec scene.Finding)))
      ⦃ r => Went outOf idx good n m K o i r ⦄ := by
  simp [WP.spec_ok, Went, h]

/-- What pushing a finding of the pass appends. -/
theorem push_finding (out : alloc.vec.Vec scene.Finding) (rule : scene.Rule) (a : Usize)
    (b : Option Usize) (K : Subject → Prop) (room : out.val.length + 1 ≤ Usize.max)
    (h : ∀ v, K v ↔ v = (rule, a.val, b.map (·.val))) :
    (do
      let f ← curves.finding rule a b
      alloc.vec.Vec.push out f) ⦃ r => Exactly 1 K out.val r.val ⦄ := by
  unfold curves.finding
  simp only [Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  exact Exactly.push hr (by simp [NoAmount]) h

/-! ## A curve and an item (G006, G007, G008) -/

/-- What the rule asks of the curve and item `j`. -/
def HitBy (s : scene.Scene) (rule : scene.Rule) (line : scene.Curve) (j : Nat)
    (other : scene.Item) : Prop :=
  match rule with
  | .CurveThroughBox => CurveOnBox s line j other
  | .CurveOverRoute => OnRoute s line j other
  | .CurveOverLabel => OnRoom s line j other
  | _ => False

theorem hits_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (line : scene.Curve) (j : Usize) (other : scene.Item) (rule : scene.Rule)
    (l : LineOk s line) (hj : s.items.val[j.val]? = some other) :
    curves.hits s line j other rule ⦃ r => (r = true ↔ HitBy s rule line j.val other) ⦄ := by
  have ok := w.items j.val other hj
  unfold curves.hits HitBy
  cases rule
  case CurveThroughBox => exact hits_box_spec s w hs line j other l ok.rectInRange ok.slotInRange
  case CurveOverRoute => exact hits_route_spec s line j other l ok.rectInRange
  case CurveOverLabel => exact hits_label_spec s hs line j other l ok.rectInRange ok.slotInRange
  all_goals simp [WP.spec_ok]

/-- A curve breaks one of the three rules against an item. -/
def CurveOnItem (s : scene.Scene) (rule : scene.Rule) (v : Subject) : Prop :=
  ∃ (k : Nat) (line : scene.Curve) (j : Nat) (other : scene.Item),
    s.curved.curves.val[k]? = some line ∧ s.items.val[j]? = some other ∧
    HitBy s rule line j other ∧ v = (rule, line.item.val, some j)

theorem items_on_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (line : scene.Curve) (rule : scene.Rule) (out : alloc.vec.Vec scene.Finding)
    (l : LineOk s line) (room : out.val.length + 4096 ≤ Usize.max) :
    curves.items_on s line rule out ⦃ r => Exactly 4096
      (fun v => ∃ (j : Nat) (other : scene.Item), s.items.val[j]? = some other ∧
        HitBy s rule line j other ∧ v = (rule, line.item.val, some j)) out.val r.val ⦄ := by
  have hn := w.itemCount
  unfold curves.items_on curves.items_on_loop
  refine WP.spec_mono (scan_exactly _ (line, out, 0#usize) (fun p => p.2.1) (fun p => p.2.2)
    (fun p => p.1 = line) s.items.val.length 1
    (fun j v => ∃ other, s.items.val[j]? = some other ∧ HitBy s rule line j other ∧
      v = (rule, line.item.val, some j)) rfl (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨_, _, _, e⟩ ⟨_, _, _, e'⟩
    rw [e] at e'; simpa using e'
  · rintro ⟨line', o, j⟩ rfl _ hj ho
    dsimp only at hj ho ⊢
    unfold curves.items_on_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : j.val < s.items.val.length := by scalar_tac
    have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
    have at_j := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_j]
    apply went_tail_carry line' _ _ _ _ _ _ hlt hmax
    ask hits_spec s w hs line' j _ rule l at_j with hit
    · simp only [WP.spec_ok, true_and]
      refine Exactly.none _ _ ?_
      rintro v ⟨other, e, h, _⟩
      cases Option.some.inj e; exact hit h
    · have pushed := push_finding o rule line'.item (some j)
        (fun v => ∃ other, some (s.items.val[j.val]) = some other ∧
          HitBy s rule line' j.val other ∧ v = (rule, line'.item.val, some j.val))
        (ho hlt) (fun v => ⟨fun ⟨_, _, _, e⟩ => e, fun e => ⟨_, rfl, hit, e⟩⟩)
      obtain ⟨f, hf, _⟩ := returns (p := fun _ => True) (m := curves.finding rule line'.item (some j))
        (by simp [curves.finding, WP.spec_ok])
      rw [hf, Std.bind_ok] at pushed ⊢
      apply WP.spec_bind pushed; intro o' ho'
      simp only [WP.spec_ok, true_and]
      exact ho'
  · constructor
    · rintro ⟨j, _, _, other, h⟩; exact ⟨j, other, h⟩
    · rintro ⟨j, other, h⟩
      exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp h.1).1, other, h⟩

/-- The items of the curves go up with the curves. -/
theorem curve_items_rise {s : scene.Scene} (w : WellFormed s) (k n : Nat)
    (a b : scene.Curve) (h : k < n) (ha : s.curved.curves.val[k]? = some a)
    (hb : s.curved.curves.val[n]? = some b) : a.item.val < b.item.val := by
  induction n generalizing b with
  | zero => omega
  | succ n ih =>
    have hn : n < s.curved.curves.val.length := by
      have := (List.getElem?_eq_some_iff.mp hb).1; omega
    have at_n := List.getElem?_eq_getElem hn
    have step := (w.curved.curves (n + 1) b hb).follows _ (by omega) at_n
    by_cases e : k = n
    · subst e
      rw [ha] at at_n; cases at_n; exact step
    · exact lt_trans (ih _ (by omega) at_n) step

/-- No two curves have the same item. -/
theorem curve_item_once {s : scene.Scene} (w : WellFormed s) {k n : Nat} {a b : scene.Curve}
    (ha : s.curved.curves.val[k]? = some a) (hb : s.curved.curves.val[n]? = some b)
    (e : a.item.val = b.item.val) : k = n := by
  rcases Nat.lt_trichotomy k n with h | h | h
  · have := curve_items_rise w k n a b h ha hb; omega
  · exact h
  · have := curve_items_rise w n k b a h hb ha; omega

/-- The items of the outlines go up with the outlines. -/
theorem shape_items_rise {s : scene.Scene} (w : WellFormed s) (k n : Nat)
    (a b : scene.Shape) (h : k < n) (ha : s.curved.shapes.val[k]? = some a)
    (hb : s.curved.shapes.val[n]? = some b) : a.item.val < b.item.val := by
  induction n generalizing b with
  | zero => omega
  | succ n ih =>
    have hn : n < s.curved.shapes.val.length := by
      have := (List.getElem?_eq_some_iff.mp hb).1; omega
    have at_n := List.getElem?_eq_getElem hn
    have step := (w.curved.shapes (n + 1) b hb).follows _ (by omega) at_n
    by_cases e : k = n
    · subst e
      rw [ha] at at_n; cases at_n; exact step
    · exact lt_trans (ih _ (by omega) at_n) step

theorem shape_item_once {s : scene.Scene} (w : WellFormed s) {k n : Nat} {a b : scene.Shape}
    (ha : s.curved.shapes.val[k]? = some a) (hb : s.curved.shapes.val[n]? = some b)
    (e : a.item.val = b.item.val) : k = n := by
  rcases Nat.lt_trichotomy k n with h | h | h
  · have := shape_items_rise w k n a b h ha hb; omega
  · exact h
  · have := shape_items_rise w n k b a h hb ha; omega

theorem on_items_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (rule : scene.Rule) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 4194304 ≤ Usize.max) :
    curves.on_items s rule out
      ⦃ r => Exactly 4194304 (CurveOnItem s rule) out.val r.val ⦄ := by
  have hn := w.curved.curveCount
  unfold curves.on_items curves.on_items_loop
  refine WP.spec_mono (scan_exactly _ (out, 0#usize) (·.1) (·.2)
    (fun _ => True) s.curved.curves.val.length 4096
    (fun k v => ∃ line, s.curved.curves.val[k]? = some line ∧ ∃ (j : Nat) (other : scene.Item),
      s.items.val[j]? = some other ∧ HitBy s rule line j other ∧
      v = (rule, line.item.val, some j)) trivial (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨a, ha, _, _, _, _, e⟩ ⟨b, hb, _, _, _, _, e'⟩
    rw [e] at e'
    simp only [Prod.mk.injEq, true_and] at e'
    exact curve_item_once w ha hb e'.1
  · rintro ⟨o, k⟩ _ _ hk ho
    dsimp only at hk ho ⊢
    unfold curves.on_items_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : k.val < s.curved.curves.val.length := by scalar_tac
    have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
    have at_k := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_k]
    apply went_tail _ _ _ _ _ _ hlt hmax
    refine WP.spec_mono (items_on_spec s w hs _ rule o (line_ok w at_k) (ho hlt)) (fun r hr => ?_)
    exact hr.mono le_rfl (fun v => ⟨fun h => ⟨_, rfl, h⟩, fun ⟨_, e, h⟩ => by cases e; exact h⟩)
  · constructor
    · rintro ⟨k, _, _, line, hk, j, other, h⟩; exact ⟨k, line, j, other, hk, h⟩
    · rintro ⟨k, line, j, other, hk, h⟩
      exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp hk).1, line, hk, j, other, h⟩

/-! ## Two curves (G007) -/

/-- G007 between two curves: `a` is the earlier one. -/
def CurvePair (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (k n : Nat) (line other : scene.Curve), k < n ∧ s.curved.curves.val[k]? = some line ∧
    s.curved.curves.val[n]? = some other ∧ LinesClash s line other ∧
    v = (.CurvesMeet, line.item.val, some other.item.val)

theorem later_met_spec (s : scene.Scene) (w : WellFormed s) (k : Usize) (line : scene.Curve)
    (out : alloc.vec.Vec scene.Finding) (l : LineOk s line)
    (hk : k.val < s.curved.curves.val.length) (room : out.val.length + 1024 ≤ Usize.max) :
    curves.clash.later_met s k line out ⦃ r => Exactly 1024
      (fun v => ∃ (n : Nat) (other : scene.Curve), k.val < n ∧
        s.curved.curves.val[n]? = some other ∧ LinesClash s line other ∧
        v = (.CurvesMeet, line.item.val, some other.item.val)) out.val r.val ⦄ := by
  have hn := w.curved.curveCount
  have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
  unfold curves.clash.later_met curves.clash.later_met_loop
  simp only [lift, Std.bind_ok]
  have first := next_index hk hmax
  generalize core.num.Usize.saturating_add k 1#usize = n0 at first ⊢
  refine WP.spec_mono (scan_exactly _ (line, out, n0) (fun p => p.2.1) (fun p => p.2.2)
    (fun p => p.1 = line) s.curved.curves.val.length 1
    (fun n v => ∃ other, s.curved.curves.val[n]? = some other ∧ LinesClash s line other ∧
      v = (.CurvesMeet, line.item.val, some other.item.val)) rfl
      (by dsimp only; omega) (by dsimp only; omega) ?_ ?_)
    (fun r hr => hr.mono (by dsimp only; omega) (fun v => ?_))
  · rintro i j v ⟨a, ha, _, e⟩ ⟨b, hb, _, e'⟩
    rw [e] at e'
    exact curve_item_once w ha hb (by simpa using e')
  · rintro ⟨line', o, n⟩ rfl _ hj ho
    dsimp only at hj ho ⊢
    unfold curves.clash.later_met_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : n.val < s.curved.curves.val.length := by scalar_tac
    have at_n := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_n]
    apply went_tail_carry line' _ _ _ _ _ _ hlt hmax
    ask lines_clash_spec s line' _ l (line_ok w at_n) with hit
    · simp only [WP.spec_ok, true_and]
      refine Exactly.none _ _ ?_
      rintro v ⟨other, e, h, _⟩
      cases Option.some.inj e; exact hit h
    · have pushed := push_finding o .CurvesMeet line'.item
        (some (s.curved.curves.val[n.val]).item)
        (fun v => ∃ other, some (s.curved.curves.val[n.val]) = some other ∧
          LinesClash s line' other ∧ v = (.CurvesMeet, line'.item.val, some other.item.val))
        (ho hlt) (fun v => ⟨fun ⟨_, e, _, h⟩ => by cases Option.some.inj e; exact h,
          fun e => ⟨_, rfl, hit, e⟩⟩)
      obtain ⟨f, hf, _⟩ := returns (p := fun _ => True)
        (m := curves.finding .CurvesMeet line'.item (some (s.curved.curves.val[n.val]).item))
        (by simp [curves.finding, WP.spec_ok])
      rw [hf, Std.bind_ok] at pushed ⊢
      apply WP.spec_bind pushed; intro o' ho'
      simp only [WP.spec_ok, true_and]
      exact ho'
  · dsimp only
    constructor
    · rintro ⟨n, h, _, other, t⟩; exact ⟨n, other, by omega, t⟩
    · rintro ⟨n, other, h, t⟩
      exact ⟨n, by omega, (List.getElem?_eq_some_iff.mp t.1).1, other, t⟩

theorem curves_between_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1048576 ≤ Usize.max) :
    curves.clash.between s out ⦃ r => Exactly 1048576 (CurvePair s) out.val r.val ⦄ := by
  have hn := w.curved.curveCount
  unfold curves.clash.between curves.clash.between_loop
  refine WP.spec_mono (scan_exactly _ (out, 0#usize) (·.1) (·.2)
    (fun _ => True) s.curved.curves.val.length 1024
    (fun k v => ∃ line, s.curved.curves.val[k]? = some line ∧ ∃ (n : Nat) (other : scene.Curve),
      k < n ∧ s.curved.curves.val[n]? = some other ∧ LinesClash s line other ∧
      v = (.CurvesMeet, line.item.val, some other.item.val)) trivial (by simp) (by simp; omega)
      ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨a, ha, _, _, _, _, _, e⟩ ⟨b, hb, _, _, _, _, _, e'⟩
    rw [e] at e'
    simp only [Prod.mk.injEq, true_and] at e'
    exact curve_item_once w ha hb e'.1
  · rintro ⟨o, k⟩ _ _ hk ho
    dsimp only at hk ho ⊢
    unfold curves.clash.between_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : k.val < s.curved.curves.val.length := by scalar_tac
    have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
    have at_k := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_k]
    apply went_tail _ _ _ _ _ _ hlt hmax
    refine WP.spec_mono (later_met_spec s w k _ o (line_ok w at_k) hlt (ho hlt)) (fun r hr => ?_)
    exact hr.mono le_rfl (fun v => ⟨fun h => ⟨_, rfl, h⟩, fun ⟨_, e, h⟩ => by cases e; exact h⟩)
  · constructor
    · rintro ⟨k, _, _, line, hk, n, other, h, t⟩; exact ⟨k, n, line, other, h, hk, t⟩
    · rintro ⟨k, n, line, other, h, hk, t⟩
      exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp hk).1, line, hk, n, other, h, t⟩

/-! ## A route and an outline (G009) -/

/-- G009: segment `a`, an end of its route, stops at the rectangle of box `b` where the outline
that is drawn is elsewhere, and no curve takes it on. -/
def RouteOff (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (i j : Nat) (it other : scene.Item) (e : Usize) (edge : scene.Edge),
    s.items.val[i]? = some it ∧ it.role = .Segment ∧ it.edge = some e ∧
    s.edges.val[e.val]? = some edge ∧ s.items.val[j]? = some other ∧
    JoinedTo i .Segment edge j ∧ StopsShort s i it.rect j other.rect ∧
    v = (.RouteOffOutline, i, some j)

theorem ends_off_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (edge : scene.Edge) (out : alloc.vec.Vec scene.Finding)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length)
    (room : out.val.length + 4096 ≤ Usize.max) :
    curves.ends.ends_off s i it edge out ⦃ r => Exactly 4096
      (fun v => ∃ (j : Nat) (other : scene.Item), s.items.val[j]? = some other ∧
        JoinedTo i.val .Segment edge j ∧ StopsShort s i.val it.rect j other.rect ∧
        v = (.RouteOffOutline, i.val, some j)) out.val r.val ⦄ := by
  have hn := w.itemCount
  unfold curves.ends.ends_off curves.ends.ends_off_loop
  refine WP.spec_mono (scan_exactly _ (it, out, 0#usize) (fun p => p.2.1) (fun p => p.2.2)
    (fun p => p.1 = it) s.items.val.length 1
    (fun j v => ∃ other, s.items.val[j]? = some other ∧ JoinedTo i.val .Segment edge j ∧
      StopsShort s i.val it.rect j other.rect ∧ v = (.RouteOffOutline, i.val, some j))
    rfl (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨_, _, _, _, e⟩ ⟨_, _, _, _, e'⟩
    rw [e] at e'; simpa using e'
  · rintro ⟨it', o, j⟩ rfl _ hj ho
    dsimp only at hj ho ⊢
    unfold curves.ends.ends_off_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : j.val < s.items.val.length := by scalar_tac
    have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
    have at_j := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_j]
    apply went_tail_carry it' _ _ _ _ _ _ hlt hmax
    ask either_end_spec s i edge j run with near
    · simp only [WP.spec_ok, true_and]
      refine Exactly.none _ _ ?_
      rintro v ⟨other, _, h, _⟩; exact near h
    ask stops_short_spec s w i j it'.rect (s.items.val[j.val]).rect with hit
    · simp only [Std.bind_ok, WP.spec_ok, true_and]
      refine Exactly.none _ _ ?_
      rintro v ⟨other, e, _, h, _⟩
      cases Option.some.inj e; exact hit h
    · have pushed := push_finding o .RouteOffOutline i (some j)
        (fun v => ∃ other, some (s.items.val[j.val]) = some other ∧
          JoinedTo i.val .Segment edge j.val ∧ StopsShort s i.val it'.rect j.val other.rect ∧
          v = (.RouteOffOutline, i.val, some j.val))
        (ho hlt) (fun v => ⟨fun ⟨_, _, _, _, h⟩ => h, fun e => ⟨_, rfl, near, hit, e⟩⟩)
      apply WP.spec_bind pushed; intro o' ho'
      simp only [WP.spec_ok, true_and]
      exact ho'
  · constructor
    · rintro ⟨j, _, _, other, h⟩; exact ⟨j, other, h⟩
    · rintro ⟨j, other, h⟩
      exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp h.1).1, other, h⟩

theorem routes_off_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 16777216 ≤ Usize.max) :
    curves.ends.routes_off s out ⦃ r => Exactly 16777216 (RouteOff s) out.val r.val ⦄ := by
  have hn := w.itemCount
  unfold curves.ends.routes_off curves.ends.routes_off_loop
  refine WP.spec_mono (scan_exactly _ (out, 0#usize) (·.1) (·.2)
    (fun _ => True) s.items.val.length 4096
    (fun i v => ∃ (j : Nat) (it other : scene.Item) (e : Usize) (edge : scene.Edge),
      s.items.val[i]? = some it ∧ it.role = .Segment ∧ it.edge = some e ∧
      s.edges.val[e.val]? = some edge ∧ s.items.val[j]? = some other ∧
      JoinedTo i .Segment edge j ∧ StopsShort s i it.rect j other.rect ∧
      v = (.RouteOffOutline, i, some j)) trivial (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨_, _, _, _, _, _, _, _, _, _, _, _, e⟩ ⟨_, _, _, _, _, _, _, _, _, _, _, _, e'⟩
    rw [e] at e'
    simp only [Prod.mk.injEq, true_and] at e'
    exact e'.1
  · rintro ⟨o, i⟩ _ _ hi ho
    dsimp only at hi ho ⊢
    unfold curves.ends.routes_off_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : i.val < s.items.val.length := by scalar_tac
    have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
    have at_i := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_i]
    apply went_tail _ _ _ _ _ _ hlt hmax
    generalize s.items.val[i.val] = it at at_i ⊢
    ask role_eq_spec it.role .Segment with role
    · simp only [WP.spec_ok]
      refine Exactly.none _ _ ?_
      rintro v ⟨_, it', _, _, _, e, r, _⟩
      cases Option.some.inj e; exact role r
    cases he : it.edge with
    | none =>
      simp only [WP.spec_ok]
      refine Exactly.none _ _ ?_
      rintro v ⟨_, it', _, _, _, e, _, r, _⟩
      cases Option.some.inj e; rw [he] at r; cases r
    | some e =>
      dsimp only
      cases hd : s.edges.val[e.val]? with
      | none =>
        simp only [WP.spec_ok]
        refine Exactly.none _ _ ?_
        rintro v ⟨_, it', _, _, _, e, _, r, d, _⟩
        cases Option.some.inj e; rw [he] at r; cases r; rw [hd] at d; cases d
      | some edge =>
        dsimp only
        refine WP.spec_mono (ends_off_spec s w i it edge o (w.edges e.val edge hd).inItems
          (ho hlt)) (fun r hr => ?_)
        refine hr.mono le_rfl (fun v => ⟨?_, ?_⟩)
        · rintro ⟨j, other, h⟩; exact ⟨j, it, other, e, edge, rfl, role, he, hd, h⟩
        · rintro ⟨j, _, other, _, _, t, _, r, d, h⟩
          cases Option.some.inj t; rw [he] at r; cases r; rw [hd] at d; cases d
          exact ⟨j, other, h⟩
  · constructor
    · rintro ⟨i, _, _, j, it, other, e, edge, h⟩; exact ⟨i, j, it, other, e, edge, h⟩
    · rintro ⟨i, j, it, other, e, edge, h⟩
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp h.1).1, j, it, other, e, edge, h⟩

/-! ## The line of a curve (G009) and the room of a shape (G002) -/

/-- G009: the curve is not one chain between what it says it joins, or runs into its own head. -/
def CurveOpen (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (k : Nat) (line : scene.Curve), s.curved.curves.val[k]? = some line ∧ ¬Joined s line ∧
    v = (.CurveBroken, line.item.val, none)

theorem broken_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1024 ≤ Usize.max) :
    curves.ends.broken s out ⦃ r => Exactly 1024 (CurveOpen s) out.val r.val ⦄ := by
  have hn := w.curved.curveCount
  unfold curves.ends.broken curves.ends.broken_loop
  refine WP.spec_mono (scan_exactly _ (out, 0#usize) (·.1) (·.2)
    (fun _ => True) s.curved.curves.val.length 1
    (fun k v => ∃ line, s.curved.curves.val[k]? = some line ∧ ¬Joined s line ∧
      v = (.CurveBroken, line.item.val, none)) trivial (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨a, ha, _, e⟩ ⟨b, hb, _, e'⟩
    rw [e] at e'
    simp only [Prod.mk.injEq, true_and, and_true] at e'
    exact curve_item_once w ha hb e'
  · rintro ⟨o, k⟩ _ _ hk ho
    dsimp only at hk ho ⊢
    unfold curves.ends.broken_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : k.val < s.curved.curves.val.length := by scalar_tac
    have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
    have at_k := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_k]
    apply went_tail _ _ _ _ _ _ hlt hmax
    ask joined_spec s w hs k.val _ at_k with whole
    · exact push_finding o .CurveBroken _ none _ (ho hlt) (fun v => ⟨fun ⟨_, e, _, h⟩ => by
        cases Option.some.inj e; exact h, fun e => ⟨_, rfl, whole, e⟩⟩)
    · simp only [WP.spec_ok]
      refine Exactly.none _ _ ?_
      rintro v ⟨line, e, h, _⟩
      cases Option.some.inj e; exact h whole
  · constructor
    · rintro ⟨k, _, _, line, h⟩; exact ⟨k, line, h⟩
    · rintro ⟨k, line, h⟩
      exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp h.1).1, line, h⟩

/-- The ink of the outline is nowhere inside the slot, as `slot_in_shape` decides. No shape of a
scene states convex parts (`noParts`), so this does not say on which side of the outline it is. -/
def SlotFits (s : scene.Scene) (outline : scene.Shape) (slot : geom.Rect) : Prop :=
  shape.slot_in_shape slot outline.envelope (alloc.vec.Vec.deref s.curved.parts)
    (alloc.vec.Vec.deref s.curved.planes) (alloc.vec.Vec.deref s.curved.boundaries) = ok true

/-- G002: the slot of a shaped box reaches the outline that is drawn. -/
def ShapeFull (s : scene.Scene) (v : Subject) : Prop :=
  ∃ (k : Nat) (outline : scene.Shape) (it : scene.Item),
    s.curved.shapes.val[k]? = some outline ∧ s.items.val[outline.item.val]? = some it ∧
    ¬SlotFits s outline it.slot ∧ v = (.ShapeOverflow, outline.item.val, none)

theorem overfull_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 4096 ≤ Usize.max) :
    curves.ends.overfull s out ⦃ r => Exactly 4096 (ShapeFull s) out.val r.val ⦄ := by
  have hn := w.curved.shapeCount
  unfold curves.ends.overfull curves.ends.overfull_loop
  refine WP.spec_mono (scan_exactly _ (out, 0#usize) (·.1) (·.2)
    (fun _ => True) s.curved.shapes.val.length 1
    (fun k v => ∃ (outline : scene.Shape) (it : scene.Item),
      s.curved.shapes.val[k]? = some outline ∧ s.items.val[outline.item.val]? = some it ∧
      ¬SlotFits s outline it.slot ∧ v = (.ShapeOverflow, outline.item.val, none))
    trivial (by simp) (by simp; omega) ?_ ?_)
    (fun r hr => hr.mono (by simp; omega) (fun v => ?_))
  · rintro i j v ⟨a, _, ha, _, _, e⟩ ⟨b, _, hb, _, _, e'⟩
    rw [e] at e'
    simp only [Prod.mk.injEq, true_and, and_true] at e'
    exact shape_item_once w ha hb e'
  · rintro ⟨o, k⟩ _ _ hk ho
    dsimp only at hk ho ⊢
    unfold curves.ends.overfull_loop.body
    dsimp only
    split
    case isFalse => exact went_done _ _ _ _ _ _ _ _ (by scalar_tac)
    have hlt : k.val < s.curved.shapes.val.length := by scalar_tac
    have hmax : s.curved.shapes.val.length ≤ Usize.max := by scalar_tac
    have at_k := List.getElem?_eq_getElem hlt
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, at_k]
    apply went_tail _ _ _ _ _ _ hlt hmax
    generalize s.curved.shapes.val[k.val] = outline at at_k ⊢
    cases hi : s.items.val[outline.item.val]? with
    | none =>
      simp only [WP.spec_ok]
      refine Exactly.none _ _ ?_
      rintro v ⟨_, _, e, h, _⟩
      cases Option.some.inj e; rw [hi] at h; cases h
    | some it =>
      dsimp only
      ask answers (slot_in_shape_total it.slot outline.envelope _ _ _) with fits
      · exact push_finding o .ShapeOverflow _ none _ (ho hlt) (fun v => ⟨fun ⟨_, _, e, _, _, h⟩ => by
          cases Option.some.inj e; exact h, fun e => ⟨_, it, rfl, hi, fits, e⟩⟩)
      · simp only [WP.spec_ok]
        refine Exactly.none _ _ ?_
        rintro v ⟨_, _, e, h, n, _⟩
        cases Option.some.inj e; rw [hi] at h; cases h; exact n fits
  · constructor
    · rintro ⟨k, _, _, outline, it, h⟩; exact ⟨k, outline, it, h⟩
    · rintro ⟨k, outline, it, h⟩
      exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp h.1).1, outline, it, h⟩

/-! ## The pass -/

/-- Everything the rules about curves and outlines forbid, in the order of the report. -/
def ViolatesCurve (s : scene.Scene) (v : Subject) : Prop :=
  CurveOnItem s .CurveThroughBox v ∨ CurveOnItem s .CurveOverRoute v ∨
  CurveOnItem s .CurveOverLabel v ∨ CurvePair s v ∨ RouteOff s v ∨ CurveOpen s v ∨ ShapeFull s v

/-- The most findings the pass can add. -/
abbrev curveFindings : Nat := 30413824

theorem check_curves_spec (a : scene.Admitted) (w : WellFormed a.scene)
    (hs : ParentsEarlier a.scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + curveFindings ≤ Usize.max) :
    curves.check_curves a out
      ⦃ r => Exactly curveFindings (ViolatesCurve a.scene) out.val r.val ⦄ := by
  unfold curves.check_curves scene.Admitted.impl.scene
  unfold curveFindings at room ⊢
  simp only [Std.bind_ok]
  apply WP.spec_bind (on_items_spec a.scene w hs .CurveThroughBox out (by omega)); intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (on_items_spec a.scene w hs .CurveOverRoute o1 (by omega)); intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (on_items_spec a.scene w hs .CurveOverLabel o2 (by omega)); intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_bind (curves_between_spec a.scene w o3 (by omega)); intro o4 a4
  have l4 := a4.length_le
  apply WP.spec_bind (routes_off_spec a.scene w o4 (by omega)); intro o5 a5
  have l5 := a5.length_le
  apply WP.spec_bind (broken_spec a.scene w hs o5 (by omega)); intro o6 a6
  have l6 := a6.length_le
  apply WP.spec_mono (overfull_spec a.scene w o6 (by omega)); intro o7 a7
  -- each rule names itself, so the rules report different subjects
  have rule1 : ∀ rule v, CurveOnItem a.scene rule v → v.1 = rule := by
    rintro rule v ⟨_, _, _, _, _, _, _, rfl⟩; rfl
  have rule4 : ∀ v, CurvePair a.scene v → v.1 = .CurvesMeet := by
    rintro v ⟨_, _, _, _, _, _, _, _, rfl⟩; rfl
  have rule5 : ∀ v, RouteOff a.scene v → v.1 = .RouteOffOutline := by
    rintro v ⟨_, _, _, _, _, _, _, _, _, _, _, _, _, rfl⟩; rfl
  have rule6 : ∀ v, CurveOpen a.scene v → v.1 = .CurveBroken := by
    rintro v ⟨_, _, _, _, rfl⟩; rfl
  have rule7 : ∀ v, ShapeFull a.scene v → v.1 = .ShapeOverflow := by
    rintro v ⟨_, _, _, _, _, _, rfl⟩; rfl
  have t6 := a6.trans a7 (fun v h h' => by
    exact absurd ((rule6 v h).symm.trans (rule7 v h')) (by simp))
  have t5 := a5.trans t6 (fun v h h' => by
    rcases h' with h' | h'
    · exact absurd ((rule5 v h).symm.trans (rule6 v h')) (by simp)
    · exact absurd ((rule5 v h).symm.trans (rule7 v h')) (by simp))
  have t4 := a4.trans t5 (fun v h h' => by
    rcases h' with h' | h' | h'
    · exact absurd ((rule4 v h).symm.trans (rule5 v h')) (by simp)
    · exact absurd ((rule4 v h).symm.trans (rule6 v h')) (by simp)
    · exact absurd ((rule4 v h).symm.trans (rule7 v h')) (by simp))
  have t3 := a3.trans t4 (fun v h h' => by
    rcases h' with h' | h' | h' | h'
    · exact absurd ((rule1 _ v h).symm.trans (rule4 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule5 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule6 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule7 v h')) (by simp))
  have t2 := a2.trans t3 (fun v h h' => by
    rcases h' with h' | h' | h' | h' | h'
    · exact absurd ((rule1 _ v h).symm.trans (rule1 _ v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule4 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule5 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule6 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule7 v h')) (by simp))
  have t1 := a1.trans t2 (fun v h h' => by
    rcases h' with h' | h' | h' | h' | h' | h'
    · exact absurd ((rule1 _ v h).symm.trans (rule1 _ v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule1 _ v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule4 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule5 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule6 v h')) (by simp)
    · exact absurd ((rule1 _ v h).symm.trans (rule7 v h')) (by simp))
  exact t1.mono (by omega) (fun v => Iff.rfl)

end Tympan.Kernel
