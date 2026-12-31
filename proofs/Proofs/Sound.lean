import Proofs.CurvesPass
import Proofs.Stroke
import Proofs.Route

/-!
# The checker is sound

`scene.admit` and `check.check` return for every input. If `check` returns no finding for an
admitted scene, then every geometric property below holds of it, or one of the scene's
exceptions names exactly the item or pair that breaks it.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## What the theorems say -/

/-- The rules whose two indexes are of one kind, so that an exception may give them in either
order. The others name a group of strokes beside an item. -/
def EitherOrder (rule : scene.Rule) : Prop :=
  rule ≠ .StrokeOutsideParent ∧ rule ≠ .LabelOnStroke ∧ rule ≠ .StrokeThroughBox

/-- Some exception of the scene names exactly this rule and these items, a pair in either
order. -/
def Excused (s : scene.Scene) (rule : scene.Rule) (a : Nat) (b : Option Nat) : Prop :=
  ∃ al ∈ s.allows.val, al.rule = rule ∧
    ((al.a.val = a ∧ al.b.map (·.val) = b) ∨
      (EitherOrder rule ∧ al.b.map (·.val) = some a ∧ b = some al.a.val))

/-- Some axis has at least `c` between the two rectangles. -/
def Apart (c : Int) (a b : geom.Rect) : Prop :=
  c ≤ b.x0.val - a.x1.val ∨ c ≤ a.x0.val - b.x1.val ∨
  c ≤ b.y0.val - a.y1.val ∨ c ≤ a.y0.val - b.y1.val

/-- Everything the rules about boxes and labels forbid. -/
def ViolatesBox (s : scene.Scene) (v : Subject) : Prop :=
  (∃ i, OutCanvas s i v) ∨ (∃ i, OutParent s i v) ∨ (∃ i j, Overlap s i j v) ∨
  (∃ i, Overflow s i v) ∨ (∃ i j, Collide s i j v)

/-- Everything `check` forbids, one family of rules at a time. -/
def Violates (s : scene.Scene) (v : Subject) : Prop :=
  ViolatesBox s v ∨ ViolatesRoute s v ∨ ViolatesStroke s v ∨ ViolatesCurve s v

/-! ## Rectangles and their rooms -/

/-- What holds a room holds both of the rectangles it is around. -/
theorem within_room (outer : geom.Rect) (it : scene.Item) (h : Within outer (roomOf it)) :
    Within outer it.rect ∧ Within outer it.slot := by
  unfold Within roomOf at h
  dsimp only at h
  unfold Within
  obtain ⟨h1, h2, h3, h4⟩ := h
  split at h1 <;> split at h2 <;> split at h3 <;> split at h4 <;>
    refine ⟨⟨?_, ?_, ?_, ?_⟩, ?_, ?_, ?_, ?_⟩ <;> omega

/-- An item whose slot is within its rectangle has that rectangle for its room. -/
theorem roomOf_within {it : scene.Item} (h : Within it.rect it.slot) : roomOf it = it.rect := by
  obtain ⟨h1, h2, h3, h4⟩ := h
  unfold roomOf
  simp [h1, h2, h3, h4]

theorem within_trans {a b c : geom.Rect} (h : Within a b) (k : Within b c) : Within a c := by
  unfold Within at *
  omega

/-! ## What the route theorems need of the scene -/

/-- Two rectangles one of which has no area, or with at least `c` between them on some axis. -/
def Parted (c : Int) (a b : geom.Rect) : Prop := ¬HasArea a ∨ ¬HasArea b ∨ Apart c a b

theorem parted_of_not_nearer {c : Int} {a b : geom.Rect} (h : ¬Nearer c a b) : Parted c a b := by
  unfold Parted
  by_cases ha : HasArea a
  swap
  · exact Or.inl ha
  by_cases hb : HasArea b
  swap
  · exact Or.inr (Or.inl hb)
  refine Or.inr (Or.inr ?_)
  unfold Apart
  have far : ¬Close c a b := fun x => h ⟨ha, hb, x⟩
  unfold Close at far
  omega

theorem Nearer.symm {c : Int} {a b : geom.Rect} (h : Nearer c a b) : Nearer c b a := by
  obtain ⟨ha, hb, x⟩ := h
  refine ⟨hb, ha, ?_⟩
  unfold Close at x ⊢
  omega

theorem SameLeg.symm {a b : Option geom.Rect} (h : SameLeg a b) : SameLeg b a := by
  obtain ⟨x, p, q⟩ := h
  exact ⟨x, q, p⟩

theorem CommonLegs.symm {s : scene.Scene} {a b : scene.Edge} {f : Bool} {p : Nat}
    (h : CommonLegs s a b f p) : CommonLegs s b a f p :=
  ⟨fun n hn => (h.1 n hn).symm, fun k => h.2 k.symm⟩

theorem OnePort.symm {s : scene.Scene} {a b : scene.Edge} {f : Bool} (h : OnePort s a b f) :
    OnePort s b a f := Or.symm h

theorem RunPair.symm {s : scene.Scene} {i j : Nat} {a b : scene.Edge} {f : Bool}
    (h : RunPair s i a j b f) : RunPair s j b i a f := by
  obtain ⟨p, c, port, pair⟩ := h
  refine ⟨p, c.symm, fun z => (port z).symm, ?_⟩
  rcases pair with ⟨x, y⟩ | x | x
  · exact Or.inl ⟨y, x⟩
  · exact Or.inr (Or.inr x)
  · exact Or.inr (Or.inl x)

theorem SharedLegs.symm {s : scene.Scene} {i j : Nat} {a b : scene.Edge}
    (h : SharedLegs s i a j b) : SharedLegs s j b i a :=
  h.imp (fun x => ⟨x.1.symm, x.2.symm⟩) (fun x => ⟨x.1.symm, x.2.symm⟩)

theorem SharedHeads.symm {s : scene.Scene} {x y : geom.Rect} {a b : scene.Edge}
    (h : SharedHeads s x a y b) : SharedHeads s y b x a := by
  rcases h with ⟨e, port⟩ | ⟨⟨t, port⟩, u, v⟩
  · exact Or.inl ⟨e.symm, port.imp (fun k => ⟨k.1.symm, k.2.symm⟩)
      (fun k => ⟨k.1.symm, k.2.symm⟩)⟩
  · exact Or.inr ⟨⟨t.symm, port.symm⟩, v, u⟩

