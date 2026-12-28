import Aeneas
import Extracted.TympanKernel
import Proofs.Geom
import Proofs.Std

/-!
# Admission

`WellFormed` is what an admitted scene is known to satisfy, stated over item and edge indexes
without reference to the code. `admit_spec` shows that `admit` returns for every scene and that
a scene it admits is unchanged and `WellFormed`.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- Item `i` exists and is a box. -/
def IsBox (s : scene.Scene) (i : Nat) : Prop :=
  ∃ it, s.items.val[i]? = some it ∧ it.role = .Box

/-- Item `i` lies in the segment run of edge `e`. -/
def InRun (s : scene.Scene) (e i : Nat) : Prop :=
  ∃ edge, s.edges.val[e]? = some edge ∧ edge.first.val ≤ i ∧ i < edge.first.val + edge.count.val

/-- What the role of item `i` allows its `edge` to be. -/
def EdgeRef (s : scene.Scene) (i : Nat) (role : scene.Role) : Option Usize → Prop
  | none => role = .Box ∨ role = .Label
  | some e =>
    match role with
    | .Box => False
    | .Label | .Mark => e.val < s.edges.val.length
    | .Segment => InRun s e.val i

structure ItemOk (s : scene.Scene) (i : Nat) (it : scene.Item) : Prop where
  rectInRange : InRange it.rect
  slotInRange : InRange it.slot
  rectOrdered : Ordered it.rect
  slotOrdered : Ordered it.slot
  /-- A segment or a mark reserves exactly its ink. -/
  slotIsRect : it.role = .Segment ∨ it.role = .Mark → it.slot = it.rect
  /-- A box's slot, the inside of its border, is within it. -/
  boxSlot : it.role = .Box → Within it.rect it.slot
  parentIsEarlierBox : ∀ p, it.parent = some p → p.val < i ∧ IsBox s p.val
  edgeRef : EdgeRef s i it.role it.edge

structure EdgeOk (s : scene.Scene) (e : Nat) (edge : scene.Edge) : Prop where
  fromBox : IsBox s edge.«from».val
  toBox : IsBox s edge.to.val
  nonempty : 0 < edge.count.val
  inItems : edge.first.val + edge.count.val ≤ s.items.val.length
  run : ∀ i, edge.first.val ≤ i → i < edge.first.val + edge.count.val →
    ∃ it own, s.items.val[i]? = some it ∧ it.role = .Segment ∧ it.edge = some own ∧ own.val = e

/-- The indexes of an exception are of the kinds its rule reports: items, or for the rules
about strokes, a group and what goes with it. -/
def AllowOk (s : scene.Scene) (al : scene.Allow) : Prop :=
  match al.rule with
  | .LabelOnStroke | .StrokeThroughBox =>
    al.a.val < s.items.val.length ∧ ∃ g, al.b = some g ∧ g.val < 1024
  | .StrokeOutsideCanvas | .StrokeBroken => al.a.val < 1024 ∧ al.b = none
  | .StrokeOutsideParent => al.a.val < 1024 ∧ ∃ p, al.b = some p ∧ p.val < s.items.val.length
  | _ => al.a.val < s.items.val.length ∧ ∀ b, al.b = some b → b.val < s.items.val.length

/-- A point whose coordinates are admitted. -/
def PointInRange (p : geom.Point) : Prop := InRange { x0 := p.x, y0 := p.y, x1 := p.x, y1 := p.y }

/-- What `admit` requires of stroke `k`. -/
structure StrokeOk (s : scene.Scene) (k : Nat) (st : scene.Stroke) : Prop where
  aInRange : PointInRange st.a
  bInRange : PointInRange st.b
  halfNonneg : 0 ≤ st.half.val
  halfSmall : st.half.val ≤ 1048576
  group : st.group.val < 1024
  parentIsBox : ∀ p, st.parent = some p → IsBox s p.val
  /-- Groups do not go back, and a group has one parent. -/
  follows : ∀ before, k ≠ 0 → s.strokes.val[k - 1]? = some before →
    before.group.val < st.group.val ∨ (before.group = st.group ∧ before.parent = st.parent)

/-- What `admit` requires of stroke group entry `k`. -/
structure GroupOk (s : scene.Scene) (k : Nat) (g : scene.StrokeGroup) : Prop where
  group : g.group.val < 1024
  kindOk : ∀ fg tg, g.kind = .Arrow fg tg → fg.val < 1024 ∧ tg.val < 1024
  follows : ∀ before, k ≠ 0 → s.groups.val[k - 1]? = some before → before.group.val < g.group.val

