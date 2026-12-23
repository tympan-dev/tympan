import Proofs.Check

/-!
# The route rules return

The route rules add findings and never remove any. That is all the box and label theorems need
of them; what they find is the subject of later theorems.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- Nothing is claimed about what is reported. -/
abbrev nothing : Subject → Prop := fun _ => False

theorem keeps (out : List scene.Finding) (k : Nat) : Appends out out k nothing :=
  Appends.refl (fun _ h => h)

theorem same_index_total (a b : Option Usize) : scene.same_index a b ⦃ _ => True ⦄ := by
  apply WP.spec_mono (same_index_spec a b); simp

theorem ancestor_total (s : scene.Scene) (hs : ParentsEarlier s) (a d : Usize) :
    check.is_ancestor s a d ⦃ _ => True ⦄ := by
  apply WP.spec_mono (is_ancestor_spec s hs a d); simp

theorem axis_total (r : geom.Rect) : route.axis r ⦃ _ => True ⦄ := by
  unfold route.axis
  apply WP.spec_bind (width_spec r)
  intro w _
  apply WP.spec_bind (height_spec r)
  intro h _
  repeat' split
  all_goals simp [WP.spec_ok]

theorem goes_past_total (a b c d e : I32) : route.goes_past a b c d e ⦃ _ => True ⦄ := by
  unfold route.goes_past
  simp only [lift, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem crosses_total (a b : geom.Rect) : route.crosses a b ⦃ _ => True ⦄ := by
  unfold route.crosses
  obtain ⟨o, ho, _⟩ := returns (axis_total a)
  obtain ⟨o', ho', _⟩ := returns (axis_total b)
  obtain ⟨h, hh, _⟩ := returns (height_spec a)
  obtain ⟨w, hw, _⟩ := returns (width_spec b)
  simp only [ho, ho', hh, hw, Std.bind_ok]
  obtain ⟨x, hx, _⟩ := returns (goes_past_total a.x0 a.x1 b.x0 b.x1 h)
  obtain ⟨y, hy, _⟩ := returns (goes_past_total b.y0 b.y1 a.y0 a.y1 w)
  simp only [hx, hy, Std.bind_ok]
  rcases o with _ | ⟨_ | _⟩ <;> rcases o' with _ | ⟨_ | _⟩ <;> cases x <;> simp [WP.spec_ok]

theorem cross_total (a b : geom.Rect) : route.cross a b ⦃ _ => True ⦄ := by
  unfold route.cross
  obtain ⟨x, hx, _⟩ := returns (crosses_total a b)
  obtain ⟨y, hy, _⟩ := returns (crosses_total b a)
  simp only [hx, hy, Std.bind_ok]
  cases x <;> simp [WP.spec_ok]

theorem is_crossing_total (a b : scene.Item) : route.is_crossing a b ⦃ _ => True ⦄ := by
  unfold route.is_crossing
  obtain ⟨x, hx, _⟩ := returns (role_eq_spec a.role .Segment)
  obtain ⟨y, hy, _⟩ := returns (role_eq_spec b.role .Segment)
  obtain ⟨z, hz, _⟩ := returns (cross_total a.rect b.rect)
  simp only [hx, hy, hz, Std.bind_ok]
  cases x <;> cases y <;> simp [WP.spec_ok]

theorem painted_total (role : scene.Role) : route.is_painted_route role ⦃ _ => True ⦄ := by
  unfold route.is_painted_route
  cases role <;> simp [WP.spec_ok]

theorem edge_of_total (s : scene.Scene) (it : scene.Item) : route.edge_of s it ⦃ _ => True ⦄ := by
  unfold route.edge_of
  split
  · simp [WP.spec_ok]
  · simp only [slice_get_eq, Std.bind_ok]
    split <;> simp [WP.spec_ok]

theorem same_trunk_total (a b : Option U32) : route.same_trunk a b ⦃ _ => True ⦄ := by
  unfold route.same_trunk
  cases a <;> cases b <;> simp [WP.spec_ok]

theorem share_trunk_total (s : scene.Scene) (a b : scene.Item) :
    route.share_trunk s a b ⦃ _ => True ⦄ := by
  unfold route.share_trunk
  obtain ⟨x, hx, _⟩ := returns (edge_of_total s a)
  obtain ⟨y, hy, _⟩ := returns (edge_of_total s b)
  simp only [hx, hy, Std.bind_ok]
  cases x with
  | none => simp [WP.spec_ok]
  | some first =>
    cases y with
    | none => simp [WP.spec_ok]
    | some second =>
      obtain ⟨z, hz, _⟩ := returns (same_trunk_total first.trunk second.trunk)
      simp only [hz, Std.bind_ok]
      repeat' split
      all_goals simp [WP.spec_ok]

/-- A call that only chooses between pushing one finding and doing nothing: peel its total calls
and its branches until that is what is left. It survives changes to the conditions. -/
theorem push_one {out : alloc.vec.Vec scene.Finding} (f : scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) :
    alloc.vec.Vec.push out f ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  rw [hr]
  exact ⟨[_], rfl, by simp, fun _ h => h.elim⟩

theorem leaves (out : alloc.vec.Vec scene.Finding) (k : Nat) :
    (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Appends out.val r.val k nothing ⦄ := by
  simp only [WP.spec_ok]; exact keeps _ _

theorem has_area_total (r : geom.Rect) : route.has_area r ⦃ _ => True ⦄ := by
  unfold route.has_area
  apply WP.spec_bind (width_spec r)
  intro w _
  split
  · apply WP.spec_bind (height_spec r)
    intro h _
    simp [WP.spec_ok]
  · simp [WP.spec_ok]

theorem gap_x_total (a b : geom.Rect) : geom.gap_x a b ⦃ _ => True ⦄ := by
  apply WP.spec_mono (gap_x_spec a b); simp

theorem gap_y_total (a b : geom.Rect) : geom.gap_y a b ⦃ _ => True ⦄ := by
  apply WP.spec_mono (gap_y_spec a b); simp

theorem require_clear_spec (rule : scene.Rule) (least : I32) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_clear rule least i j a b out ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
  unfold route.require_clear
  obtain ⟨x, hx, _⟩ := returns (gap_x_total a b)
  obtain ⟨y, hy, _⟩ := returns (gap_y_total a b)
  obtain ⟨m, hm, _⟩ := returns (has_area_total a)
  obtain ⟨n, hn, _⟩ := returns (has_area_total b)
  simp only [hx, hy, hm, hn, Std.bind_ok, lift]
  repeat' split
  all_goals first | exact leaves _ _ | exact push_one _ room

theorem require_disjoint_spec (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_disjoint rule i j a b out ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
  unfold route.require_disjoint
  apply WP.spec_bind (intersection_spec a b)
  intro o _
  cases o with
  | none => exact leaves _ _
  | some c =>
    apply WP.spec_bind (width_spec c)
    intro dx _
    apply WP.spec_bind (height_spec c)
    intro dy _
    exact push_one _ room

/-- A loop over the items whose every turn adds at most `K` findings. -/
theorem items_loop_spec (s : scene.Scene)
    (body : alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (K : Nat)
    (hk : k.val ≤ s.items.val.length)
    (room : out.val.length + s.items.val.length * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), i.val ≤ s.items.val.length →
      (i.val < s.items.val.length → o.val.length + K ≤ Usize.max) →
      body o i ⦃ r => match r with
        | .done o' => s.items.val.length ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < s.items.val.length ∧ i'.val = i.val + 1 ∧
            Appends o.val o'.val K nothing ⦄) :
    loop (fun (o, i) => body o i) (out, k)
      ⦃ r => Appends out.val r.val (s.items.val.length * K) nothing ⦄ := by
  have hle : (s.items.val.length - k.val) * K ≤ s.items.val.length * K :=
    Nat.mul_le_mul_right _ (by omega)
  refine WP.spec_mono (scan_spec body out k s.items.val.length K (fun _ => nothing) hk
    (by omega) turn) (fun r hr => hr.weaken hle (fun _ h => h.elim))

/-- `items_loop_spec` for a loop that also carries a value. -/
theorem items_carry_loop_spec {C : Type} (c : C) (s : scene.Scene)
    (body : C → alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (K : Nat)
    (hk : k.val ≤ s.items.val.length)
    (room : out.val.length + s.items.val.length * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), i.val ≤ s.items.val.length →
      (i.val < s.items.val.length → o.val.length + K ≤ Usize.max) →
      body c o i ⦃ r => match r with
        | .done o' => s.items.val.length ≤ i.val ∧ o' = o
        | .cont (c', o', i') => c' = c ∧ i.val < s.items.val.length ∧ i'.val = i.val + 1 ∧
            Appends o.val o'.val K nothing ⦄) :
    loop (fun (c, o, i) => body c o i) (c, out, k)
      ⦃ r => Appends out.val r.val (s.items.val.length * K) nothing ⦄ := by
  have hle : (s.items.val.length - k.val) * K ≤ s.items.val.length * K :=
    Nat.mul_le_mul_right _ (by omega)
  refine WP.spec_mono (scan_carry_spec c body out k s.items.val.length K (fun _ => nothing) hk
    (by omega) turn) (fun r hr => hr.weaken hle (fun _ h => h.elim))

/-! ## G006 -/

theorem last_of_total (edge : scene.Edge) : route.last_of edge ⦃ _ => True ⦄ := by
  unfold route.last_of
  simp [lift, WP.spec_ok]

theorem near_total (a b : geom.Rect) : route.near a b ⦃ _ => True ⦄ := by
  unfold route.near
  obtain ⟨m, hm, _⟩ := returns (has_area_total a)
  obtain ⟨n, hn, _⟩ := returns (has_area_total b)
  obtain ⟨x, hx, _⟩ := returns (gap_x_total a b)
  obtain ⟨y, hy, _⟩ := returns (gap_y_total a b)
  simp only [hm, hn, hx, hy, Std.bind_ok]
  repeat' split
  all_goals simp [WP.spec_ok]

theorem run_along_total (segment outer inner : geom.Rect) :
    route.run_along segment outer inner ⦃ _ => True ⦄ := by
  unfold route.run_along
  have near : ∀ side, ∃ b, route.near segment side = ok b := fun side =>
    let ⟨b, hb, _⟩ := returns (near_total segment side)
    ⟨b, hb⟩
  obtain ⟨w, hw, _⟩ := returns (width_spec segment)
  obtain ⟨h, hh, _⟩ := returns (height_spec segment)
  obtain ⟨b1, h1⟩ := near { outer with y1 := inner.y0 }
  obtain ⟨b2, h2⟩ := near { outer with y0 := inner.y1 }
  obtain ⟨b3, h3⟩ := near { outer with x1 := inner.x0 }
  obtain ⟨b4, h4⟩ := near { outer with x0 := inner.x1 }
  simp only [hw, hh, h1, h2, h3, h4, Std.bind_ok]
  repeat' split
  all_goals simp [WP.spec_ok]

theorem holds_an_end_total (s : scene.Scene) (hs : ParentsEarlier s) (j : Usize)
    (edge : scene.Edge) : route.holds_an_end s j edge ⦃ _ => True ⦄ := by
  unfold route.holds_an_end
  obtain ⟨x, hx, _⟩ := returns (ancestor_total s hs j edge.«from»)
  obtain ⟨y, hy, _⟩ := returns (ancestor_total s hs j edge.to)
  simp only [hx, hy, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem least_from_box_total (i : Usize) (role : scene.Role) (edge : scene.Edge) (j : Usize) :
    route.least_from_box i role edge j ⦃ _ => True ⦄ := by
  unfold route.least_from_box route.either_end route.either_index
  obtain ⟨l, hl, _⟩ := returns (last_of_total edge)
  simp only [hl, Std.bind_ok]
  cases role <;> repeat' (first | split | simp only [Std.bind_ok])
  all_goals simp [WP.spec_ok]

theorem box_met_spec (s : scene.Scene) (hs : ParentsEarlier s) (i : Usize) (item : scene.Item)
    (edge : scene.Edge) (j : Usize) (other : scene.Item) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) :
    route.box_met s (i, item) edge (j, other) out
      ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
  unfold route.box_met
  obtain ⟨x, hx, _⟩ := returns (holds_an_end_total s hs j edge)
  obtain ⟨y, hy, _⟩ := returns (role_eq_spec item.role .Segment)
  obtain ⟨o, ho, _⟩ := returns (run_along_total item.rect other.rect other.slot)
  obtain ⟨least, hl, _⟩ := returns (least_from_box_total i item.role edge j)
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
    ⦃ r => Appends out.val r.val 1 nothing ⦄
  simp only [hx, hy, ho, hl, Std.bind_ok]
  repeat' split
  all_goals first | exact leaves _ _ | exact require_clear_spec _ _ _ _ _ _ out room

theorem boxes_met_spec (s : scene.Scene) (hs : ParentsEarlier s) (i : Usize) (item : scene.Item)
    (edge : scene.Edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.boxes_met s i item edge out
      ⦃ r => Appends out.val r.val s.items.val.length nothing ⦄ := by
  unfold route.boxes_met route.boxes_met_loop
  have h := items_loop_spec s (route.boxes_met_loop.body s i item edge) out 0#usize 1
    (by simp) (by simpa using room)
  rw [Nat.mul_one] at h
  apply h
  intro o j hj ho
  unfold route.boxes_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, _, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec other.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact box_met_spec s hs i item edge j other o (ho hlt)
  · exact leaves _ _

theorem edge_through_box_spec (s : scene.Scene) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_through_box s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length) nothing ⦄ := by
  unfold route.edge_through_box route.edge_through_box_loop
  apply items_loop_spec s (route.edge_through_box_loop.body s) out 0#usize _ (by simp) room
  intro o i hi ho
  unfold route.edge_through_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, _, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_total it.role)
  obtain ⟨e, he, _⟩ := returns (edge_of_total s it)
  simp only [hb, he, Std.bind_ok]
  split
  · cases e with
    | none => simp only [WP.spec_ok]; exact keeps _ _
    | some edge => exact boxes_met_spec s hs i it edge o (ho hlt)
  · simp only [WP.spec_ok]; exact keeps _ _

/-! ## G007 -/

theorem overlapped_after_spec (s : scene.Scene) (i : Usize) (item : scene.Item)
    (hi : i.val < s.items.val.length) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.overlapped_after s i item out
      ⦃ r => Appends out.val r.val s.items.val.length nothing ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.overlapped_after route.overlapped_after_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  have h := items_carry_loop_spec item s (route.overlapped_after_loop.body s i) out k 1
    (by omega) (by simpa using room)
  rw [Nat.mul_one] at h
  apply h
  intro o j hj ho
  unfold route.overlapped_after_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, _, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail_carry item _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_total other.role)
  obtain ⟨x, hx, _⟩ := returns (same_index_total other.edge item.edge)
  obtain ⟨y, hy, _⟩ := returns (share_trunk_total s item other)
  obtain ⟨z, hz, _⟩ := returns (is_crossing_total item other)
  simp only [hb, hx, hy, hz, Std.bind_ok]
  have none : (ok (item, o) : Result (scene.Item × alloc.vec.Vec scene.Finding))
      ⦃ r => r.1 = item ∧ Appends o.val r.2.val 1 nothing ⦄ := by
    simp only [WP.spec_ok]; exact ⟨trivial, keeps _ _⟩
  cases b with
  | false => exact none
  | true =>
    simp only [ite_true]
    cases x with
    | true => simpa only [ite_true, Std.bind_ok] using none
    | false =>
      simp only [Bool.false_eq_true, ite_false]
      cases y with
      | true => simpa only [ite_true, Std.bind_ok] using none
      | false =>
        simp only [Bool.false_eq_true, ite_false]
        cases z with
        | true => simpa only [ite_true, Std.bind_ok] using none
        | false =>
          simp only [Bool.false_eq_true, ite_false]
          apply WP.spec_bind (require_clear_spec _ _ _ _ _ _ o (ho hlt))
          intro r hr
          simp only [WP.spec_ok]; exact ⟨trivial, hr⟩

theorem edge_overlap_spec (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_overlap s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length) nothing ⦄ := by
  unfold route.edge_overlap route.edge_overlap_loop
  apply items_loop_spec s (route.edge_overlap_loop.body s) out 0#usize _ (by simp) room
  intro o i hi ho
  unfold route.edge_overlap_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, _, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_total it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact overlapped_after_spec s i it hlt o (ho hlt)
  · simp only [WP.spec_ok]; exact keeps _ _

/-! ## G008 -/

theorem labels_met_spec (s : scene.Scene) (i : Usize) (ink : geom.Rect)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.labels_met s i ink out ⦃ r => Appends out.val r.val s.items.val.length nothing ⦄ := by
  unfold route.labels_met route.labels_met_loop
  have h := items_loop_spec s (route.labels_met_loop.body s i ink) out 0#usize 1
    (by simp) (by simpa using room)
  rw [Nat.mul_one] at h
  apply h
  intro o j hj ho
  unfold route.labels_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, _, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (role_eq_spec other.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec other)
    intro r _
    exact require_clear_spec _ _ _ _ _ _ o (ho hlt)
  · simp only [WP.spec_ok]; exact keeps _ _

theorem edge_over_label_spec (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_over_label s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length) nothing ⦄ := by
  unfold route.edge_over_label route.edge_over_label_loop
  apply items_loop_spec s (route.edge_over_label_loop.body s) out 0#usize _ (by simp) room
  intro o i hi ho
  unfold route.edge_over_label_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, _, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, _⟩ := returns (painted_total it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact labels_met_spec s i it.rect o (ho hlt)
  · simp only [WP.spec_ok]; exact keeps _ _

/-! ## G009 -/

theorem ite_total {α : Type} (c : Prop) [Decidable c] (x y : Result α)
    (hx : x ⦃ _ => True ⦄) (hy : y ⦃ _ => True ⦄) : (if c then x else y) ⦃ _ => True ⦄ := by
  split <;> assumption

theorem ok_total {α : Type} (v : α) : (ok v : Result α) ⦃ _ => True ⦄ := by
  simp [WP.spec_ok]

theorem across_end_on_total (a : geom.Rect) (e : route.End) (b : geom.Rect) (inside : Bool) :
    route.across_end_on a e b inside ⦃ _ => True ⦄ := by
  unfold route.across_end_on
  have inner : ∀ (x y z : I32),
      (do
        let beside ← if b.y0 ≤ a.y0 then ok (decide (a.y1 ≤ b.y1)) else ok false
        let side ← if x = y then ok true
          else if inside = true then ok (decide (x = z)) else ok false
        if b.x0 < b.x1 then (if beside = true then ok side else ok false) else ok false)
      ⦃ _ => True ⦄ := by
    intro x y z
    apply WP.spec_bind (ite_total _ _ _ (ok_total _) (ok_total _))
    intro beside _
    apply WP.spec_bind (ite_total _ _ _ (ok_total _) (ite_total _ _ _ (ok_total _) (ok_total _)))
    intro side _
    exact ite_total _ _ _ (ite_total _ _ _ (ok_total _) (ok_total _)) (ok_total _)
  cases e <;> simp only [Std.bind_ok] <;> exact inner _ _ _

theorem transposed_total (r : geom.Rect) : route.transposed r ⦃ _ => True ⦄ := by
  unfold route.transposed; simp [WP.spec_ok]

theorem end_on_total (a : geom.Rect) (e : route.End) (b : geom.Rect) (inside : Bool) :
    route.end_on a e b inside ⦃ _ => True ⦄ := by
  unfold route.end_on
  obtain ⟨o, ho, _⟩ := returns (axis_total a)
  simp only [ho, Std.bind_ok]
  rcases o with _ | ⟨_ | _⟩
  · simp [WP.spec_ok]
  · exact across_end_on_total a e b inside
  · obtain ⟨x, hx, _⟩ := returns (transposed_total a)
    obtain ⟨y, hy, _⟩ := returns (transposed_total b)
    simp only [hx, hy, Std.bind_ok]
    exact across_end_on_total x e y inside

theorem either_same_total (a b c d : I32) : route.either_same a b c d ⦃ _ => True ⦄ := by
  unfold route.either_same
  split <;> simp [WP.spec_ok]

theorem is_square_total (r : geom.Rect) (side : I32) : route.is_square r side ⦃ _ => True ⦄ := by
  unfold route.is_square
  obtain ⟨w, hw, _⟩ := returns (width_spec r)
  obtain ⟨h, hh, _⟩ := returns (height_spec r)
  simp only [hw, hh, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem corner_total (a b : geom.Rect) : route.corner a b ⦃ _ => True ⦄ := by
  unfold route.corner
  obtain ⟨h, hh, _⟩ := returns (height_spec a)
  obtain ⟨o, ho, _⟩ := returns (axis_total a)
  obtain ⟨o', ho', _⟩ := returns (axis_total b)
  obtain ⟨w, hw, _⟩ := returns (width_spec b)
  obtain ⟨c, hc, _⟩ := returns (intersection_spec a b)
  simp only [hh, ho, ho', hw, hc, Std.bind_ok]
  rcases o with _ | ⟨_ | _⟩ <;> rcases o' with _ | ⟨_ | _⟩ <;>
    simp only [Std.bind_ok, Bool.false_eq_true, ite_false, ite_true, WP.spec_ok]
  split
  · cases c with
    | none => simp [WP.spec_ok]
    | some common =>
      obtain ⟨p, hp, _⟩ := returns (is_square_total common h)
      obtain ⟨q, hq, _⟩ := returns (either_same_total common.x0 a.x0 common.x1 a.x1)
      obtain ⟨r, hr, _⟩ := returns (either_same_total common.y0 b.y0 common.y1 b.y1)
      simp only [hp, hq, hr, Std.bind_ok]
      repeat' split
      all_goals simp [WP.spec_ok]
  · simp [WP.spec_ok]

theorem join_total (a b : geom.Rect) : route.join a b ⦃ _ => True ⦄ := by
  unfold route.join
  obtain ⟨x, hx, _⟩ := returns (corner_total a b)
  obtain ⟨y, hy, _⟩ := returns (corner_total b a)
  simp only [hx, hy, Std.bind_ok]
  cases x <;> simp [WP.spec_ok]

theorem is_joined_at_total (a : geom.Rect) (e : route.End) (n : Option geom.Rect) :
    route.is_joined_at a e n ⦃ _ => True ⦄ := by
  unfold route.is_joined_at
  cases n with
  | none => simp [WP.spec_ok]
  | some other =>
    obtain ⟨x, hx, _⟩ := returns (join_total a other)
    obtain ⟨o, ho, _⟩ := returns (axis_total a)
    simp only [hx, ho, Std.bind_ok]
    cases x <;> rcases o with _ | ⟨_ | _⟩ <;> cases e <;> simp [WP.spec_ok]

theorem free_end_on_total (a : geom.Rect) (n : Option geom.Rect) (b : geom.Rect) (inside : Bool) :
    route.free_end_on a n b inside ⦃ _ => True ⦄ := by
  unfold route.free_end_on
  obtain ⟨p, hp, _⟩ := returns (end_on_total a .Low b inside)
  obtain ⟨q, hq, _⟩ := returns (end_on_total a .High b inside)
  obtain ⟨r, hr, _⟩ := returns (is_joined_at_total a .Low n)
  obtain ⟨t, ht, _⟩ := returns (is_joined_at_total a .High n)
  simp only [hp, hq, hr, ht, Std.bind_ok]
  cases p <;> cases q <;> simp only [Std.bind_ok, Bool.false_eq_true, ite_false, ite_true] <;>
    first
    | exact ok_total _
    | exact ite_total _ _ _ (ok_total _) (ok_total _)

theorem rect_of_total (s : scene.Scene) (i : Usize) : route.rect_of s i ⦃ _ => True ⦄ := by
  unfold route.rect_of
  simp only [slice_get_eq, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem starts_on_total (s : scene.Scene) (hs : ParentsEarlier s) (a : geom.Rect)
    (edge : scene.Edge) : route.starts_on s a edge ⦃ _ => True ⦄ := by
  unfold route.starts_on
  obtain ⟨o, ho, _⟩ := returns (rect_of_total s edge.«from»)
  simp only [ho, Std.bind_ok]
  cases o with
  | none => simp [WP.spec_ok]
  | some boxed =>
    obtain ⟨x, hx, _⟩ := returns (ancestor_total s hs edge.«from» edge.to)
    simp only [hx, Std.bind_ok]
    split
    · simp only [lift, Std.bind_ok]
      obtain ⟨n, hn, _⟩ := returns (rect_of_total s (core.num.Usize.saturating_add edge.first 1#usize))
      simp only [hn, Std.bind_ok]
      exact free_end_on_total _ _ _ _
    · simp only [Std.bind_ok]
      exact free_end_on_total _ _ _ _

theorem opposite_ends_on_total (s : scene.Scene) (hs : ParentsEarlier s) (a : geom.Rect)
    (edge : scene.Edge) (target : geom.Rect) (inside : Bool) :
    route.opposite_ends_on s a edge target inside ⦃ _ => True ⦄ := by
  unfold route.opposite_ends_on
  obtain ⟨o, ho, _⟩ := returns (rect_of_total s edge.«from»)
  simp only [ho, Std.bind_ok]
  cases o with
  | none => simp [WP.spec_ok]
  | some other =>
    obtain ⟨x, hx, _⟩ := returns (ancestor_total s hs edge.«from» edge.to)
    obtain ⟨p, hp, _⟩ := returns (end_on_total a .Low other x)
    obtain ⟨q, hq, _⟩ := returns (end_on_total a .High target inside)
    obtain ⟨r, hr, _⟩ := returns (end_on_total a .High other x)
    obtain ⟨t, ht, _⟩ := returns (end_on_total a .Low target inside)
    simp only [hx, hp, hq, hr, ht, Std.bind_ok]
    cases p <;> cases r <;> simp only [Std.bind_ok, Bool.false_eq_true, ite_false, ite_true] <;>
      first
      | exact ok_total _
      | exact ite_total _ _ _ (ok_total _) (ok_total _)

theorem ends_on_total (s : scene.Scene) (hs : ParentsEarlier s) (a : geom.Rect)
    (edge : scene.Edge) : route.ends_on s a edge ⦃ _ => True ⦄ := by
  unfold route.ends_on
  obtain ⟨o, ho, _⟩ := returns (rect_of_total s edge.to)
  simp only [ho, Std.bind_ok]
  cases o with
  | none => simp [WP.spec_ok]
  | some boxed =>
    obtain ⟨x, hx, _⟩ := returns (ancestor_total s hs edge.to edge.«from»)
    simp only [hx, Std.bind_ok]
    split
    · obtain ⟨l, hl, _⟩ := returns (last_of_total edge)
      simp only [hl, lift, Std.bind_ok]
      obtain ⟨n, hn, _⟩ := returns (rect_of_total s (core.num.Usize.saturating_sub l 1#usize))
      simp only [hn, Std.bind_ok]
      exact free_end_on_total _ _ _ _
    · obtain ⟨y, hy, _⟩ := returns (starts_on_total s hs a edge)
      simp only [hy, Std.bind_ok]
      split
      · exact opposite_ends_on_total s hs _ _ _ _
      · exact free_end_on_total _ _ _ _

theorem broken_total (a : Usize) (b : Option Usize) : route.broken a b ⦃ _ => True ⦄ := by
  unfold route.broken; simp [WP.spec_ok]

theorem report_broken_spec (a : Usize) (b : Option Usize) (out : alloc.vec.Vec scene.Finding)
    (k : Nat) (hk : 1 ≤ k) (room : out.val.length + 1 ≤ Usize.max) :
    (do
      let f ← route.broken a b
      alloc.vec.Vec.push out f) ⦃ r => Appends out.val r.val k nothing ⦄ := by
  obtain ⟨f, hf, _⟩ := returns (broken_total a b)
  simp only [hf, Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  rw [hr]
  exact ⟨[_], rfl, by simpa using hk, fun _ h => h.elim⟩

theorem break_between_spec (s : scene.Scene) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (edge : scene.Edge) (j : Usize) (other : scene.Item)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 2 ≤ Usize.max) :
    route.break_between s i item edge j other out
      ⦃ r => Appends out.val r.val 2 nothing ⦄ := by
  unfold route.break_between
  simp only [lift, Std.bind_ok]
  cases hr : other.role
  · -- Box
    dsimp only
    obtain ⟨l, hl, _⟩ := returns (last_of_total edge)
    obtain ⟨x, hx, _⟩ := returns (starts_on_total s hs item.rect edge)
    obtain ⟨y, hy, _⟩ := returns (ends_on_total s hs item.rect edge)
    have hrep := report_broken_spec i (some j) out 2 (by omega) (by omega)
    have hkeep : (ok out : Result (alloc.vec.Vec scene.Finding))
        ⦃ r => Appends out.val r.val 2 nothing ⦄ := by
      simp only [WP.spec_ok]; exact keeps _ _
    apply WP.spec_bind (ite_total _ _ _ (ok_total _) (ok_total _))
    intro af _
    simp only [hl, Std.bind_ok]
    apply WP.spec_bind (ite_total _ _ _ (ok_total _) (ok_total _))
    intro at_to _
    have pair : (if af = true then (do
          let b ← route.starts_on s item.rect edge
          ok (item, decide ¬b = true))
        else ok (item, false)) ⦃ p => p.1 = item ⦄ := by
      split
      · simp only [hx, Std.bind_ok, WP.spec_ok]
      · simp only [WP.spec_ok]
    apply WP.spec_bind pair
    rintro ⟨item1, loose_start⟩ h
    dsimp only at h ⊢
    subst h
    have second : (if at_to = true then (do
          let b ← route.ends_on s item1.rect edge
          ok (decide ¬b = true))
        else ok false) ⦃ _ => True ⦄ := by
      split
      · simp only [hy, Std.bind_ok, WP.spec_ok]
      · simp only [WP.spec_ok]
    apply WP.spec_bind second
    intro loose_end _
    split
    · exact hrep
    · split
      · exact hrep
      · exact hkeep
  · simp only [WP.spec_ok]; exact keeps _ _
  · -- Segment
    dsimp only
    obtain ⟨b, hb, _⟩ := returns (same_index_total other.edge item.edge)
    obtain ⟨c, hc, _⟩ := returns (join_total item.rect other.rect)
    simp only [hb, Std.bind_ok]
    cases b with
    | false => simp only [Bool.false_eq_true, ite_false, Std.bind_ok, WP.spec_ok]; exact keeps _ _
    | true =>
      simp only [ite_true]
      have first : (if j = core.num.Usize.saturating_add i 1#usize then do
              let b1 ← route.join item.rect other.rect
              if b1 = true then ok out else do
                let f ← route.broken i (some j)
                alloc.vec.Vec.push out f
            else ok out) ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
        split
        · simp only [hc, Std.bind_ok]
          split
          · simp only [WP.spec_ok]; exact keeps _ _
          · exact report_broken_spec i (some j) out 1 le_rfl (by omega)
        · simp only [WP.spec_ok]; exact keeps _ _
      apply WP.spec_bind first
      intro out1 h1
      have hlen := h1.length_le
      split
      · apply WP.spec_mono (require_disjoint_spec _ _ _ _ _ out1 (by omega))
        intro r h2
        exact (h1.trans h2).weaken le_rfl (fun _ h => h.elim)
      · simp only [WP.spec_ok]; exact h1.weaken (by omega) (fun _ h => h)
  · simp only [WP.spec_ok]; exact keeps _ _

theorem breaks_of_spec (s : scene.Scene) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (edge : scene.Edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * 2 ≤ Usize.max) :
    route.breaks_of s i item edge out
      ⦃ r => Appends out.val r.val (s.items.val.length * 2) nothing ⦄ := by
  unfold route.breaks_of route.breaks_of_loop
  apply items_loop_spec s (route.breaks_of_loop.body s i item edge) out 0#usize 2 (by simp) room
  intro o j hj ho
  unfold route.breaks_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, _, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  exact break_between_spec s hs i item edge j other o (ho hlt)

theorem loose_mark_spec (s : scene.Scene) (i : Usize) (ink : geom.Rect) (edge : scene.Edge)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.loose_mark s i ink edge out ⦃ r => Appends out.val r.val 1 nothing ⦄ := by
  unfold route.loose_mark route.loose_mark_loop
  apply WP.spec_bind (sat_add_spec edge.first edge.count)
  intro e _
  apply loop.spec_decr_nat (measure := fun (k : Usize) => e.val - k.val) (inv := fun _ => True)
  · intro k _
    unfold route.loose_mark_loop.body
    split
    · have hlt : k.val < e.val := by scalar_tac
      have next : (do
            let k' ← lift (core.num.Usize.saturating_add k 1#usize)
            ok (cont k' : ControlFlow Usize (alloc.vec.Vec scene.Finding)))
          ⦃ r => match r with
            | .done y => Appends out.val y.val 1 nothing
            | .cont k' => True ∧ e.val - k'.val < e.val - k.val ⦄ := by
        apply WP.spec_bind (sat_add_spec k 1#usize)
        intro k' hk'
        have : k'.val = k.val + 1 := by scalar_tac
        simp only [WP.spec_ok, true_and]; omega
      simp only [slice_get_eq, Std.bind_ok]
      split
      · exact WP.spec_mono next (fun r h => by cases r <;> exact h)
      · rename_i segment _
        obtain ⟨b, hb, _⟩ := returns (intersects_iff ink segment.rect)
        simp only [hb, Std.bind_ok]
        split
        · simp only [WP.spec_ok]; exact keeps _ _
        · exact WP.spec_mono next (fun r h => by cases r <;> exact h)
    · obtain ⟨f, hf, _⟩ := returns (broken_total i none)
      simp only [hf, Std.bind_ok]
      apply WP.spec_bind (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      simp only [WP.spec_ok]
      rw [hr]
      exact ⟨[_], rfl, by simp, fun _ h => h.elim⟩
  · trivial

theorem route_broken_spec (s : scene.Scene) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * (s.items.val.length * 2) ≤ Usize.max) :
    route.route_broken s out
      ⦃ r => Appends out.val r.val (s.items.val.length * (s.items.val.length * 2)) nothing ⦄ := by
  unfold route.route_broken route.route_broken_loop
  apply items_loop_spec s (route.route_broken_loop.body s) out 0#usize _ (by simp) room
  intro o i hi ho
  unfold route.route_broken_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, _, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail _ _ _ _ _ _ hlt hmax
  have hroom := ho hlt
  have hbig : 1 ≤ s.items.val.length * 2 := by omega
  obtain ⟨e, he, _⟩ := returns (edge_of_total s it)
  simp only [he, Std.bind_ok]
  cases e with
  | none => simp only [WP.spec_ok]; exact keeps _ _
  | some edge =>
    dsimp only
    split
    · simp only [WP.spec_ok]; exact keeps _ _
    · simp only [WP.spec_ok]; exact keeps _ _
    · exact breaks_of_spec s hs i it edge o hroom
    · exact WP.spec_mono (loose_mark_spec s i it.rect edge o (by omega))
        (fun r hr => hr.weaken hbig (fun _ h => h))

/-- The route rules return, keep every finding they are given, and add at most `5 n^2`. -/
theorem check_routes_spec (a : scene.Admitted) (hs : ParentsEarlier a.scene)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 5 * (a.scene.items.val.length * a.scene.items.val.length)
      ≤ Usize.max) :
    route.check_routes a out ⦃ r =>
      Appends out.val r.val (5 * (a.scene.items.val.length * a.scene.items.val.length))
        nothing ⦄ := by
  unfold route.check_routes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  have h2 : a.scene.items.val.length * (a.scene.items.val.length * 2)
      = 2 * (a.scene.items.val.length * a.scene.items.val.length) := by
    rw [← Nat.mul_assoc, Nat.mul_comm]
  apply WP.spec_bind (edge_through_box_spec a.scene hs out (by omega))
  intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (edge_overlap_spec a.scene o1 (by omega))
  intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (edge_over_label_spec a.scene o2 (by omega))
  intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_mono (route_broken_spec a.scene hs o3 (by omega))
  intro r a4
  refine (((a1.trans a2).trans a3).trans a4).weaken (by omega) (fun _ h => h.elim)

end Tympan.Kernel