theorem SharedTrunk.symm {s : scene.Scene} {i j : Nat} {x y : scene.Item}
    (h : SharedTrunk s i x j y) : SharedTrunk s j y i x := by
  obtain ⟨f, g, hf, hg, ⟨t, t1, t2⟩, ink⟩ := h
  refine ⟨g, f, hg, hf, ⟨t, t2, t1⟩, ?_⟩
  rcases ink with ⟨a, b, k⟩ | ⟨a, b, k⟩ | ⟨a, b, k⟩ | ⟨a, b, n, o, m, q, st, su, r1, r2, r3, r4⟩
  · exact Or.inl ⟨b, a, k.symm⟩
  · exact Or.inr (Or.inr (Or.inl ⟨b, a, k⟩))
  · exact Or.inr (Or.inl ⟨b, a, k⟩)
  · exact Or.inr (Or.inr (Or.inr ⟨b, a, m, q, n, o, su, st, r1.symm, r3.symm, r2.symm,
      r4.symm⟩))

theorem Crossing.symm {x y : scene.Item} (h : Crossing x y) : Crossing y x := by
  obtain ⟨hx, hy, c⟩ := h
  exact ⟨hy, hx, c.symm⟩

/-- The item's `edge` is number `e`. -/
def OfEdge (it : scene.Item) (e : Nat) : Prop := ∃ own, it.edge = some own ∧ own.val = e

theorem OfEdge.edgeOf {s : scene.Scene} {it : scene.Item} {e : Nat} {edge : scene.Edge}
    (h : OfEdge it e) (he : s.edges.val[e]? = some edge) : edgeOf s it = some edge := by
  obtain ⟨own, h1, h2⟩ := h
  unfold Tympan.Kernel.edgeOf
  rw [h1, Option.bind_some, h2, he]

theorem OfEdge.same {x y : scene.Item} {e : Nat} (h : OfEdge x e) (k : OfEdge y e) :
    x.edge = y.edge := by
  obtain ⟨p, hp, hv⟩ := h
  obtain ⟨q, hq, hw⟩ := k
  have : p = q := by scalar_tac
  rw [hp, hq, this]

/-- An item of an edge's run is a segment of that edge. -/
theorem run_item {s : scene.Scene} (w : WellFormed s) {e : Nat} {edge : scene.Edge}
    (he : s.edges.val[e]? = some edge) (k : Nat) (it : scene.Item) (low : edge.first.val ≤ k)
    (high : k < edge.first.val + edge.count.val) (hk : s.items.val[k]? = some it) :
    it.role = .Segment ∧ OfEdge it e := by
  obtain ⟨x, own, hx, role, hown, hv⟩ := (w.edges e edge he).run k low high
  cases hk.symm.trans hx
  exact ⟨role, own, hown, hv⟩

/-! ## Exceptions -/

theorem rule_eq_spec (a b : scene.Rule) :
    scene.Rule.Insts.CoreCmpPartialEqRule.eq a b ⦃ r => (r = true ↔ a = b) ⦄ := by
  unfold scene.Rule.Insts.CoreCmpPartialEqRule.eq
  cases a <;> cases b <;>
    simp [WP.spec_ok, read_discriminant, scene.Rule.read_discriminant] <;> scalar_tac

/-- An exception names a finding. -/
def Names (al : scene.Allow) (f : scene.Finding) : Prop :=
  al.rule = f.rule ∧
    ((al.a = f.a ∧ al.b = f.b) ∨ (EitherOrder f.rule ∧ al.b = some f.a ∧ f.b = some al.a))

theorem either_order_spec (rule : scene.Rule) :
    check.either_order rule ⦃ r => (r = true ↔ EitherOrder rule) ⦄ := by
  unfold check.either_order EitherOrder
  cases rule <;> simp [WP.spec_ok]

theorem names_spec (al : scene.Allow) (f : scene.Finding) :
    check.names al f ⦃ r => r = true → Names al f ⦄ := by
  unfold check.names Names
  have straight : (if al.a = f.a then scene.same_index al.b f.b else ok false)
      ⦃ r => r = true → al.a = f.a ∧ al.b = f.b ⦄ := by
    split
    · apply WP.spec_mono (same_index_spec _ _)
      intro r hr h
      exact ⟨by assumption, hr.mp h⟩
    · simp [WP.spec_ok]
  apply WP.spec_bind straight
  intro x hx
  apply WP.spec_bind (either_order_spec f.rule)
  intro e he
  have swapped : (if e = true then do
        let b1 ← scene.same_index al.b (some f.a)
        if b1 = true then scene.same_index f.b (some al.a) else ok false
      else ok false)
      ⦃ r => r = true → EitherOrder f.rule ∧ al.b = some f.a ∧ f.b = some al.a ⦄ := by
    split
    swap
    · simp [WP.spec_ok]
    apply WP.spec_bind (same_index_spec al.b (some f.a))
    intro b hb
    split
    · apply WP.spec_mono (same_index_spec _ _)
      intro r hr h
      exact ⟨he.mp (by assumption), hb.mp (by assumption), hr.mp h⟩
    · simp [WP.spec_ok]
  apply WP.spec_bind swapped
  intro y hy
  apply WP.spec_bind (rule_eq_spec al.rule f.rule)
  intro c hc
  split
  · split
    · simp only [WP.spec_ok]
      intro _
      exact ⟨hc.mp (by assumption), Or.inl (hx (by assumption))⟩
    · simp only [WP.spec_ok]
      intro h
      exact ⟨hc.mp (by assumption), Or.inr (hy h)⟩
  · simp [WP.spec_ok]

theorem is_excused_spec (s : scene.Scene) (f : scene.Finding) :
    check.is_excused s f ⦃ r => r = true → ∃ al ∈ s.allows.val, Names al f ⦄ := by
  unfold check.is_excused check.is_excused_loop
  apply loop.spec_decr_nat (measure := fun (k : Usize) => s.allows.val.length - k.val)
    (inv := fun _ => True)
  · intro k _
    unfold check.is_excused_loop.body
    dsimp only
    split
    case isFalse => simp [WP.spec_ok]
    have hlt : k.val < s.allows.val.length := by scalar_tac
    have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
    apply WP.spec_bind (names_spec _ f)
    intro b hb
    split
    · simp only [WP.spec_ok]
      intro _
      exact ⟨_, List.getElem_mem hlt, hb (by assumption)⟩
    · apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok, true_and]; omega
  · trivial