/-- The largest canvas side in sub-units. -/
def canvasLimit : Int := 67108864

structure WellFormed (s : scene.Scene) : Prop where
  itemCount : s.items.val.length ≤ 4096
  allowCount : s.allows.val.length ≤ 65536
  clearance : 0 ≤ s.clearance.val
  canvasInRange : InRange s.canvas
  canvasOrdered : Ordered s.canvas
  canvasWidth : s.canvas.x1.val - s.canvas.x0.val ≤ canvasLimit
  canvasHeight : s.canvas.y1.val - s.canvas.y0.val ≤ canvasLimit
  items : ∀ i it, s.items.val[i]? = some it → ItemOk s i it
  edges : ∀ e edge, s.edges.val[e]? = some edge → EdgeOk s e edge
  allows : ∀ al ∈ s.allows.val, AllowOk s al
  strokeCount : s.strokes.val.length ≤ 65536
  strokes : ∀ k st, s.strokes.val[k]? = some st → StrokeOk s k st
  groupCount : s.groups.val.length ≤ 1024
  groups : ∀ k g, s.groups.val[k]? = some g → GroupOk s k g

/-! ## Derived equalities -/

theorem role_eq_spec (a b : scene.Role) :
    scene.Role.Insts.CoreCmpPartialEqRole.eq a b ⦃ r => (r = true ↔ a = b) ⦄ := by
  unfold scene.Role.Insts.CoreCmpPartialEqRole.eq
  cases a <;> cases b <;>
    simp [WP.spec_ok, read_discriminant, scene.Role.read_discriminant] <;> scalar_tac

theorem rect_eq_spec (a b : geom.Rect) :
    geom.Rect.Insts.CoreCmpPartialEqRect.eq a b ⦃ r => (r = true → a = b) ⦄ := by
  unfold geom.Rect.Insts.CoreCmpPartialEqRect.eq
  obtain ⟨a0, a1, a2, a3⟩ := a
  obtain ⟨b0, b1, b2, b3⟩ := b
  repeat' split
  all_goals simp_all [WP.spec_ok]

theorem same_index_spec (a b : Option Usize) :
    scene.same_index a b ⦃ r => (r = true ↔ a = b) ⦄ := by
  unfold scene.same_index
  cases a <;> cases b <;> simp [WP.spec_ok]

/-! ## The predicates of `admit` -/

theorem is_box_spec (s : scene.Scene) (i : Usize) :
    scene.is_box s i ⦃ r => (r = true → IsBox s i.val) ⦄ := by
  unfold scene.is_box IsBox
  have h := role_eq_spec
  step*
  refine ⟨item, ?_, ?_⟩ <;> simp_all

theorem is_segment_of_spec (s : scene.Scene) (i e : Usize) :
    scene.is_segment_of s i e ⦃ r => (r = true →
      ∃ it own, s.items.val[i.val]? = some it ∧ it.role = .Segment ∧ it.edge = some own ∧
        own.val = e.val) ⦄ := by
  unfold scene.is_segment_of
  have h := role_eq_spec
  have h' := same_index_spec
  step*
  refine ⟨item, e, ?_, ?_, ?_, rfl⟩ <;> simp_all

theorem run_ok_spec (s : scene.Scene) (e first end' : Usize) :
    scene.run_ok s e first end' ⦃ r => (r = true → ∀ i, first.val ≤ i → i < end'.val →
      ∃ it own, s.items.val[i]? = some it ∧ it.role = .Segment ∧ it.edge = some own ∧
        own.val = e.val) ⦄ := by
  unfold scene.run_ok scene.run_ok_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => end'.val - i.val)
    (inv := fun i : Usize => first.val ≤ i.val ∧ ∀ k, first.val ≤ k → k < i.val →
      k < end'.val → ∃ it own, s.items.val[k]? = some it ∧ it.role = .Segment ∧
        it.edge = some own ∧ own.val = e.val)
  · intro i hinv
    unfold scene.run_ok_loop.body
    have h := is_segment_of_spec
    step*
    have hi : i.val < end'.val := by scalar_tac
    have he : end'.val ≤ Usize.max := by scalar_tac
    refine ⟨by omega, fun k hk1 hk2 hk3 => ?_, by omega⟩
    by_cases hk : k = i.val
    · subst hk; exact b_post (by assumption)
    · exact hinv.2 k hk1 (by omega) hk3
  · exact ⟨le_rfl, fun k h1 h2 => by omega⟩

