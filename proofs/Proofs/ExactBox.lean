import Proofs.Exact

/-!
# The findings about boxes and labels are exact (T1c, G001 to G005)

Every finding that a rule function appends makes a true claim: the fault is there and `dx` and
`dy` are its amounts. `Adds` says that of one call, and `scan_only` carries it through a loop.
The exceptions are not the business of a rule function, and come with the whole report.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- What one call appends: at most `k` findings, each satisfying `P`. -/
def Adds (P : scene.Finding → Prop) (k : Nat) (out r : List scene.Finding) : Prop :=
  r.length ≤ out.length + k ∧ ∀ f ∈ r, f ∈ out ∨ P f

theorem Adds.refl (P : scene.Finding → Prop) (k : Nat) (out : List scene.Finding) :
    Adds P k out out :=
  ⟨by omega, fun _ h => Or.inl h⟩

theorem Adds.mono {P Q : scene.Finding → Prop} {k : Nat} {out r : List scene.Finding}
    (h : Adds P k out r) (hpq : ∀ f, P f → Q f) : Adds Q k out r :=
  ⟨h.1, fun f hf => (h.2 f hf).imp_right (hpq f)⟩

theorem Adds.push {P : scene.Finding → Prop} {out r : List scene.Finding} {g : scene.Finding}
    (hr : r = out ++ [g]) (hg : P g) : Adds P 1 out r := by
  subst hr
  refine ⟨by simp, fun f hf => ?_⟩
  rcases List.mem_append.mp hf with h | h
  · exact Or.inl h
  · rw [List.mem_singleton.mp h]; exact Or.inr hg

/-- The end of a turn: what the turn appended, then the next index. -/
theorem only_tail (part : Result (alloc.vec.Vec scene.Finding)) (o : alloc.vec.Vec scene.Finding)
    (i : Usize) (n K : Nat) (P : scene.Finding → Prop) (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => Adds P K o.val r.val ⦄) :
    (do
      let o' ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (o', i') : ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Adds P K o.val o'.val ⦄ := by
  apply WP.spec_bind h
  intro o' ho'
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hlt, this, ho'⟩

/-- A loop whose every turn appends at most `K` findings, each satisfying `P`. -/
theorem scan_only
    (body : alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n K : Nat) (P : scene.Finding → Prop)
    (hk : k.val ≤ n) (room : out.val.length + (n - k.val) * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), k.val ≤ i.val → i.val ≤ n →
      (i.val < n → o.val.length + K ≤ Usize.max) →
      body o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (o', i') => i.val < n ∧ i'.val = i.val + 1 ∧ Adds P K o.val o'.val ⦄) :
    loop (fun (o, i) => body o i) (out, k)
      ⦃ r => Adds P ((n - k.val) * K) out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize) => n - p.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize) =>
      k.val ≤ p.2.val ∧ p.2.val ≤ n ∧ Adds P ((p.2.val - k.val) * K) out.val p.1.val)
  · rintro ⟨o, i⟩ ⟨h1, h2, h3⟩
    dsimp only at h1 h2 h3 ⊢
    have step : i.val < n → (i.val - k.val) * K + K ≤ (n - k.val) * K := by
      intro hi
      rw [← Nat.succ_mul]; exact Nat.mul_le_mul_right _ (by omega)
    have hroom : i.val < n → o.val.length + K ≤ Usize.max := by
      intro hi
      have := h3.1
      have := step hi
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
      obtain ⟨hi, hi', hadd⟩ := hr
      dsimp only
      refine ⟨⟨by omega, by omega, ?_, fun f hf => ?_⟩, by omega⟩
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        rw [this, Nat.succ_mul]
        have := hadd.1
        have := h3.1
        omega
      · exact (hadd.2 f hf).elim (h3.2 f) Or.inr
  · exact ⟨le_rfl, hk, Adds.refl _ _ _⟩

/-! ## G001, G002 and G004: how far something sticks out -/