/-- `unexcused` keeps every violation that no exception names. -/
theorem unexcused_spec (s : scene.Scene) (violations : Slice scene.Finding) :
    check.unexcused s violations ⦃ r =>
      r.val.length ≤ violations.val.length ∧
      ∀ f ∈ violations.val, (∀ al ∈ s.allows.val, ¬Names al f) → f ∈ r.val ⦄ := by
  unfold check.unexcused check.unexcused_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize) => violations.val.length - p.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
      p.2.val ≤ violations.val.length ∧ p.1.val.length ≤ p.2.val ∧
      ∀ (k : Nat) f, k < p.2.val → violations.val[k]? = some f →
        (∀ al ∈ s.allows.val, ¬Names al f) → f ∈ p.1.val)
  · rintro ⟨o, n⟩ ⟨h1, h2, h3⟩
    dsimp only at h1 h2 h3 ⊢
    unfold check.unexcused_loop.body
    dsimp only
    have hmax : violations.val.length ≤ Usize.max := by scalar_tac
    split
    case isFalse =>
      have hn : violations.val.length ≤ n.val := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨by omega, fun f hf hne => ?_⟩
      obtain ⟨k, hk⟩ := List.mem_iff_getElem?.mp hf
      have : k < violations.val.length := (List.getElem?_eq_some_iff.mp hk).1
      exact h3 k f (by omega) hk hne
    have hlt : n.val < violations.val.length := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, List.getElem?_eq_getElem hlt]
    have part : (do
          let b ← check.is_excused s violations.val[n.val]
          if b = true then ok o else alloc.vec.Vec.push o violations.val[n.val])
        ⦃ o' => o'.val.length ≤ o.val.length + 1 ∧ (∀ f ∈ o.val, f ∈ o'.val) ∧
          ((∀ al ∈ s.allows.val, ¬Names al violations.val[n.val]) →
            violations.val[n.val] ∈ o'.val) ⦄ := by
      apply WP.spec_bind (is_excused_spec s _)
      intro b hb
      split
      · simp only [WP.spec_ok]
        refine ⟨by omega, fun _ h => h, fun h => ?_⟩
        obtain ⟨al, hal, hn⟩ := hb (by assumption)
        exact absurd hn (h al hal)
      · apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
        intro o' ho'
        rw [ho']
        exact ⟨by simp, fun f hf => List.mem_append_left _ hf, fun _ => by simp⟩
    apply WP.spec_bind part
    rintro o' ⟨hl, hsub, hnew⟩
    apply WP.spec_bind (sat_add_spec n 1#usize)
    intro n' hn'
    have : n'.val = n.val + 1 := by scalar_tac
    simp only [WP.spec_ok]
    refine ⟨⟨by omega, by omega, fun k f hk hf hne => ?_⟩, by omega⟩
    by_cases hkn : k = n.val
    · subst hkn
      rw [List.getElem?_eq_getElem hlt] at hf
      cases hf
      exact hnew hne
    · exact hsub f (h3 k f (by omega) hf hne)
  · exact ⟨by simp, by simp, fun k f hk => by simp at hk⟩

theorem is_used_total (al : scene.Allow) (violations : Slice scene.Finding) :
    check.is_used al violations ⦃ _ => True ⦄ := by
  unfold check.is_used check.is_used_loop
  apply loop.spec_decr_nat (measure := fun (k : Usize) => violations.val.length - k.val)
    (inv := fun _ => True)
  · intro k _
    unfold check.is_used_loop.body
    dsimp only
    have hmax : violations.val.length ≤ Usize.max := by scalar_tac
    split
    case isFalse => simp [WP.spec_ok]
    have hlt : k.val < violations.val.length := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok, List.getElem?_eq_getElem hlt]
    apply WP.spec_bind (names_spec al _)
    intro b _
    split
    · simp [WP.spec_ok]
    · apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok, true_and]; omega
  · trivial

/-- `unused_allows` only appends. -/
theorem unused_allows_spec (s : scene.Scene) (violations : Slice scene.Finding)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.allows.val.length ≤ Usize.max) :
    check.unused_allows s violations out
      ⦃ r => Appends out.val r.val s.allows.val.length (fun _ => False) ⦄ := by
  unfold check.unused_allows check.unused_allows_loop
  refine WP.spec_mono (scan_spec (check.unused_allows_loop.body s violations) out 0#usize
    s.allows.val.length 1 (fun _ _ => False) (by simp) (by simpa using room) ?_)
    (fun r hr => hr.weaken (by simp) (fun _ h => h.elim))
  intro o k hk ho
  unfold check.unused_allows_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  have hlt : k.val < s.allows.val.length := by scalar_tac
  have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val, List.getElem?_eq_getElem hlt]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  apply WP.spec_bind (is_used_total _ violations)
  intro b _
  split
  · simp only [WP.spec_ok]
    exact Appends.refl (fun _ h => h)
  · have := ho hlt
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    rw [hr]
    exact ⟨[_], rfl, by simp, fun _ h => h.elim⟩

/-! ## The whole check -/