theorem in_run_spec (s : scene.Scene) (e i : Usize) :
    scene.in_run s e i ⦃ r => (r = true → InRun s e.val i.val) ⦄ := by
  unfold scene.in_run InRun
  step*
  intro hlt
  refine ⟨edge, by simp_all, by scalar_tac, by simp_all <;> scalar_tac⟩

theorem item_edge_ok_spec (s : scene.Scene) (i : Usize) (it : scene.Item) :
    scene.item_edge_ok s i it ⦃ r => (r = true → EdgeRef s i.val it.role it.edge) ⦄ := by
  unfold scene.item_edge_ok EdgeRef
  have h := in_run_spec
  step*
  all_goals (cases he : it.edge <;> simp_all)

theorem parent_ok_spec (s : scene.Scene) (i : Usize) (parent : Option Usize) :
    scene.parent_ok s i parent ⦃ r => (r = true → ∀ p, parent = some p →
      p.val < i.val ∧ IsBox s p.val) ⦄ := by
  unfold scene.parent_ok
  have h := is_box_spec
  step*

theorem slot_ok_spec (it : scene.Item) :
    scene.slot_ok it ⦃ r => (r = true →
      (it.role = .Segment ∨ it.role = .Mark → it.slot = it.rect) ∧
      (it.role = .Box → Within it.rect it.slot)) ⦄ := by
  unfold scene.slot_ok
  have h := rect_eq_spec
  have hc := contains_spec
  step*

theorem item_refusal_spec (s : scene.Scene) (i : Usize) (it : scene.Item) :
    scene.item_refusal s i it ⦃ r => (r = none → ItemOk s i.val it) ⦄ := by
  unfold scene.item_refusal
  have h1 := in_range_spec
  have h2 := ordered_spec
  have h3 := slot_ok_spec
  have h4 := parent_ok_spec
  have h5 := item_edge_ok_spec
  step*
  intro _
  constructor <;> simp_all

theorem refused_item_spec (s : scene.Scene) :
    scene.refused_item s ⦃ r => (r = none →
      ∀ i it, s.items.val[i]? = some it → ItemOk s i it) ⦄ := by
  unfold scene.refused_item scene.refused_item_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.items.val.length - i.val)
    (inv := fun i : Usize => ∀ k it, k < i.val → s.items.val[k]? = some it → ItemOk s k it)
  · intro i hinv
    unfold scene.refused_item_loop.body
    have h := item_refusal_spec
    step*
    case h2 =>
      intro _
      exact all_below hinv (by scalar_tac)
    all_goals
      have hi : i.val < s.items.val.length := by scalar_tac
      have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
      have hn : i2.val = i.val + 1 := by scalar_tac
      refine ⟨hn ▸ extend_below (P := fun k x => ItemOk s k x) hinv (fun x hx => ?_), by omega⟩
      simp_all
  · intro k it h; simp at h

theorem edge_ok_spec (s : scene.Scene) (e : Usize) (edge : scene.Edge) :
    scene.edge_ok s e edge ⦃ r => (r = true → EdgeOk s e.val edge) ⦄ := by
  unfold scene.edge_ok
  have h := is_box_spec
  have h' := run_ok_spec
  step*
  have hz : edge.first.val + edge.count.val ≤ Usize.max ∧
      «end».val = edge.first.val + edge.count.val := by
    subst_vars; simp at o_post; exact ⟨o_post.1, o_post.2.1⟩
  refine ⟨b_post (by assumption), b1_post (by assumption), by scalar_tac, by scalar_tac,
    fun i h1 h2 => r_post (by assumption) i h1 (by omega)⟩

theorem refused_edge_spec (s : scene.Scene) :
    scene.refused_edge s ⦃ r => (r = none →
      ∀ e edge, s.edges.val[e]? = some edge → EdgeOk s e edge) ⦄ := by
  unfold scene.refused_edge scene.refused_edge_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.edges.val.length - i.val)
    (inv := fun i : Usize => ∀ k edge, k < i.val → s.edges.val[k]? = some edge → EdgeOk s k edge)
  · intro i hinv
    unfold scene.refused_edge_loop.body
    have h := edge_ok_spec
    step*
    case h2 =>
      intro _
      exact all_below hinv (by scalar_tac)
    all_goals
      have hi : i.val < s.edges.val.length := by scalar_tac
      have hmax : s.edges.val.length ≤ Usize.max := by scalar_tac
      have hn : e1.val = i.val + 1 := by scalar_tac
      refine ⟨hn ▸ extend_below (P := fun k x => EdgeOk s k x) hinv (fun x hx => ?_), by omega⟩
      simp_all
  · intro k it h; simp at h

