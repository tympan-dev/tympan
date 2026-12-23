import Proofs.Admit
import Proofs.Scan

/-!
# The rules about boxes and labels

Each rule function appends at most a known number of findings and, among them, reports every
violation of its rule. The violations are stated over items and indexes, without reference to
the code.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## What the rules talk about -/

/-- The smallest rectangle containing an item's `rect` and `slot`. -/
def roomOf (it : scene.Item) : geom.Rect :=
  { x0 := if it.rect.x0.val ≤ it.slot.x0.val then it.rect.x0 else it.slot.x0
    y0 := if it.rect.y0.val ≤ it.slot.y0.val then it.rect.y0 else it.slot.y0
    x1 := if it.slot.x1.val ≤ it.rect.x1.val then it.rect.x1 else it.slot.x1
    y1 := if it.slot.y1.val ≤ it.rect.y1.val then it.rect.y1 else it.slot.y1 }

/-- `a` is reached from item `d` by following `parent` one or more times. -/
inductive Anc (s : scene.Scene) (a : Nat) : Nat → Prop
  | parent {d it p} : s.items.val[d]? = some it → it.parent = some p → p.val = a → Anc s a d
  | above {d it p} : s.items.val[d]? = some it → it.parent = some p → Anc s a p.val → Anc s a d

/-- Parents come before their children. -/
def ParentsEarlier (s : scene.Scene) : Prop :=
  ∀ (i : Nat) it p, s.items.val[i]? = some it → it.parent = some p → p.val < i

/-- The two rectangles are closer than `c` on both axes. -/
def Close (c : Int) (a b : geom.Rect) : Prop :=
  max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val) < c ∧
  max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val) < c

/-! ## Helpers -/

theorem room_spec (it : scene.Item) : check.room it ⦃ r => r = roomOf it ⦄ := by
  unfold check.room check.lesser check.greater roomOf
  repeat' split
  all_goals simp_all [WP.spec_ok]
  all_goals scalar_tac

theorem roomOf_inRange {it : scene.Item} (h1 : InRange it.rect) (h2 : InRange it.slot) :
    InRange (roomOf it) := by
  unfold InRange roomOf at *
  dsimp only
  refine ⟨?_, ?_, ?_, ?_⟩ <;> split <;> simp_all

theorem parent_of_spec (s : scene.Scene) (i : Usize) :
    check.parent_of s i ⦃ o => o = (s.items.val[i.val]?).bind (·.parent) ⦄ := by
  unfold check.parent_of
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
  cases s.items.val[i.val]? <;> simp [WP.spec_ok]

theorem anc_iff (s : scene.Scene) (a d : Nat) :
    Anc s a d ↔ ∃ p, (s.items.val[d]?).bind (·.parent) = some p ∧ (p.val = a ∨ Anc s a p.val) := by
  constructor
  · intro h
    cases h with
    | parent hd hp e => exact ⟨_, by simp [hd, hp], Or.inl e⟩
    | above hd hp h => exact ⟨_, by simp [hd, hp], Or.inr h⟩
  · rintro ⟨p, hp, h⟩
    obtain ⟨it, hd, hp⟩ := Option.bind_eq_some_iff.mp hp
    rcases h with h | h
    · exact .parent hd hp h
    · exact .above hd hp h

theorem anc_lt {s : scene.Scene} (hs : ParentsEarlier s) {a d : Nat} (h : Anc s a d) : a < d := by
  induction h with
  | parent hd hp e => exact e ▸ hs _ _ _ hd hp
  | above hd hp _ ih => exact ih.trans (hs _ _ _ hd hp)