theorem check_spec (a : scene.Admitted) (w : WellFormed a.scene) :
    check.check a ⦃ r => r.val = [] → ∀ v, Violates a.scene v → Excused a.scene v.1 v.2.1 v.2.2 ⦄ := by
  have parents : ParentsEarlier a.scene :=
    fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hn := w.itemCount
  have hallow := w.allowCount
  have hsq : a.scene.items.val.length * a.scene.items.val.length ≤ 16777216 :=
    Nat.mul_le_mul hn hn
  have hmax : (4294967295 : Nat) ≤ Usize.max := by scalar_tac
  unfold check.check scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  have start : (alloc.vec.Vec.new scene.Finding).val.length = 0 := by simp
  apply WP.spec_bind (outside_canvas_spec a.scene _ (by omega))
  intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (outside_parent_spec a.scene o1 (by omega))
  intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (box_overlap_spec a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_bind (label_overflow_spec a.scene o3 (by omega))
  intro o4 a4
  have l4 := a4.length_le
  apply WP.spec_bind (label_collision_spec a.scene w o4 (by omega))
  intro o5 a5
  have l5 := a5.length_le
  apply WP.spec_bind (check_routes_spec a w parents o5 (by omega))
  intro o6 a6
  have l6 := a6.length_le
  apply WP.spec_bind (check_strokes_spec a w o6 (by omega))
  intro o7 a7
  have l7 := a7.length_le
  apply WP.spec_bind (check_curves_spec a w parents o7 (by unfold curveFindings; omega))
  intro o8 e8
  have a8 := e8.appends
  have l8 := a8.length_le
  unfold curveFindings at l8
  apply WP.spec_bind (unexcused_spec a.scene (alloc.vec.Vec.deref o8))
  rintro findings ⟨hlen, hkept⟩
  rw [vec_deref_val] at hlen hkept
  apply WP.spec_mono (unused_allows_spec a.scene _ findings (by omega))
  rintro r ⟨extra, hr, _⟩ hempty v hv
  have all := ((((((a1.trans a2).trans a3).trans a4).trans a5).trans a6).trans a7).trans a8
  obtain ⟨ys, hys, _, hrep⟩ := all
  have found : Reports o8.val v := by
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
  obtain ⟨f, hf, hrule, hfa, hfb⟩ := found
  have excused : ∃ al ∈ a.scene.allows.val, Names al f := by
    by_contra hno
    have : f ∈ findings.val := hkept f hf (fun al hal hn => hno ⟨al, hal, hn⟩)
    rw [hr] at hempty
    rw [(List.append_eq_nil_iff.mp hempty).1] at this
    simp at this
  obtain ⟨al, hal, hrl, hpair⟩ := excused
  refine ⟨al, hal, hrl.trans hrule, ?_⟩
  rcases hpair with ⟨h1, h2⟩ | ⟨either, h1, h2⟩
  · exact Or.inl ⟨h1 ▸ hfa, h2 ▸ hfb⟩
  · refine Or.inr ⟨by rw [← hrule]; exact either, by rw [h1, ← hfa]; rfl, by rw [← hfb, h2]; rfl⟩

/-! ## Totality -/

/-- `admit` returns for every scene. -/
theorem admit_total (s : scene.Scene) : ∃ r, scene.admit s = ok r := by
  obtain ⟨r, hr, _⟩ := returns (admit_spec s)
  exact ⟨r, hr⟩

/-- What an admitted scene is: the scene that was given, well formed. -/
theorem admitted (s : scene.Scene) (a : scene.Admitted) (h : scene.admit s = ok (.Ok a)) :
    a.scene = s ∧ WellFormed s := by
  obtain ⟨r, hr, h'⟩ := returns (admit_spec s)
  obtain rfl : r = .Ok a := by simpa using hr.symm.trans h
  exact h' a rfl

/-- `check` returns for every admitted scene. -/
theorem check_total (s : scene.Scene) (a : scene.Admitted) (h : scene.admit s = ok (.Ok a)) :
    ∃ v, check.check a = ok v := by
  obtain ⟨hs, w⟩ := admitted s a h
  obtain ⟨v, hv, _⟩ := returns (check_spec a (hs ▸ w))
  exact ⟨v, hv⟩

/-! ## Soundness -/

/-- No finding means that every violation is excused. -/
theorem check_sound (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding)
    (ha : scene.admit s = ok (.Ok a)) (hc : check.check a = ok v) (hv : v.val = [])
    (rule : scene.Rule) (i : Nat) (j : Option Nat) (h : Violates s (rule, i, j)) :
    Excused s rule i j := by
  obtain ⟨hs, w⟩ := admitted s a ha
  obtain ⟨v', hv', h'⟩ := returns (check_spec a (hs ▸ w))
  obtain rfl : v' = v := by simpa using hv'.symm.trans hc
  subst hs
  exact h' hv _ h

theorem excused_symm (s : scene.Scene) (rule : scene.Rule) (i j : Nat)
    (either : EitherOrder rule) (h : Excused s rule i (some j)) :
    Excused s rule j (some i) := by
  obtain ⟨al, hal, hr, h⟩ := h
  refine ⟨al, hal, hr, ?_⟩
  rcases h with ⟨h1, h2⟩ | ⟨h1, h2⟩
  · exact Or.inr ⟨either, h2, by rw [h1]⟩
  · cases h2.2; exact Or.inl ⟨rfl, h2.1⟩

section

variable (s : scene.Scene) (a : scene.Admitted) (v : alloc.vec.Vec scene.Finding)
  (ha : scene.admit s = ok (.Ok a)) (hc : check.check a = ok v) (hv : v.val = [])
include ha hc hv

/-- T1: every item, with its slot, is inside the canvas. -/
theorem check_sound_canvas (i : Nat) (it : scene.Item) (hi : s.items.val[i]? = some it) :
    (Within s.canvas it.rect ∧ Within s.canvas it.slot) ∨
    Excused s .OutsideCanvas i none := by
  by_cases h : Within s.canvas (roomOf it)
  · refine Or.inl ?_
    unfold Within roomOf at h
    dsimp only at h
    unfold Within
    obtain ⟨h1, h2, h3, h4⟩ := h
    split at h1 <;> split at h2 <;> split at h3 <;> split at h4 <;>
      refine ⟨⟨?_, ?_, ?_, ?_⟩, ?_, ?_, ?_, ?_⟩ <;> omega
  · exact Or.inr (check_sound s a v ha hc hv _ _ _ (Or.inl (Or.inl ⟨i, it, hi, rfl, h⟩)))

/-- T1: a box or a label, with its slot, is inside its parent's border: in the parent's slot,
which is within the parent. -/
theorem check_sound_parent (i p : Nat) (it parent : scene.Item) (q : Usize)
    (hi : s.items.val[i]? = some it) (hrole : it.role = .Box ∨ it.role = .Label)
    (hq : it.parent = some q) (hp : q.val = p) (hparent : s.items.val[p]? = some parent) :
    (Within parent.slot it.rect ∧ Within parent.slot it.slot ∧ Within parent.rect parent.slot) ∨
    Excused s .OutsideParent i (some p) := by
  subst hp
  by_cases h : Within parent.slot (roomOf it)
  · refine Or.inl ?_
    have hbox : parent.role = .Box := by
      obtain ⟨b, hb, hr⟩ := (((admitted s a ha).2.items i it hi).parentIsEarlierBox q hq).2
      cases hparent.symm.trans hb
      exact hr
    have within := ((admitted s a ha).2.items q.val parent hparent).boxSlot hbox
    have both := within_room _ _ h
    exact ⟨both.1, both.2, within⟩
  · exact Or.inr (check_sound s a v ha hc hv _ _ _
      (Or.inl (Or.inr (Or.inl ⟨i, it, q, parent, hi, hrole, hq, hparent, rfl, h⟩))))

/-- T1: with no exceptions, a box or a label is inside the border of every box around it. -/
theorem check_sound_nested (none : s.allows.val = []) (outer i : Nat) (around : scene.Item)
    (houter : s.items.val[outer]? = some around) (under : Anc s outer i) :
    ∀ it, s.items.val[i]? = some it → it.role = .Box ∨ it.role = .Label →
      Within around.slot it.rect ∧ Within around.slot it.slot := by
  have never : ∀ rule x y, ¬Excused s rule x y := by
    rintro rule x y ⟨al, hal, _⟩
    simp [none] at hal
  have direct : ∀ (d : Nat) (it : scene.Item) (q : Usize) (parent : scene.Item),
      s.items.val[d]? = some it → it.role = .Box ∨ it.role = .Label → it.parent = some q →
      s.items.val[q.val]? = some parent →
      Within parent.slot it.rect ∧ Within parent.slot it.slot ∧ Within parent.rect parent.slot :=
    fun d it q parent hd hrole hq hparent =>
      (check_sound_parent s a v ha hc hv d q.val it parent q hd hrole hq rfl hparent).resolve_right
        (never _ _ _)
  induction under with
  | parent hd hq hpo =>
    intro it hi hrole
    cases hd.symm.trans hi
    have h := direct _ _ _ around hi hrole hq (hpo ▸ houter)
    exact ⟨h.1, h.2.1⟩
  | above hd hq _ ih =>
    intro it hi hrole
    cases hd.symm.trans hi
    obtain ⟨parent, hparent, hbox⟩ :=
      (((admitted s a ha).2.items _ _ hi).parentIsEarlierBox _ hq).2
    have h := direct _ _ _ parent hi hrole hq hparent
    have up := ih parent hparent (Or.inl hbox)
    exact ⟨within_trans up.2 h.1, within_trans up.2 h.2.1⟩

/-- T0: two boxes, neither inside the other in the tree, are at least the clearance apart on
some axis. -/
theorem check_sound_boxes (i j : Nat) (it other : scene.Item) (hij : i ≠ j)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some other)
    (hbi : it.role = .Box) (hbj : other.role = .Box) (hni : ¬Anc s i j) (hnj : ¬Anc s j i) :
    Apart s.clearance.val it.rect other.rect ∨ Excused s .BoxOverlap i (some j) := by
  have key : ∀ (i j : Nat) (it other : scene.Item), i < j →
      s.items.val[i]? = some it → s.items.val[j]? = some other → it.role = .Box →
      other.role = .Box → ¬Anc s i j →
      Apart s.clearance.val it.rect other.rect ∨ Excused s .BoxOverlap i (some j) := by
    intro i j it other hlt hi hj hbi hbj hn
    by_cases h : Close s.clearance.val it.rect other.rect
    · exact Or.inr (check_sound s a v ha hc hv _ _ _ (Or.inl (Or.inr (Or.inr (Or.inl
        ⟨i, j, it, other, hlt, hi, hj, hbi, hbj, hn, rfl, h⟩)))))
    · refine Or.inl ?_
      unfold Close at h
      unfold Apart
      omega
  rcases Nat.lt_or_gt_of_ne hij with hlt | hlt
  · exact key i j it other hlt hi hj hbi hbj hni
  · rcases key j i other it hlt hj hi hbj hbi hnj with h | h
    · refine Or.inl ?_
      unfold Apart at h ⊢
      omega
    · exact Or.inr (excused_symm _ _ _ _ (by simp [EitherOrder]) h)