theorem some_below_spec (b : Option Usize) (limit : Usize) :
    scene.some_below b limit ⦃ r => (r = true → ∃ x, b = some x ∧ x.val < limit.val) ⦄ := by
  unfold scene.some_below
  cases b with
  | none => simp [WP.spec_ok]
  | some x => simp only [WP.spec_ok]; intro h; exact ⟨x, rfl, by simp_all⟩

theorem allow_ok_spec (s : scene.Scene) (al : scene.Allow) :
    scene.allow_ok s al ⦃ r => (r = true → AllowOk s al) ⦄ := by
  have group : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  have items : (alloc.vec.Vec.len s.items).val = s.items.val.length := by simp
  have pair : ∀ (second : Result Bool),
      (second ⦃ r => r = true → ∀ b, al.b = some b → b.val < s.items.val.length ⦄) →
      (do
        let second ← second
        if al.a < alloc.vec.Vec.len s.items then ok second else ok false)
        ⦃ r => r = true → al.a.val < s.items.val.length ∧
          ∀ b, al.b = some b → b.val < s.items.val.length ⦄ := by
    intro second h
    apply WP.spec_bind h
    intro r hr
    split
    · simp only [WP.spec_ok]
      intro t
      exact ⟨by scalar_tac, hr t⟩
    · simp [WP.spec_ok]
  have second : (match al.b with
        | none => ok true
        | some b => ok (decide (b < alloc.vec.Vec.len s.items)))
      ⦃ r => r = true → ∀ b, al.b = some b → b.val < s.items.val.length ⦄ := by
    cases hb : al.b with
    | none => simp [WP.spec_ok]
    | some x =>
      simp only [WP.spec_ok]
      intro h b e
      cases e
      simp only [decide_eq_true_eq] at h
      scalar_tac
  unfold scene.allow_ok AllowOk
  cases hrule : al.rule <;> dsimp only <;> try exact pair _ second
  case StrokeOutsideCanvas =>
    split
    · simp only [WP.spec_ok]
      intro h
      exact ⟨by scalar_tac, by cases hb : al.b <;> simp_all [core.option.Option.is_none]⟩
    · simp [WP.spec_ok]
  case StrokeOutsideParent =>
    split
    · refine WP.spec_mono (some_below_spec _ _) (fun r hr h => ?_)
      obtain ⟨x, h1, h2⟩ := hr h
      exact ⟨by scalar_tac, x, h1, by scalar_tac⟩
    · simp [WP.spec_ok]
  case LabelOnStroke =>
    split
    · refine WP.spec_mono (some_below_spec _ _) (fun r hr h => ?_)
      obtain ⟨x, h1, h2⟩ := hr h
      exact ⟨by scalar_tac, x, h1, by scalar_tac⟩
    · simp [WP.spec_ok]
  case StrokeThroughBox =>
    split
    · refine WP.spec_mono (some_below_spec _ _) (fun r hr h => ?_)
      obtain ⟨x, h1, h2⟩ := hr h
      exact ⟨by scalar_tac, x, h1, by scalar_tac⟩
    · simp [WP.spec_ok]
  case StrokeBroken =>
    split
    · simp only [WP.spec_ok]
      intro h
      exact ⟨by scalar_tac, by cases hb : al.b <;> simp_all [core.option.Option.is_none]⟩
    · simp [WP.spec_ok]

theorem refused_allow_spec (s : scene.Scene) :
    scene.refused_allow s ⦃ r => (r = none → ∀ al ∈ s.allows.val, AllowOk s al) ⦄ := by
  unfold scene.refused_allow scene.refused_allow_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.allows.val.length - i.val)
    (inv := fun i : Usize => ∀ k al, k < i.val → s.allows.val[k]? = some al → AllowOk s al)
  · intro i hinv
    unfold scene.refused_allow_loop.body
    have h := allow_ok_spec
    step*
    case h2 =>
      intro _ al hm
      obtain ⟨k, hk⟩ := List.mem_iff_getElem?.mp hm
      exact all_below hinv (by scalar_tac) k al hk
    all_goals
      have hi : i.val < s.allows.val.length := by scalar_tac
      have hmax : s.allows.val.length ≤ Usize.max := by scalar_tac
      have hn : k1.val = i.val + 1 := by scalar_tac
      refine ⟨hn ▸ extend_below (P := fun _ al => AllowOk s al) hinv (fun x hx => ?_), by omega⟩
      simp_all
  · intro k it h; simp at h