/-- `excess` is the overhang on the worse side. Within the coordinate limit no difference
saturates. -/
theorem excess_exact (from' to' low high : I32) (h1 : Admissible from'.val)
    (h2 : Admissible to'.val) (h3 : Admissible low.val) (h4 : Admissible high.val) :
    check.excess from' to' low high
      ⦃ r => r.val = max 0 (max (from'.val - low.val) (high.val - to'.val)) ⦄ := by
  unfold check.excess
  simp only [lift, Std.bind_ok]
  obtain ⟨m, hm, hm'⟩ := returns (greater_spec (core.num.I32.saturating_sub from' low)
    (core.num.I32.saturating_sub high to'))
  obtain ⟨r, hr, hr'⟩ := returns (greater_spec 0#i32 m)
  have e : check.greater = geom.greater := by
    funext a b; unfold check.greater geom.greater; rfl
  simp only [e, hm, Std.bind_ok, hr, WP.spec_ok]
  unfold Admissible limit at h1 h2 h3 h4
  rw [saturating_sub_val, saturating_sub_val] at hm'
  unfold clamp at hm'
  simp at hr'
  omega

/-- A finding of `rule` about `a` and `b`, for `inner` reaching beyond `outer`. -/
def Sticks (rule : scene.Rule) (a : Usize) (b : Option Usize) (outer inner : geom.Rect)
    (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = a ∧ f.b = b ∧ ¬Within outer inner ∧ Protrusion outer inner f

theorem require_inside_exact (rule : scene.Rule) (a : Usize) (b : Option Usize)
    (outer inner : geom.Rect) (ho : InRange outer) (hi : InRange inner)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.require_inside rule a b outer inner out
      ⦃ r => Adds (Sticks rule a b outer inner) 1 out.val r.val ⦄ := by
  unfold check.require_inside
  obtain ⟨c, hc, hc'⟩ := returns (contains_spec outer inner)
  simp only [hc, Std.bind_ok]
  split
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _
  · obtain ⟨o1, o2, o3, o4⟩ := ho
    obtain ⟨i1, i2, i3, i4⟩ := hi
    apply WP.spec_bind (excess_exact outer.x0 outer.x1 inner.x0 inner.x1 o1 o3 i1 i3)
    intro dx hdx
    apply WP.spec_bind (excess_exact outer.y0 outer.y1 inner.y0 inner.y1 o2 o4 i2 i4)
    intro dy hdy
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    refine Adds.push hr ⟨rfl, rfl, rfl, fun h => ?_, hdx, hdy⟩
    exact absurd (hc'.mpr h) (by assumption)

theorem outside_canvas_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_canvas s out
      ⦃ r => Adds (fun f => f.rule = .OutsideCanvas ∧ ClaimsOutsideCanvas s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold check.outside_canvas check.outside_canvas_loop
  refine WP.spec_mono (scan_only (check.outside_canvas_loop.body s) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .OutsideCanvas ∧ ClaimsOutsideCanvas s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold check.outside_canvas_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  apply WP.spec_bind (room_spec it)
  rintro _ rfl
  refine WP.spec_mono (require_inside_exact _ _ _ _ _ w.canvasInRange
    (roomOf_inRange (w.items _ _ hit).rectInRange (w.items _ _ hit).slotInRange) _ (ho hlt))
    (fun r hr => hr.mono ?_)
  rintro f ⟨hrule, ha, hb, hout, hamount⟩
  refine ⟨hrule, ?_, fun it' hit' => ?_⟩
  · refine ⟨it, by rw [ha]; exact hit, ?_, hout⟩
    simp [subjectOf, hrule, hb]
  · rw [ha] at hit'
    cases hit.symm.trans hit'
    exact hamount

theorem inside_parent_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.inside_parent s i it out
      ⦃ r => Adds (fun f => f.rule = .OutsideParent ∧ ClaimsOutsideParent s f) 1
        out.val r.val ⦄ := by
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
      ⦃ r => Adds (fun f => f.rule = .OutsideParent ∧ ClaimsOutsideParent s f) 1
        out.val r.val ⦄ := by
    intro hrole
    cases hp : it.parent with
    | none => simp only [WP.spec_ok]; exact Adds.refl _ _ _
    | some p =>
      simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
      cases hq : s.items.val[p.val]? with
      | none => simp only [WP.spec_ok]; exact Adds.refl _ _ _
      | some parent =>
        apply WP.spec_bind (room_spec it)
        rintro _ rfl
        refine WP.spec_mono (require_inside_exact _ _ _ _ _ (w.items _ _ hq).slotInRange
          (roomOf_inRange (w.items _ _ hit).rectInRange (w.items _ _ hit).slotInRange) _ room)
          (fun r hr => hr.mono ?_)
        rintro f ⟨hrule, ha, hb, hout, hamount⟩
        refine ⟨hrule, ?_, fun it' p' parent' hit' hp' hq' => ?_⟩
        · refine ⟨it, p, parent, by rw [ha]; exact hit, hrole, hp, hq, ?_, hout⟩
          simp [subjectOf, hrule, hb]
        · rw [ha] at hit'
          cases hit.symm.trans hit'
          cases hp.symm.trans hp'
          cases hq.symm.trans hq'
          exact hamount
  unfold check.inside_parent
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact child (Or.inl (hb'.mp (by assumption)))
  · obtain ⟨c, hc, hc'⟩ := returns (role_eq_spec it.role .Label)
    simp only [hc, Std.bind_ok]
    split
    · exact child (Or.inr (hc'.mp (by assumption)))
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem outside_parent_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.outside_parent s out
      ⦃ r => Adds (fun f => f.rule = .OutsideParent ∧ ClaimsOutsideParent s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold check.outside_parent check.outside_parent_loop
  refine WP.spec_mono (scan_only (check.outside_parent_loop.body s) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .OutsideParent ∧ ClaimsOutsideParent s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold check.outside_parent_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  exact inside_parent_exact s w i it hit o (ho hlt)

theorem label_overflow_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.label_overflow s out
      ⦃ r => Adds (fun f => f.rule = .LabelOverflow ∧ ClaimsLabelOverflow s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold check.label_overflow check.label_overflow_loop
  refine WP.spec_mono (scan_only (check.label_overflow_loop.body s) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .LabelOverflow ∧ ClaimsLabelOverflow s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold check.label_overflow_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · have hrole : it.role = .Label := hb'.mp (by assumption)
    refine WP.spec_mono (require_inside_exact _ _ _ _ _ (w.items _ _ hit).slotInRange
      (w.items _ _ hit).rectInRange _ (ho hlt)) (fun r hr => hr.mono ?_)
    rintro f ⟨hrule, ha, hb, hout, hamount⟩
    refine ⟨hrule, ?_, fun it' hit' => ?_⟩
    · refine ⟨it, by rw [ha]; exact hit, hrole, ?_, hout⟩
      simp [subjectOf, hrule, hb]
    · rw [ha] at hit'
      cases hit.symm.trans hit'
      exact hamount
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

/-! ## G003: the clearance that is missing -/

/-- A G003 finding about `i` and `j`, for the two rectangles. -/
def TooClose (c : Int) (i j : Usize) (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.rule = .BoxOverlap ∧ f.a = i ∧ f.b = some j ∧ Close c a b ∧ Shortfall c a b f

theorem require_apart_exact (c : I32) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    check.require_apart c i j a b out ⦃ r => Adds (TooClose c.val i j a b) 1 out.val r.val ⦄ := by
  unfold check.require_apart
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  split
  · split
    · simp only [lift, Std.bind_ok]
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      refine Adds.push hr ⟨rfl, rfl, rfl, ?_, ?_, ?_⟩
      · unfold Close; rw [← hgx, ← hgy]; constructor <;> scalar_tac
      · dsimp only; rw [saturating_sub_val, hgx]; rfl
      · dsimp only; rw [saturating_sub_val, hgy]; rfl
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem overlaps_of_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it) (hbox : it.role = .Box)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.overlaps_of s i it.rect out
      ⦃ r => Adds (fun f => f.rule = .BoxOverlap ∧ ClaimsBoxOverlap s f)
        s.items.val.length out.val r.val ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold check.overlaps_of check.overlaps_of_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_only (check.overlaps_of_loop.body s i it.rect) out k
    s.items.val.length 1 (fun f => f.rule = .BoxOverlap ∧ ClaimsBoxOverlap s f) (by omega)
    (by omega) ?_) (fun r hr => ⟨by have := hr.1; omega, hr.2⟩)
  intro o j hkj hj ho
  unfold check.overlaps_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · have hrole : other.role = .Box := hb'.mp (by assumption)
    obtain ⟨c, hc, hc'⟩ := returns (is_ancestor_spec s parents i j)
    simp only [hc, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _
    · have unrelated : ¬Anc s i.val j.val := fun h => absurd (hc'.mpr h) (by assumption)
      refine WP.spec_mono (require_apart_exact _ _ _ _ _ (w.items _ _ hit).rectInRange
        (w.items _ _ hother).rectInRange _ (ho hlt)) (fun r hr => hr.mono ?_)
      rintro f ⟨hrule, ha, hfb, hclose, hamount⟩
      refine ⟨hrule, j, hfb, ?_, fun x y hx hy => ?_⟩
      · rw [ha]
        refine ⟨it, other, by omega, hit, hother, hbox, hrole, unrelated, ?_, hclose⟩
        simp [subjectOf, hrule, ha, hfb]
      · rw [ha] at hx
        cases hit.symm.trans hx
        cases hother.symm.trans hy
        exact hamount
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem box_overlap_exact (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.box_overlap s out
      ⦃ r => Adds (fun f => f.rule = .BoxOverlap ∧ ClaimsBoxOverlap s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold check.box_overlap check.box_overlap_loop
  refine WP.spec_mono (scan_only (check.box_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .BoxOverlap ∧ ClaimsBoxOverlap s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold check.box_overlap_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact overlaps_of_exact s w i it hit (hb'.mp (by assumption)) o (ho hlt)
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

/-! ## G005: the size of what two share -/

/-- `intersection` gives the common rectangle itself. -/
theorem intersection_exact (a b : geom.Rect) :
    geom.intersection a b ⦃ o => ∀ c, o = some c →
      Meet a b ∧ c.x0.val = max a.x0.val b.x0.val ∧ c.y0.val = max a.y0.val b.y0.val ∧
      c.x1.val = min a.x1.val b.x1.val ∧ c.y1.val = min a.y1.val b.y1.val ⦄ := by
  have meets := intersection_spec a b
  unfold geom.intersection at meets ⊢
  obtain ⟨x0, h0, h0'⟩ := returns (greater_spec a.x0 b.x0)
  obtain ⟨y0, h1, h1'⟩ := returns (greater_spec a.y0 b.y0)
  obtain ⟨x1, h2, h2'⟩ := returns (lesser_spec a.x1 b.x1)
  obtain ⟨y1, h3, h3'⟩ := returns (lesser_spec a.y1 b.y1)
  simp only [h0, h1, h2, h3, Std.bind_ok] at meets ⊢
  split
  · split
    · rw [if_pos (by assumption), if_pos (by assumption)] at meets
      simp only [WP.spec_ok] at meets ⊢
      intro c hc
      cases hc
      exact ⟨meets.1, h0', h1', h2', h3'⟩
    · simp [WP.spec_ok]
  · simp [WP.spec_ok]

/-- A G005 finding about `i` and `j`, for the two rooms. -/
def Covers (i j : Usize) (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.rule = .LabelCollision ∧ f.a = i ∧ f.b = some j ∧ Meet a b ∧ Shared a b f

theorem collisions_of_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it) (hlabel : it.role = .Label)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    check.collisions_of s i (roomOf it) out
      ⦃ r => Adds (fun f => f.rule = .LabelCollision ∧ ClaimsLabelCollision s f)
        s.items.val.length out.val r.val ⦄ := by
  have parents : ParentsEarlier s := fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  unfold check.collisions_of check.collisions_of_loop
  refine WP.spec_mono (scan_only (check.collisions_of_loop.body s i (roomOf it)) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .LabelCollision ∧ ClaimsLabelCollision s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o j _ hj ho
  unfold check.collisions_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (obstructs_spec s parents i j other.role)
  simp only [hb, Std.bind_ok]
  split
  · have obstacle : Obstacle s i.val j.val other.role := hb'.mp (by assumption)
    apply WP.spec_bind (room_spec other)
    rintro _ rfl
    apply WP.spec_bind (intersection_exact (roomOf it) (roomOf other))
    intro common hcommon
    cases common with
    | none => simp only [WP.spec_ok]; exact Adds.refl _ _ _
    | some c =>
      obtain ⟨hmeet, e0, e1, e2, e3⟩ := hcommon c rfl
      have ra := roomOf_inRange (w.items _ _ hit).rectInRange (w.items _ _ hit).slotInRange
      have rb := roomOf_inRange (w.items _ _ hother).rectInRange (w.items _ _ hother).slotInRange
      have rc : InRange c := by
        unfold InRange Admissible at ra rb ⊢
        omega
      apply WP.spec_bind (width_exact c rc)
      intro dx hdx
      apply WP.spec_bind (height_exact c rc)
      intro dy hdy
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by have := ho hlt; omega))
      intro r hr
      refine Adds.push hr ⟨rfl, j, rfl, ?_, fun x y hx hy => ?_⟩
      · refine ⟨it, other, hit, hother, hlabel, obstacle, rfl, hmeet⟩
      · cases hit.symm.trans hx
        cases hother.symm.trans hy
        unfold Shared
        dsimp only
        omega
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem label_collision_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    check.label_collision s out
      ⦃ r => Adds (fun f => f.rule = .LabelCollision ∧ ClaimsLabelCollision s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold check.label_collision check.label_collision_loop
  refine WP.spec_mono (scan_only (check.label_collision_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .LabelCollision ∧ ClaimsLabelCollision s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold check.label_collision_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · apply WP.spec_bind (room_spec it)
    rintro _ rfl
    exact collisions_of_exact s w i it hit (hb'.mp (by assumption)) o (ho hlt)
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

end Tympan.Kernel