/-- T2: the ink of a label is inside its slot. -/
theorem check_sound_slot (i : Nat) (it : scene.Item) (hi : s.items.val[i]? = some it)
    (hl : it.role = .Label) :
    Within it.slot it.rect ∨ Excused s .LabelOverflow i none := by
  by_cases h : Within it.slot it.rect
  · exact Or.inl h
  · exact Or.inr (check_sound s a v ha hc hv _ _ _
      (Or.inl (Or.inr (Or.inr (Or.inr (Or.inl ⟨i, it, hi, hl, rfl, h⟩))))))

/-- T2: two labels, each with its slot, do not meet. -/
theorem check_sound_labels (i j : Nat) (it other : scene.Item) (hij : i ≠ j)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some other)
    (hli : it.role = .Label) (hlj : other.role = .Label) :
    ¬Meet (roomOf it) (roomOf other) ∨ Excused s .LabelCollision i (some j) := by
  by_cases h : Meet (roomOf it) (roomOf other)
  swap
  · exact Or.inl h
  refine Or.inr ?_
  rcases Nat.lt_or_gt_of_ne hij with hlt | hlt
  · exact check_sound s a v ha hc hv _ _ _ (Or.inl (Or.inr (Or.inr (Or.inr (Or.inr
      ⟨i, j, it, other, hi, hj, hli, Or.inl ⟨hlj, hlt⟩, rfl, h⟩)))))
  · have h' : Meet (roomOf other) (roomOf it) := by
      obtain ⟨x, y, h1, h2⟩ := h
      exact ⟨x, y, h2, h1⟩
    exact excused_symm _ _ _ _ (by simp [EitherOrder]) (check_sound s a v ha hc hv _ _ _
      (Or.inl (Or.inr (Or.inr (Or.inr (Or.inr
        ⟨j, i, other, it, hj, hi, hlj, Or.inl ⟨hli, hlt⟩, rfl, h'⟩))))))

/-- T2: a label, with its slot, does not meet a box that it is not inside. -/
theorem check_sound_label_box (i j : Nat) (it box : scene.Item)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some box)
    (hl : it.role = .Label) (hb : box.role = .Box) (hn : ¬Anc s j i) :
    ¬Meet (roomOf it) box.rect ∨ Excused s .LabelCollision i (some j) := by
  by_cases h : Meet (roomOf it) box.rect
  swap
  · exact Or.inl h
  have hroom : roomOf box = box.rect :=
    roomOf_within (((admitted s a ha).2.items j box hj).boxSlot hb)
  exact Or.inr (check_sound s a v ha hc hv _ _ _ (Or.inl (Or.inr (Or.inr (Or.inr (Or.inr
    ⟨i, j, it, box, hi, hj, hl, Or.inr ⟨hb, hn⟩, rfl, hroom ▸ h⟩))))))

/-! ### Routes (G006 to G009)

The five statements of T3. Each family of violations has one way in, `route_excused`, so a new
rule changes `ViolatesRoute` and adds a theorem without touching the others. -/

theorem route_excused (rule : scene.Rule) (i : Nat) (j : Option Nat)
    (h : ViolatesRoute s (rule, i, j)) : Excused s rule i j :=
  check_sound s a v ha hc hv _ _ _ (Or.inr (Or.inl h))

/-- T3: consecutive segments of an edge join at a corner. -/
theorem check_sound_joined (e k : Nat) (edge : scene.Edge) (it next : scene.Item)
    (he : s.edges.val[e]? = some edge) (hk : edge.first.val ≤ k)
    (hk' : k + 1 < edge.first.val + edge.count.val)
    (hi : s.items.val[k]? = some it) (hj : s.items.val[k + 1]? = some next) :
    Joins it.rect next.rect ∨ Excused s .RouteBroken k (some (k + 1)) := by
  by_cases h : Joins it.rect next.rect
  · exact Or.inl h
  have w := (admitted s a ha).2
  obtain ⟨seg, own⟩ := run_item w he k it hk (by omega) hi
  obtain ⟨seg', own'⟩ := run_item w he (k + 1) next (by omega) hk' hj
  refine Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨k, k + 1, it, edge, next, hi, hj, seg, own.edgeOf he, rfl, Or.inl
      ⟨seg', own'.same own, Or.inl ⟨rfl, h⟩⟩⟩)))))

/-- T3: segments of an edge that are not consecutive share no point. -/
theorem check_sound_apart (e k m : Nat) (edge : scene.Edge) (it other : scene.Item)
    (he : s.edges.val[e]? = some edge) (hk : edge.first.val ≤ k) (hkm : k + 1 < m)
    (hm : m < edge.first.val + edge.count.val)
    (hi : s.items.val[k]? = some it) (hj : s.items.val[m]? = some other) :
    ¬Meet it.rect other.rect ∨ Excused s .RouteBroken k (some m) := by
  by_cases h : Meet it.rect other.rect
  swap
  · exact Or.inl h
  have w := (admitted s a ha).2
  obtain ⟨seg, own⟩ := run_item w he k it hk (by omega) hi
  obtain ⟨seg', own'⟩ := run_item w he m other (by omega) hm hj
  exact Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨k, m, it, edge, other, hi, hj, seg, own.edgeOf he, rfl, Or.inl
      ⟨seg', own'.same own, Or.inr ⟨hkm, h⟩⟩⟩)))))