/-! ## The strokes -/

theorem point_in_range_spec (p : geom.Point) :
    scene.point_in_range p ⦃ r => (r = true → PointInRange p) ⦄ := by
  unfold scene.point_in_range PointInRange
  exact WP.spec_mono (in_range_spec _) (fun r hr h => hr.mp h)

theorem half_ok_spec (half : I32) :
    scene.half_ok half ⦃ r => (r = true → 0 ≤ half.val ∧ half.val ≤ 1048576) ⦄ := by
  unfold scene.half_ok
  split
  · simp [WP.spec_ok]
  · have limit : scene.HALF_LIMIT.val = 1048576 := by simp [global_simps, scene.HALF_LIMIT]
    simp only [WP.spec_ok, decide_eq_true_eq]
    intro t
    scalar_tac

theorem stroke_parent_ok_spec (s : scene.Scene) (parent : Option Usize) :
    scene.stroke_parent_ok s parent ⦃ r => (r = true → ∀ p, parent = some p → IsBox s p.val) ⦄ := by
  unfold scene.stroke_parent_ok
  cases parent with
  | none => simp [WP.spec_ok]
  | some q =>
    refine WP.spec_mono (is_box_spec s q) (fun r hr h p e => ?_)
    cases e
    exact hr h

theorem follows_spec (s : scene.Scene) (k : Usize) (st : scene.Stroke) :
    scene.follows s k st ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.strokes.val[k.val - 1]? = some before →
      before.group.val < st.group.val ∨ (before.group = st.group ∧ before.parent = st.parent)) ⦄ := by
  unfold scene.follows
  split
  · simp only [WP.spec_ok]
    intro _ before h0
    exact absurd (by scalar_tac : k.val = 0) h0
  · simp only [lift, Std.bind_ok, slice_get_eq, vec_deref_val]
    have hi : (core.num.Usize.saturating_sub k 1#usize).val = k.val - 1 := by
      rw [sat_sub_val]; rfl
    rw [hi]
    cases hb : s.strokes.val[k.val - 1]? with
    | none => simp [WP.spec_ok]
    | some before =>
      dsimp only
      split
      · rename_i e
        refine WP.spec_mono (same_index_spec _ _) (fun r hr t b' _ h => ?_)
        cases h
        exact Or.inr ⟨e, hr.mp t⟩
      · simp only [WP.spec_ok, decide_eq_true_eq]
        intro t b' _ h
        cases h
        exact Or.inl (by scalar_tac)

theorem stroke_ok_spec (s : scene.Scene) (k : Usize) (st : scene.Stroke) :
    scene.stroke_ok s k st ⦃ r => (r = true → StrokeOk s k.val st) ⦄ := by
  unfold scene.stroke_ok
  have group : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  have h1 := point_in_range_spec
  have h2 := half_ok_spec
  have h3 := stroke_parent_ok_spec
  have h4 := follows_spec
  step*
  have a := b_post (by assumption)
  have b := b1_post (by assumption)
  have c := b2_post (by assumption)
  have d := b3_post (by assumption)
  exact ⟨a, b, c.1, c.2, by scalar_tac, d, r_post r_post1⟩

theorem refused_stroke_spec (s : scene.Scene) :
    scene.refused_stroke s ⦃ r => (r = none → s.strokes.val.length ≤ 65536 ∧
      ∀ k st, s.strokes.val[k]? = some st → StrokeOk s k st) ⦄ := by
  have limit : scene.STROKE_LIMIT.val = 65536 := by simp [global_simps, scene.STROKE_LIMIT]
  unfold scene.refused_stroke
  dsimp only
  split
  · simp [WP.spec_ok]
  have hlen : s.strokes.val.length ≤ 65536 := by scalar_tac
  unfold scene.refused_stroke_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.strokes.val.length - i.val)
    (inv := fun i : Usize => ∀ k st, k < i.val → s.strokes.val[k]? = some st → StrokeOk s k st)
  · intro i hinv
    unfold scene.refused_stroke_loop.body
    have h := stroke_ok_spec
    step*
    case h2 =>
      intro _
      exact ⟨hlen, all_below hinv (by scalar_tac)⟩
    all_goals
      have hi : i.val < s.strokes.val.length := by scalar_tac
      have hmax : s.strokes.val.length ≤ Usize.max := by scalar_tac
      have hn : k1.val = i.val + 1 := by scalar_tac
      refine ⟨hn ▸ extend_below (P := fun k x => StrokeOk s k x) hinv (fun x hx => ?_), by omega⟩
      simp_all
  · intro k it h; simp at h

theorem group_follows_spec (s : scene.Scene) (k : Usize) (entry : scene.StrokeGroup) :
    scene.group_follows s k entry ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.groups.val[k.val - 1]? = some before → before.group.val < entry.group.val) ⦄ := by
  unfold scene.group_follows
  split
  · simp only [WP.spec_ok]
    intro _ before h0
    exact absurd (by scalar_tac : k.val = 0) h0
  · simp only [lift, Std.bind_ok, slice_get_eq, vec_deref_val]
    have hi : (core.num.Usize.saturating_sub k 1#usize).val = k.val - 1 := by
      rw [sat_sub_val]; rfl
    rw [hi]
    cases hb : s.groups.val[k.val - 1]? with
    | none => simp [WP.spec_ok]
    | some before =>
      simp only [WP.spec_ok, decide_eq_true_eq]
      intro t b' _ h
      cases h
      scalar_tac

theorem group_kind_ok_spec (kind : scene.StrokeGroupKind) :
    scene.group_kind_ok kind ⦃ r => (r = true →
      ∀ fg tg, kind = .Arrow fg tg → fg.val < 1024 ∧ tg.val < 1024) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.group_kind_ok
  cases kind with
  | Line => simp [WP.spec_ok]
  | PassBox => simp [WP.spec_ok]
  | Arrow fg tg =>
    dsimp only
    split
    · simp only [WP.spec_ok, decide_eq_true_eq]
      intro h2 fg' tg' heq
      cases heq
      exact ⟨by scalar_tac, by scalar_tac⟩
    · simp [WP.spec_ok]

theorem group_ok_spec (s : scene.Scene) (k : Usize) (entry : scene.StrokeGroup) :
    scene.group_ok s k entry ⦃ r => (r = true → GroupOk s k.val entry) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.group_ok
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (group_kind_ok_spec entry.kind)
  intro b hb
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_mono (group_follows_spec s k entry)
  intro c hc htrue
  exact ⟨by scalar_tac, hb (by assumption), hc htrue⟩

theorem refused_group_spec (s : scene.Scene) :
    scene.refused_group s ⦃ r => (r = none → s.groups.val.length ≤ 1024 ∧
      ∀ k g, s.groups.val[k]? = some g → GroupOk s k g) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.refused_group
  dsimp only
  split
  · simp [WP.spec_ok]
  have hlen : s.groups.val.length ≤ 1024 := by scalar_tac
  unfold scene.refused_group_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.groups.val.length - i.val)
    (inv := fun i : Usize => ∀ k g, k < i.val → s.groups.val[k]? = some g → GroupOk s k g)
  · intro i hinv
    unfold scene.refused_group_loop.body
    dsimp only
    split
    swap
    · have hge : s.groups.val.length ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _
      exact ⟨hlen, all_below hinv hge⟩
    have hi : i.val < s.groups.val.length := by scalar_tac
    have hmax : s.groups.val.length ≤ Usize.max := by scalar_tac
    have hget : s.groups.val[i.val]? = some s.groups.val[i.val] := List.getElem?_eq_getElem hi
    simp only [slice_get_eq, vec_deref_val, hget, Std.bind_ok]
    apply WP.spec_bind (group_ok_spec s i s.groups.val[i.val])
    intro b hb
    split
    · apply WP.spec_bind (sat_add_spec i 1#usize)
      intro k1 hk1
      have hn : k1.val = i.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨hn ▸ extend_below (P := fun k x => GroupOk s k x) hinv (fun x hx => ?_), by omega⟩
      cases hget.symm.trans hx
      exact hb (by assumption)
    · simp [WP.spec_ok]
  · intro k g h; simp at h

/-! ## `admit` -/

theorem canvas_limit_val : scene.CANVAS_LIMIT ⦃ v => v.val = canvasLimit ⦄ := by
  unfold scene.CANVAS_LIMIT CANVAS_LIMIT_UNITS SUBUNITS_PER_UNIT canvasLimit
  step*

theorem canvas_ok_spec (c : geom.Rect) :
    scene.canvas_ok c ⦃ r => (r = true → InRange c ∧ Ordered c ∧
      c.x1.val - c.x0.val ≤ canvasLimit ∧ c.y1.val - c.y0.val ≤ canvasLimit) ⦄ := by
  unfold scene.canvas_ok
  have h1 := in_range_spec
  have h2 := ordered_spec
  have h3 := width_exact
  have h4 := height_exact
  have h5 := canvas_limit_val
  step*
  intro h
  refine ⟨b_post.mp (by assumption), b1_post.mp (by assumption), ?_, ?_⟩ <;>
    simp_all <;> scalar_tac

theorem first_refusal_spec (s : scene.Scene) :
    scene.first_refusal s ⦃ r => (r = none → WellFormed s) ⦄ := by
  unfold scene.first_refusal scene.ITEM_LIMIT scene.ALLOW_LIMIT
  have h1 := canvas_ok_spec
  have h2 := refused_item_spec
  have h3 := refused_edge_spec
  have h4 := refused_allow_spec
  have h5 := refused_stroke_spec
  have h6 := refused_group_spec
  step*
  have hc := b_post (by assumption)
  exact ⟨by scalar_tac, by scalar_tac, by scalar_tac, hc.1, hc.2.1, hc.2.2.1, hc.2.2.2,
    o_post (by assumption), o1_post (by assumption), o2_post (by assumption),
    (o3_post (by assumption)).1, (o3_post (by assumption)).2,
    (r_post (by assumption)).1, (r_post (by assumption)).2⟩

/-- `admit` returns for every scene, and a scene it admits is unchanged and `WellFormed`. -/
theorem admit_spec (s : scene.Scene) :
    scene.admit s ⦃ r => ∀ a, r = .Ok a → a.scene = s ∧ WellFormed s ⦄ := by
  unfold scene.admit
  have h := first_refusal_spec
  step*

/-- Every edge has a segment of its own, so a well-formed scene has no more edges than
items. -/
theorem edges_le_items (s : scene.Scene) (h : WellFormed s) :
    s.edges.val.length ≤ s.items.val.length := by
  have hfirst : ∀ e (he : e < s.edges.val.length),
      ∃ it own, s.items.val[(s.edges.val[e]).first.val]? = some it ∧ it.role = .Segment ∧
        it.edge = some own ∧ own.val = e := by
    intro e he
    have ok := h.edges e _ (List.getElem?_eq_getElem he)
    have := ok.nonempty
    exact ok.run _ (le_refl _) (by omega)
  let first : Nat → Nat := fun e => (s.edges.val[e]?.map (fun x => x.first.val)).getD 0
  have hsub : (Finset.range s.edges.val.length).image first ⊆
      Finset.range s.items.val.length := by
    intro k hk
    obtain ⟨e, he, rfl⟩ := Finset.mem_image.mp hk
    have he' := Finset.mem_range.mp he
    obtain ⟨it, own, hit, _⟩ := hfirst e he'
    have : first e = (s.edges.val[e]).first.val := by simp [first, List.getElem?_eq_getElem he']
    rw [this, Finset.mem_range]
    exact (List.getElem?_eq_some_iff.mp hit).1
  have hinj : Set.InjOn first (Finset.range s.edges.val.length) := by
    intro a ha b hb hab
    have ha' := Finset.mem_range.mp ha
    have hb' := Finset.mem_range.mp hb
    obtain ⟨it, own, hit, _, hown, hoa⟩ := hfirst a ha'
    obtain ⟨it', own', hit', _, hown', hob⟩ := hfirst b hb'
    have e1 : first a = (s.edges.val[a]).first.val := by simp [first, List.getElem?_eq_getElem ha']
    have e2 : first b = (s.edges.val[b]).first.val := by simp [first, List.getElem?_eq_getElem hb']
    rw [e1, e2] at hab
    rw [hab, hit'] at hit
    cases hit
    rw [hown'] at hown
    cases hown
    omega
  have := Finset.card_le_card hsub
  rwa [Finset.card_image_of_injOn hinj, Finset.card_range, Finset.card_range] at this

end Tympan.Kernel