theorem is_ancestor_spec (s : scene.Scene) (hs : ParentsEarlier s) (a d : Usize) :
    check.is_ancestor s a d ⦃ r => (r = true ↔ Anc s a.val d.val) ⦄ := by
  unfold check.is_ancestor check.is_ancestor_loop
  have hp := parent_of_spec
  have hbelow : ∀ (i : Nat) (p : Usize),
      (s.items.val[i]?).bind (·.parent) = some p → p.val < i := by
    intro i p h
    obtain ⟨it, hi, hp⟩ := Option.bind_eq_some_iff.mp h
    exact hs i it p hi hp
  step*
  apply loop.spec_decr_nat
    (measure := fun (n : Option Usize) => match n with | none => 0 | some p => p.val + 1)
    (inv := fun (n : Option Usize) =>
      (Anc s a.val d.val ↔ ∃ p, n = some p ∧ (p.val = a.val ∨ Anc s a.val p.val)))
  · intro next hinv
    unfold check.is_ancestor_loop.body
    cases next with
    | none => simp_all [WP.spec_ok]
    | some p =>
      dsimp only
      split
      · simp_all [WP.spec_ok]
      · rename_i hne
        have hne' : p.val ≠ a.val := by scalar_tac
        step*
        refine ⟨?_, ?_⟩
        · rw [hinv, next1_post, ← anc_iff]
          simp [hne']
        · cases h : next1 with
          | none => simp
          | some q =>
            have := hbelow p.val q (by rw [← next1_post, h])
            simp; omega
  · rw [anc_iff, next_post]

/-! ## G001 and G002: inside the canvas and the parent -/

theorem excess_total (a b c d : I32) : check.excess a b c d ⦃ _ => True ⦄ := by
  unfold check.excess check.greater
  simp only [lift, Std.bind_ok]
  split <;> simp only [Std.bind_ok] <;> split <;> simp [WP.spec_ok]

theorem require_inside_spec (rule : scene.Rule) (a : Usize) (b : Option Usize)
    (outer inner : geom.Rect) (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.require_inside rule a b outer inner out
      ⦃ r => Appends out.val r.val 1
        (fun v => v = (rule, a.val, b.map (·.val)) ∧ ¬Within outer inner) ⦄ := by
  unfold check.require_inside
  have h := contains_spec outer inner
  have he := excess_total
  step*
  · exact Appends.refl (fun v hv => hv.2 (by simp_all))
  · rw [r_post]
    refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
    rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

/-- Item `i` sticks out of the canvas. -/
def OutCanvas (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ it, s.items.val[i]? = some it ∧ v = (.OutsideCanvas, i, none) ∧ ¬Within s.canvas (roomOf it)

/-- The start of a turn of a loop over the items: entry `i` is there. -/
theorem item_at (s : scene.Scene) (i : Usize) (h : i < alloc.vec.Vec.len s.items) :
    ∃ it, s.items.val[i.val]? = some it ∧ i.val < s.items.val.length ∧
      s.items.val.length ≤ Usize.max ∧
      core.slice.Slice.get (core.slice.index.SliceIndexUsizeSlice scene.Item)
        (alloc.vec.Vec.deref s.items) i = ok (some it) := by
  have hlt : i.val < s.items.val.length := by scalar_tac
  refine ⟨_, List.getElem?_eq_getElem hlt, hlt, by scalar_tac, ?_⟩
  rw [slice_get_eq, vec_deref_val, List.getElem?_eq_getElem hlt]

theorem outside_canvas_spec (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_canvas s out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ i, OutCanvas s i v) ⦄ := by
  unfold check.outside_canvas check.outside_canvas_loop
  refine WP.spec_mono (scan_spec (check.outside_canvas_loop.body s) out 0#usize
    s.items.val.length 1 (OutCanvas s) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold check.outside_canvas_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    apply WP.spec_bind (room_spec it)
    rintro _ rfl
    refine WP.spec_mono (require_inside_spec _ _ _ _ _ _ (ho hlt)) (fun r hr => hr.weaken le_rfl ?_)
    rintro v ⟨it', hit', hv, hw⟩
    cases hit.symm.trans hit'
    exact ⟨hv, hw⟩
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, h⟩ => ?_)
    obtain ⟨it, hit, h'⟩ := h
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hit).1, it, hit, h'⟩

/-- Box or label `i` sticks out of its parent. -/
def OutParent (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ it p parent, s.items.val[i]? = some it ∧ (it.role = .Box ∨ it.role = .Label) ∧
    it.parent = some p ∧ s.items.val[p.val]? = some parent ∧
    v = (.OutsideParent, i, some p.val) ∧ ¬Within parent.slot (roomOf it)

theorem inside_parent_spec (s : scene.Scene) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.inside_parent s i it out ⦃ r => Appends out.val r.val 1 (OutParent s i.val) ⦄ := by
  have child : ∀ (hrole : it.role = .Box ∨ it.role = .Label),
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
      ⦃ r => Appends out.val r.val 1 (OutParent s i.val) ⦄ := by
    intro _
    cases hp : it.parent with
    | none =>
      simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨it', p, parent, h1, _, h3, _⟩ => ?_)
      cases hit.symm.trans h1
      simp [hp] at h3
    | some p =>
      simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
      cases hq : s.items.val[p.val]? with
      | none =>
        simp only [WP.spec_ok]
        refine Appends.refl (fun v ⟨it', p', parent, h1, _, h3, h4, _⟩ => ?_)
        cases hit.symm.trans h1
        cases hp.symm.trans h3
        simp [hq] at h4
      | some parent =>
        apply WP.spec_bind (room_spec it)
        rintro _ rfl
        refine WP.spec_mono (require_inside_spec _ _ _ _ _ _ room) (fun r hr => hr.weaken le_rfl ?_)
        rintro v ⟨it', p', parent', h1, _, h3, h4, hv, hw⟩
        cases hit.symm.trans h1
        cases hp.symm.trans h3
        cases hq.symm.trans h4
        exact ⟨by simpa using hv, hw⟩
  unfold check.inside_parent
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact child (Or.inl (hb'.mp (by assumption)))
  · obtain ⟨c, hc, hc'⟩ := returns (role_eq_spec it.role .Label)
    simp only [hc, Std.bind_ok]
    split
    · exact child (Or.inr (hc'.mp (by assumption)))
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨it', _, _, h1, h2, _⟩ => ?_)
      cases hit.symm.trans h1
      rcases h2 with h2 | h2
      · exact absurd (hb'.mpr h2) (by assumption)
      · exact absurd (hc'.mpr h2) (by assumption)

theorem outside_parent_spec (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_parent s out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ i, OutParent s i v) ⦄ := by
  unfold check.outside_parent check.outside_parent_loop
  refine WP.spec_mono (scan_spec (check.outside_parent_loop.body s) out 0#usize
    s.items.val.length 1 (OutParent s) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold check.outside_parent_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    exact inside_parent_spec s i it hit o (ho hlt)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, h⟩ => ?_)
    have h' := h
    obtain ⟨it, _, _, hit, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hit).1, h⟩

/-! ## G003: boxes stay apart -/

/-- Boxes `i < j`, `i` not an ancestor of `j`, are closer than the clearance. -/
def Overlap (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, i < j ∧ s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧
    it.role = .Box ∧ other.role = .Box ∧ ¬Anc s i j ∧
    v = (.BoxOverlap, i, some j) ∧ Close s.clearance.val it.rect other.rect

theorem require_apart_spec (c : I32) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.require_apart c i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (.BoxOverlap, i.val, some j.val) ∧ Close c.val a b) ⦄ := by
  unfold check.require_apart Close
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  split
  · split
    · simp only [lift, Std.bind_ok]
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      rw [hr]
      refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
      rw [hv.1]; exact ⟨rfl, rfl, rfl⟩
    · simp only [WP.spec_ok]
      exact Appends.refl (fun v hv => by scalar_tac)
  · simp only [WP.spec_ok]
    exact Appends.refl (fun v hv => by scalar_tac)

theorem overlaps_of_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it) (hbox : it.role = .Box)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.overlaps_of s i it.rect out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, Overlap s i.val j v) ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold check.overlaps_of check.overlaps_of_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_spec (check.overlaps_of_loop.body s i it.rect) out k
    s.items.val.length 1 (Overlap s i.val) (by omega) (by omega) ?_) ?_
  · intro o j hj ho
    unfold check.overlaps_of_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Box)
    simp only [hb, Std.bind_ok]
    split
    · obtain ⟨c, hc, hc'⟩ := returns (is_ancestor_spec s parents i j)
      simp only [hc, Std.bind_ok]
      split
      · simp only [WP.spec_ok]
        refine Appends.refl (fun v ⟨_, _, _, _, _, _, _, hna, _⟩ => hna (hc'.mp (by assumption)))
      · refine WP.spec_mono (require_apart_spec _ _ _ _ _ (w.items _ _ hit).rectInRange
          (w.items _ _ hother).rectInRange _ (ho hlt)) (fun r hr => hr.weaken le_rfl ?_)
        rintro v ⟨x, y, _, hx, hy, _, _, _, hv, hclose⟩
        cases hit.symm.trans hx
        cases hother.symm.trans hy
        exact ⟨hv, hclose⟩
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨_, y, _, _, hy, _, hrole, _⟩ => ?_)
      cases hother.symm.trans hy
      exact absurd (hb'.mpr hrole) (by assumption)
  · intro r hr
    refine hr.weaken (by omega) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hij, _, hj, _⟩ := h'
    exact ⟨j, by omega, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem box_overlap_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.box_overlap s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, Overlap s i j v) ⦄ := by
  unfold check.box_overlap check.box_overlap_loop
  refine WP.spec_mono (scan_spec (check.box_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, Overlap s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold check.box_overlap_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
    simp only [hb, Std.bind_ok]
    split
    · exact overlaps_of_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨_, x, _, _, hx, _, hrole, _⟩ => ?_)
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hrole) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G004 and G005: labels -/

/-- The ink of label `i` leaves its slot. -/
def Overflow (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ it, s.items.val[i]? = some it ∧ it.role = .Label ∧
    v = (.LabelOverflow, i, none) ∧ ¬Within it.slot it.rect

theorem label_overflow_spec (s : scene.Scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.label_overflow s out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ i, Overflow s i v) ⦄ := by
  unfold check.label_overflow check.label_overflow_loop
  refine WP.spec_mono (scan_spec (check.label_overflow_loop.body s) out 0#usize
    s.items.val.length 1 (Overflow s) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold check.label_overflow_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Label)
    simp only [hb, Std.bind_ok]
    split
    · refine WP.spec_mono (require_inside_spec _ _ _ _ _ _ (ho hlt)) (fun r hr => hr.weaken le_rfl ?_)
      rintro v ⟨x, hx, _, hv, hw⟩
      cases hit.symm.trans hx
      exact ⟨hv, hw⟩
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨x, hx, hrole, _⟩ => ?_)
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hrole) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, h⟩ => ?_)
    have h' := h
    obtain ⟨_, hit, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hit).1, h⟩

/-- Item `j` is one that label `i` has to stay clear of, counted once: a later label, or a box
that is not an ancestor of the label. -/
def Obstacle (s : scene.Scene) (i j : Nat) (role : scene.Role) : Prop :=
  (role = .Label ∧ i < j) ∨ (role = .Box ∧ ¬Anc s j i)

/-- The room of label `i` meets the room of an obstacle `j`. -/
def Collide (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ it.role = .Label ∧
    Obstacle s i j other.role ∧ v = (.LabelCollision, i, some j) ∧ Meet (roomOf it) (roomOf other)

theorem obstructs_spec (s : scene.Scene) (hs : ParentsEarlier s) (i j : Usize) (role : scene.Role) :
    check.obstructs s i j role ⦃ r => (r = true ↔ Obstacle s i.val j.val role) ⦄ := by
  unfold check.obstructs Obstacle
  cases role
  · obtain ⟨c, hc, hc'⟩ := returns (is_ancestor_spec s hs j i)
    simp [hc, WP.spec_ok, ← hc']
  all_goals simp [WP.spec_ok]

theorem collisions_of_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it) (hlabel : it.role = .Label)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.collisions_of s i (roomOf it) out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, Collide s i.val j v) ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  unfold check.collisions_of check.collisions_of_loop
  refine WP.spec_mono (scan_spec (check.collisions_of_loop.body s i (roomOf it)) out 0#usize
    s.items.val.length 1 (Collide s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold check.collisions_of_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    have none_of : (¬Obstacle s i.val j.val other.role ∨ ¬Meet (roomOf it) (roomOf other)) →
        Appends o.val o.val 1 (Collide s i.val j.val) := by
      intro h
      refine Appends.refl (fun v ⟨x, y, hx, hy, _, hob, _, hm⟩ => ?_)
      cases hit.symm.trans hx
      cases hother.symm.trans hy
      exact h.elim (fun h => h hob) (fun h => h hm)
    obtain ⟨b, hb, hb'⟩ := returns (obstructs_spec s parents i j other.role)
    simp only [hb, Std.bind_ok]
    split
    · apply WP.spec_bind (room_spec other)
      rintro _ rfl
      apply WP.spec_bind (intersection_spec (roomOf it) (roomOf other))
      intro common hcommon
      cases common with
      | none =>
        simp only [WP.spec_ok]
        exact none_of (Or.inr hcommon)
      | some c =>
        apply WP.spec_bind (width_spec c)
        intro dx _
        apply WP.spec_bind (height_spec c)
        intro dy _
        apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by have := ho hlt; omega))
        intro r hr
        rw [hr]
        refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
        obtain ⟨_, _, _, _, _, _, e, _⟩ := hv
        rw [e]; exact ⟨rfl, rfl, rfl⟩
    · simp only [WP.spec_ok]
      exact none_of (Or.inl (fun h => absurd (hb'.mpr h) (by assumption)))
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem label_collision_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.label_collision s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, Collide s i j v) ⦄ := by
  unfold check.label_collision check.label_collision_loop
  refine WP.spec_mono (scan_spec (check.label_collision_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, Collide s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold check.label_collision_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Label)
    simp only [hb, Std.bind_ok]
    split
    · apply WP.spec_bind (room_spec it)
      rintro _ rfl
      exact collisions_of_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · simp only [WP.spec_ok]
      refine Appends.refl (fun v ⟨_, x, _, hx, _, hrole, _⟩ => ?_)
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hrole) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

end Tympan.Kernel