/-- T3: the first segment of an edge reaches the box the edge comes from. -/
theorem check_sound_start (e : Nat) (edge : scene.Edge) (it box : scene.Item)
    (he : s.edges.val[e]? = some edge) (hi : s.items.val[edge.first.val]? = some it)
    (hb : s.items.val[edge.«from».val]? = some box) :
    StartsAt s it.rect edge ∨ Excused s .RouteBroken edge.first.val (some edge.«from».val) := by
  by_cases h : StartsAt s it.rect edge
  · exact Or.inl h
  have w := (admitted s a ha).2
  have ok := w.edges e edge he
  have := ok.nonempty
  obtain ⟨seg, own⟩ := run_item w he _ it le_rfl (by omega) hi
  obtain ⟨b, hb', isBox⟩ := ok.fromBox
  cases hb.symm.trans hb'
  exact Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨_, _, it, edge, box, hi, hb, seg, own.edgeOf he, rfl, Or.inr
      ⟨isBox, Or.inl ⟨rfl, rfl, h⟩⟩⟩)))))

/-- T3: the last segment of an edge reaches the box the edge goes to. -/
theorem check_sound_end (e : Nat) (edge : scene.Edge) (it box : scene.Item)
    (he : s.edges.val[e]? = some edge) (hi : s.items.val[lastOf edge]? = some it)
    (hb : s.items.val[edge.to.val]? = some box) :
    EndsAt s it.rect edge ∨ Excused s .RouteBroken (lastOf edge) (some edge.to.val) := by
  by_cases h : EndsAt s it.rect edge
  · exact Or.inl h
  have w := (admitted s a ha).2
  have ok := w.edges e edge he
  have := ok.nonempty
  obtain ⟨seg, own⟩ := run_item w he _ it (by unfold lastOf; omega) (by unfold lastOf; omega) hi
  obtain ⟨b, hb', isBox⟩ := ok.toBox
  cases hb.symm.trans hb'
  exact Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨_, _, it, edge, box, hi, hb, seg, own.edgeOf he, rfl, Or.inr
      ⟨isBox, Or.inr ⟨rfl, rfl, h⟩⟩⟩)))))

/-- T3: every mark meets a segment of its edge. -/
theorem check_sound_marks (i : Nat) (it : scene.Item) (edge : scene.Edge)
    (hi : s.items.val[i]? = some it) (hm : it.role = .Mark) (he : edgeOf s it = some edge) :
    (∃ k segment, edge.first.val ≤ k ∧ k < edge.first.val + edge.count.val ∧
      s.items.val[k]? = some segment ∧ Meet it.rect segment.rect) ∨
    Excused s .RouteBroken i none := by
  by_cases h : ∃ k segment, edge.first.val ≤ k ∧ k < edge.first.val + edge.count.val ∧
      s.items.val[k]? = some segment ∧ Meet it.rect segment.rect
  · exact Or.inl h
  refine Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl
    ⟨i, it, edge, hi, hm, he, rfl, fun k segment h1 h2 h3 h4 => h ⟨k, segment, h1, h2, h3, h4⟩⟩))))))

/-- T3 (settled own-route marks): a mark standing on segment span `[lo, hi]` keeps >0 gap from
(and shares no point with) any segment of its edge outside `[lo - 1, hi + 1]` (indeed outside
`[hi - 1, lo + 1]`) and any other mark of its edge on disjoint segments (or involving a head). -/
theorem check_sound_own_marks (i j lo hi : Nat) (it other : scene.Item) (edge : scene.Edge)
    (hi_ : s.items.val[i]? = some it) (hj : s.items.val[j]? = some other)
    (hm : it.role = .Mark) (he : edgeOf s it = some edge) (hsame : other.edge = it.edge)
    (hst : StandsOn s i it edge lo hi)
    (hcond : (other.role = .Segment ∧ (j < hi - 1 ∨ lo + 1 < j)) ∨
      (other.role = .Mark ∧ i ≠ j ∧ ∃ lo2 hi2, StandsOn s j other edge lo2 hi2 ∧
        ((hi < lo2 ∨ hi2 < lo) ∨ IsHead s it edge ∨ IsHead s other edge))) :
    (¬Contact it.rect other.rect ∧ ¬Meet it.rect other.rect) ∨
    Excused s .RouteBroken i (some j) := by
  by_cases hc_ : Contact it.rect other.rect
  swap
  · refine Or.inl ⟨hc_, fun hmeet => hc_ ?_⟩
    obtain ⟨x, y, hx1, hx2⟩ := hmeet
    unfold Mem at hx1 hx2
    exact ⟨by omega, by omega, by omega, by omega⟩
  refine Or.inr ?_
  rcases hcond with ⟨hseg, hspan⟩ | ⟨hm2, hne, lo2, hi2, hst2, hpart⟩
  · exact route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
      ⟨i, j, it, edge, other, lo, hi, hi_, hj, hm, he, hsame, hst, rfl, hc_,
        Or.inl ⟨hseg, hspan⟩⟩)))))
  · rcases Nat.lt_or_gt_of_ne hne with hlt | hlt
    · exact route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
        ⟨i, j, it, edge, other, lo, hi, hi_, hj, hm, he, hsame, hst, rfl, hc_,
          Or.inr ⟨hm2, hlt, lo2, hi2, hst2, hpart⟩⟩)))))
    · have he2 : edgeOf s other = some edge := by unfold edgeOf at he ⊢; rw [hsame]; exact he
      have hc2 : Contact other.rect it.rect := ⟨hc_.2.1, hc_.1, hc_.2.2.2, hc_.2.2.1⟩
      have hpart2 : (hi2 < lo ∨ hi < lo2) ∨ IsHead s other edge ∨ IsHead s it edge := by
        rcases hpart with (h | h) | h | h
        · exact Or.inl (Or.inr h)
        · exact Or.inl (Or.inl h)
        · exact Or.inr (Or.inr h)
        · exact Or.inr (Or.inl h)
      exact excused_symm _ _ _ _ (by simp [EitherOrder]) (route_excused s a v ha hc hv _ _ _
        (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
          ⟨j, i, other, edge, it, lo2, hi2, hj, hi_, hm2, he2, hsame.symm, hst2, rfl, hc2,
            Or.inr ⟨hm, hlt, lo, hi, hst, hpart2⟩⟩))))))

/-- T3: a segment or mark is parted from every box that holds neither end of its edge; the first
segment, the last and a mark may touch, without entering, the box they join. -/
theorem check_sound_through_box (i j : Nat) (it box : scene.Item) (edge : scene.Edge)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some box) (hp : Painted it)
    (he : edgeOf s it = some edge) (hb : box.role = .Box) (hn : ¬HoldsEnd s j edge) :
    ((JoinedTo i it.role edge j → Parted 0 it.rect box.rect) ∧
      (¬JoinedTo i it.role edge j → Parted 1024 it.rect box.rect)) ∨
    Excused s .EdgeThroughBox i (some j) := by
  have report : ∀ c : Int, (∀ least : Int, (JoinedTo i it.role edge j → least = 0) →
      (¬JoinedTo i it.role edge j → least = 1024) → least = c) → Nearer c it.rect box.rect →
      Excused s .EdgeThroughBox i (some j) := by
    intro c sole near
    exact route_excused s a v ha hc hv _ _ _ (Or.inl
      ⟨i, j, it, edge, box, hi, hj, hp, he, hb, rfl, Or.inl
        ⟨hn, fun least joined apart => by rw [sole least joined apart]; exact near⟩⟩)
  by_cases t : JoinedTo i it.role edge j
  · by_cases h : Nearer 0 it.rect box.rect
    · exact Or.inr (report 0 (fun _ joined _ => joined t) h)
    · exact Or.inl ⟨fun _ => parted_of_not_nearer h, fun n => absurd t n⟩
  · by_cases h : Nearer 1024 it.rect box.rect
    · exact Or.inr (report 1024 (fun _ _ apart => apart t) h)
    · exact Or.inl ⟨fun j => absurd j t, fun _ => parted_of_not_nearer h⟩

/-- T3: a segment is parted from each side of the border of a box that holds an end of its edge,
for the sides that run the way the segment does. -/
theorem check_sound_along_border (i j : Nat) (it box : scene.Item) (edge : scene.Edge)
    (side : geom.Rect) (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some box)
    (hs : it.role = .Segment) (he : edgeOf s it = some edge) (hb : box.role = .Box)
    (hh : HoldsEnd s j edge) (hside : RunningSide it.rect box.rect box.slot side) :
    Parted 1024 it.rect side ∨ Excused s .EdgeThroughBox i (some j) := by
  by_cases h : Nearer 1024 it.rect side
  swap
  · exact Or.inl (parted_of_not_nearer h)
  exact Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inl
    ⟨i, j, it, edge, box, hi, hj, Or.inl hs, he, hb, rfl, Or.inr ⟨hh, hs, side, hside, h⟩⟩))

/-- T3: a segment or mark is parted from every label's room. -/
theorem check_sound_over_label (i j : Nat) (it label : scene.Item)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some label) (hp : Painted it)
    (hl : label.role = .Label) :
    Parted 1024 it.rect (roomOf label) ∨ Excused s .EdgeOverLabel i (some j) := by
  by_cases h : Nearer 1024 it.rect (roomOf label)
  swap
  · exact Or.inl (parted_of_not_nearer h)
  exact Or.inr (route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inl
    ⟨i, j, it, label, hi, hj, hp, hl, rfl, h⟩))))

/-- T3: segments and marks of different edges are parted, unless they are two segments that cross
or they are where two edges of one trunk run as one line. -/
theorem check_sound_edges (i j : Nat) (it other : scene.Item) (hij : i ≠ j)
    (hi : s.items.val[i]? = some it) (hj : s.items.val[j]? = some other)
    (hp : Painted it) (hq : Painted other) (hedge : other.edge ≠ it.edge) :
    Parted 1024 it.rect other.rect ∨ SharedTrunk s i it j other ∨ Crossing it other ∨
    Excused s .EdgeOverlap i (some j) := by
  by_cases h : Nearer 1024 it.rect other.rect
  swap
  · exact Or.inl (parted_of_not_nearer h)
  by_cases t : SharedTrunk s i it j other
  · exact Or.inr (Or.inl t)
  by_cases c : Crossing it other
  · exact Or.inr (Or.inr (Or.inl c))
  refine Or.inr (Or.inr (Or.inr ?_))
  rcases Nat.lt_or_gt_of_ne hij with hlt | hlt
  · exact route_excused s a v ha hc hv _ _ _ (Or.inr (Or.inl
      ⟨i, j, it, other, hlt, hi, hj, hp, hq, hedge, t, c, rfl, h⟩))
  · exact excused_symm _ _ _ _ (by simp [EitherOrder]) (route_excused s a v ha hc hv _ _ _
      (Or.inr (Or.inl ⟨j, i, other, it, hlt, hj, hi, hq, hp, Ne.symm hedge,
        fun x => t x.symm, fun x => c x.symm, rfl, h.symm⟩)))

/-! ### Strokes (G001, G002, G013) -/

theorem stroke_excused (rule : scene.Rule) (i : Nat) (j : Option Nat)
    (h : ViolatesStroke s (rule, i, j)) : Excused s rule i j :=
  check_sound s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inl h)))

theorem curve_excused (rule : scene.Rule) (i : Nat) (j : Option Nat)
    (h : ViolatesCurve s (rule, i, j)) : Excused s rule i j :=
  check_sound s a v ha hc hv _ _ _ (Or.inr (Or.inr (Or.inr h)))

/-- G013: for every label and every stroke, no point of the stroke's ink is within the ink gap of
the label's room, unless an exception names the label and the stroke's group. -/
theorem check_sound_strokes (i k : Nat) (it : scene.Item) (st : scene.Stroke)
    (hi : s.items.val[i]? = some it) (hl : it.role = .Label)
    (hk : s.strokes.val[k]? = some st) :
    ¬Comes st (roomOf it) ∨ Excused s .LabelOnStroke i (some st.group.val) := by
  by_cases h : Comes st (roomOf it)
  swap
  · exact Or.inl h
  exact Or.inr (stroke_excused s a v ha hc hv _ _ _
    (Or.inr (Or.inr (Or.inl ⟨i, it, k, st, hi, hl, hk, h, rfl⟩))))

/-- G006 (settled stroke-box rule): no stroke of a non-`PassBox` group comes within `INK_GAP`
of a `Role::Box` that is neither its `parent` nor an ancestor of its `parent`, unless excused. -/
theorem check_sound_stroke_box (i k : Nat) (it : scene.Item) (st : scene.Stroke)
    (hi : s.items.val[i]? = some it) (hb : it.role = .Box)
    (hk : s.strokes.val[k]? = some st) (hblk : BlocksBoxes s st.group.val)
    (hnh : ¬HoldsStroke s i st.parent) :
    ¬Comes st it.rect ∨ Excused s .StrokeThroughBox i (some st.group.val) := by
  by_cases h : Comes st it.rect
  swap
  · exact Or.inl h
  exact Or.inr (stroke_excused s a v ha hc hv _ _ _
    (Or.inr (Or.inr (Or.inr (Or.inl ⟨i, it, k, st, hi, hb, hk, hblk, hnh, h, rfl⟩)))))

/-- G009 (settled stroke-endpoint rule): every `Arrow { from_group, to_group }` stroke group has
at least one stroke, with its first stroke's start touching `from_group` and its last stroke's
end touching `to_group`, unless excused. -/
theorem check_sound_stroke_ends (k : Nat) (entry : scene.StrokeGroup) (fg tg : Usize)
    (hk : s.groups.val[k]? = some entry) (harrow : entry.kind = .Arrow fg tg) :
    ArrowJoined s entry.group.val fg.val tg.val ∨ Excused s .StrokeBroken entry.group.val none := by
  by_cases h : ArrowJoined s entry.group.val fg.val tg.val
  · exact Or.inl h
  exact Or.inr (stroke_excused s a v ha hc hv _ _ _
    (Or.inr (Or.inr (Or.inr (Or.inr ⟨k, entry, fg, tg, hk, harrow, h, rfl⟩)))))

/-- G001: every point of every stroke's ink is in the canvas. -/
theorem check_sound_stroke_canvas (k : Nat) (st : scene.Stroke)
    (hk : s.strokes.val[k]? = some st) :
    (∀ x y, Sweeps st x y → (s.canvas.x0.val : ℚ) ≤ x ∧ x ≤ s.canvas.x1.val ∧
      (s.canvas.y0.val : ℚ) ≤ y ∧ y ≤ s.canvas.y1.val) ∨
    Excused s .StrokeOutsideCanvas st.group.val none := by
  by_cases h : InkWithin s.canvas st
  · exact Or.inl (fun x y swept => sweeps_within h swept)
  exact Or.inr (stroke_excused s a v ha hc hv _ _ _
    (Or.inl ⟨k, st, hk, h, rfl⟩))

/-- G002: every point of the ink of a stroke that belongs to a box is in the box's slot. -/
theorem check_sound_stroke_parent (k : Nat) (st : scene.Stroke) (p : Usize) (parent : scene.Item)
    (hk : s.strokes.val[k]? = some st) (hp : st.parent = some p)
    (hparent : s.items.val[p.val]? = some parent) :
    (∀ x y, Sweeps st x y → (parent.slot.x0.val : ℚ) ≤ x ∧ x ≤ parent.slot.x1.val ∧
      (parent.slot.y0.val : ℚ) ≤ y ∧ y ≤ parent.slot.y1.val) ∨
    Excused s .StrokeOutsideParent st.group.val (some p.val) := by
  by_cases h : HeldByParent s st
  · exact Or.inl (fun x y swept => sweeps_within (h p parent hp hparent) swept)
  refine Or.inr (stroke_excused s a v ha hc hv _ _ _
    (Or.inr (Or.inl ⟨k, st, hk, h, ?_⟩)))
  rw [hp]; rfl

end

end Tympan.Kernel
