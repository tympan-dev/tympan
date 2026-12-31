import Proofs.ExactBox

/-!
# The findings about routes are exact (T1c, G006 to G009)

As `ExactBox.lean` for boxes and labels: every finding that a route rule appends makes a true
claim. The kernel's predicates are already proved exact for soundness; what is added here is
which finding is pushed under them, and its amounts.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

theorem Adds.trans {P : scene.Finding → Prop} {k k' : Nat} {a b c : List scene.Finding}
    (h : Adds P k a b) (h' : Adds P k' b c) : Adds P (k + k') a c := by
  refine ⟨by have := h.1; have := h'.1; omega, fun f hf => ?_⟩
  exact (h'.2 f hf).elim (h.2 f) Or.inr

theorem Adds.weaken {P : scene.Finding → Prop} {k k' : Nat} {a b : List scene.Finding}
    (h : Adds P k a b) (hk : k ≤ k') : Adds P k' a b :=
  ⟨by have := h.1; omega, h.2⟩

/-- `only_tail` for a loop that also carries a value. -/
theorem only_tail_carry {C : Type} (c : C) (part : Result (C × alloc.vec.Vec scene.Finding))
    (o : alloc.vec.Vec scene.Finding) (i : Usize) (n K : Nat) (P : scene.Finding → Prop)
    (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => r.1 = c ∧ Adds P K o.val r.2.val ⦄) :
    (do
      let (c', o') ← part
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont (c', o', i') :
        ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') =>
          c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Adds P K o.val o'.val ⦄ := by
  apply WP.spec_bind h
  rintro ⟨c', o'⟩ ⟨hc, ho'⟩
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro i' hi'
  have : i'.val = i.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hc, hlt, this, ho'⟩

/-- `scan_only` for a loop that also carries a value it never changes. -/
theorem scan_only_carry {C : Type} (c : C)
    (body : C → alloc.vec.Vec scene.Finding → Usize →
      Result (ControlFlow (C × alloc.vec.Vec scene.Finding × Usize) (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (k : Usize) (n K : Nat) (P : scene.Finding → Prop)
    (hk : k.val ≤ n) (room : out.val.length + (n - k.val) * K ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (i : Usize), k.val ≤ i.val → i.val ≤ n →
      (i.val < n → o.val.length + K ≤ Usize.max) →
      body c o i ⦃ r => match r with
        | .done o' => n ≤ i.val ∧ o' = o
        | .cont (c', o', i') =>
          c' = c ∧ i.val < n ∧ i'.val = i.val + 1 ∧ Adds P K o.val o'.val ⦄) :
    loop (fun (c, o, i) => body c o i) (c, out, k)
      ⦃ r => Adds P ((n - k.val) * K) out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => n - p.2.2.val)
    (inv := fun (p : C × alloc.vec.Vec scene.Finding × Usize) => p.1 = c ∧
      k.val ≤ p.2.2.val ∧ p.2.2.val ≤ n ∧ Adds P ((p.2.2.val - k.val) * K) out.val p.2.1.val)
  · rintro ⟨c1, o, i⟩ ⟨hc, h1, h2, h3⟩
    dsimp only at hc h1 h2 h3 ⊢
    subst c1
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
      obtain ⟨c', o', i'⟩ := p
      obtain ⟨hc', hi, hi', hadd⟩ := hr
      dsimp only
      refine ⟨⟨hc', by omega, by omega, ?_, fun f hf => ?_⟩, by omega⟩
      · have : i'.val - k.val = (i.val - k.val) + 1 := by omega
        rw [this, Nat.succ_mul]
        have := hadd.1
        have := h3.1
        omega
      · exact (hadd.2 f hf).elim (h3.2 f) Or.inr
  · exact ⟨rfl, le_rfl, hk, Adds.refl _ _ _⟩

/-! ## The amounts of the two helpers that push -/

/-- A finding of `rule` about `i` and `j`, for two rectangles nearer than `least`. -/
def NearBy (rule : scene.Rule) (least : Int) (i j : Usize) (a b : geom.Rect)
    (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = i ∧ f.b = some j ∧ Nearer least a b ∧ Shortfall least a b f

theorem require_clear_exact (rule : scene.Rule) (least : I32) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_clear rule least i j a b out
      ⦃ r => Adds (NearBy rule least.val i j a b) 1 out.val r.val ⦄ := by
  unfold route.require_clear
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  obtain ⟨m, hm, hm'⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, hn'⟩ := returns (has_area_spec b)
  simp only [hm, hn, Std.bind_ok, lift]
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Adds (NearBy rule least.val i j a b) 1 out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Adds.refl _ _ _)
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
      refine Adds.push hr ⟨rfl, rfl, rfl, ⟨hm'.mp rfl, hn'.mp rfl, ?_⟩, ?_, ?_⟩
      · unfold Close; rw [← hgx, ← hgy]; constructor <;> scalar_tac
      · dsimp only; rw [saturating_sub_val, hgx]; rfl
      · dsimp only; rw [saturating_sub_val, hgy]; rfl

/-- A finding about two segments of one route that meet, with what they share. -/
def MetBy (rule : scene.Rule) (i j : Usize) (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = i ∧ f.b = some j ∧ Meet a b ∧ Shared a b f

/-- A finding about two own-route items that touch or overlap, with what they share (or zero
when they only touch). -/
def SeparatedBy (rule : scene.Rule) (i j : Usize) (a b : geom.Rect) (f : scene.Finding) : Prop :=
  f.rule = rule ∧ f.a = i ∧ f.b = some j ∧ Contact a b ∧
  (Meet a b → Shared a b f) ∧ (¬Meet a b → NoAmount f)

theorem require_separated_exact (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_separated rule i j a b out
      ⦃ r => Adds (SeparatedBy rule i j a b) 1 out.val r.val ⦄ := by
  unfold route.require_separated
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  split
  swap
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  split
  swap
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  have hcont : Contact a b := by
    have : gx.val ≤ 0 := by scalar_tac
    have : gy.val ≤ 0 := by scalar_tac
    unfold Contact; omega
  obtain ⟨o, ho_eq, ho_spec⟩ := returns (intersection_spec a b)
  obtain ⟨o', ho'_eq, ho_ex⟩ := returns (intersection_exact a b)
  obtain rfl : o = o' := by simpa using ho_eq.symm.trans ho'_eq
  simp only [ho_eq, Std.bind_ok]
  apply WP.spec_bind (Pₘ := fun p : I32 × I32 =>
    (Meet a b → p.1.val = min a.x1.val b.x1.val - max a.x0.val b.x0.val ∧
      p.2.val = min a.y1.val b.y1.val - max a.y0.val b.y0.val) ∧
    (¬Meet a b → p.1.val = 0 ∧ p.2.val = 0))
  · cases o with
    | none =>
      simp only [WP.spec_ok]
      exact ⟨fun h => absurd h ho_spec, fun _ => by simp⟩
    | some c =>
      obtain ⟨hmeet, e0, e1, e2, e3⟩ := ho_ex c rfl
      have rc : InRange c := by unfold InRange Admissible at ha hb ⊢; omega
      apply WP.spec_bind (width_exact c rc)
      intro dx hdx
      apply WP.spec_bind (height_exact c rc)
      intro dy hdy
      simp only [WP.spec_ok]
      exact ⟨fun _ => by omega, fun h => absurd hmeet h⟩
  rintro ⟨dx, dy⟩ ⟨hsh, hno⟩
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  refine Adds.push hr ⟨rfl, rfl, rfl, hcont, ?_, ?_⟩
  · intro hm; exact hsh hm
  · intro hnm; exact hno hnm

theorem require_disjoint_exact (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_disjoint rule i j a b out
      ⦃ r => Adds (MetBy rule i j a b) 1 out.val r.val ⦄ := by
  unfold route.require_disjoint
  apply WP.spec_bind (intersection_exact a b)
  intro o ho
  cases o with
  | none => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  | some c =>
    obtain ⟨hmeet, e0, e1, e2, e3⟩ := ho c rfl
    have rc : InRange c := by
      unfold InRange Admissible at ha hb ⊢
      omega
    apply WP.spec_bind (width_exact c rc)
    intro dx hdx
    apply WP.spec_bind (height_exact c rc)
    intro dy hdy
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    refine Adds.push hr ⟨rfl, rfl, rfl, hmeet, ?_⟩
    unfold Shared
    dsimp only
    omega

/-! ## G006: which side, and how far -/

section FirstSides

variable (segment outer inner : geom.Rect)

theorem first_top (across : segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val)
    (near : Nearer 1024 segment (topOf outer inner)) :
    FirstSide segment outer inner (topOf outer inner) := by
  unfold FirstSide sidesAlong
  rw [if_pos across]
  exact ⟨[], _, rfl, by simp, near⟩

theorem first_bottom (across : segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val)
    (top : ¬Nearer 1024 segment (topOf outer inner))
    (near : Nearer 1024 segment (bottomOf outer inner)) :
    FirstSide segment outer inner (bottomOf outer inner) := by
  unfold FirstSide sidesAlong
  rw [if_pos across]
  exact ⟨[topOf outer inner], _, rfl, by simpa using top, near⟩

theorem first_left (upright : segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val)
    (sides : segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val →
      ¬Nearer 1024 segment (topOf outer inner) ∧ ¬Nearer 1024 segment (bottomOf outer inner))
    (near : Nearer 1024 segment (leftOf outer inner)) :
    FirstSide segment outer inner (leftOf outer inner) := by
  unfold FirstSide sidesAlong
  rw [if_pos upright]
  split
  · rename_i across
    exact ⟨[topOf outer inner, bottomOf outer inner], _, rfl, by simpa using sides across, near⟩
  · exact ⟨[], _, rfl, by simp, near⟩

theorem first_right (upright : segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val)
    (sides : segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val →
      ¬Nearer 1024 segment (topOf outer inner) ∧ ¬Nearer 1024 segment (bottomOf outer inner))
    (left : ¬Nearer 1024 segment (leftOf outer inner))
    (near : Nearer 1024 segment (rightOf outer inner)) :
    FirstSide segment outer inner (rightOf outer inner) := by
  unfold FirstSide sidesAlong
  rw [if_pos upright]
  split
  · rename_i across
    refine ⟨[topOf outer inner, bottomOf outer inner, leftOf outer inner], [], rfl, ?_, near⟩
    simpa using ⟨(sides across).1, (sides across).2, left⟩
  · exact ⟨[leftOf outer inner], [], rfl, by simpa using left, near⟩

end FirstSides

/-- `run_along` answers the first side, in the order top, bottom, left, right. -/
theorem run_along_first (segment outer inner : geom.Rect) (hs : InRange segment)
    (ho : InRange outer) (hi : InRange inner) :
    route.run_along segment outer inner
      ⦃ o => ∀ side, o = some side → FirstSide segment outer inner side ⦄ := by
  have top : InRange (topOf outer inner) := ⟨ho.1, ho.2.1, ho.2.2.1, hi.2.1⟩
  have bottom : InRange (bottomOf outer inner) := ⟨ho.1, hi.2.2.2, ho.2.2.1, ho.2.2.2⟩
  have left : InRange (leftOf outer inner) := ⟨ho.1, ho.2.1, hi.1, ho.2.2.2⟩
  have right : InRange (rightOf outer inner) := ⟨hi.2.2.1, ho.2.1, ho.2.2.1, ho.2.2.2⟩
  obtain ⟨b1, h1, k1⟩ := returns (near_spec segment _ hs top)
  obtain ⟨b2, h2, k2⟩ := returns (near_spec segment _ hs bottom)
  obtain ⟨b3, h3, k3⟩ := returns (near_spec segment _ hs left)
  obtain ⟨b4, h4, k4⟩ := returns (near_spec segment _ hs right)
  unfold route.run_along
  apply WP.spec_bind (width_exact segment hs)
  intro w hw
  apply WP.spec_bind (height_exact segment hs)
  intro h hh
  have eTop := first_top segment outer inner
  have eBottom := first_bottom segment outer inner
  have eLeft := first_left segment outer inner
  have eRight := first_right segment outer inner
  unfold topOf at h1 k1 eTop eBottom eLeft eRight
  unfold bottomOf at h2 k2 eBottom eLeft eRight
  unfold leftOf at h3 k3 eLeft eRight
  unfold rightOf at h4 k4 eRight
  have across : (w ≥ h) ↔
      segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val := by
    constructor <;> intro t <;> scalar_tac
  have upright : (h ≥ w) ↔
      segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [h1, h2, h3, h4, Std.bind_ok, across, upright]
  simp only [← k1, ← k2, ← k3, ← k4] at eTop eBottom eLeft eRight
  by_cases hA : segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val <;>
    by_cases hU : segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val <;>
    cases b1 <;> cases b2 <;> cases b3 <;> cases b4 <;>
    simp only [hA, hU, ite_true, ite_false, Bool.false_eq_true, WP.spec_ok, reduceCtorEq,
      IsEmpty.forall_iff, implies_true, Option.some.injEq, forall_eq'] <;>
    first
      | exact eTop hA rfl
      | exact eBottom hA Bool.false_ne_true rfl
      | exact eLeft hU (fun _ => ⟨Bool.false_ne_true, Bool.false_ne_true⟩) rfl
      | exact eLeft hU (fun x => absurd x hA) rfl
      | exact eRight hU (fun _ => ⟨Bool.false_ne_true, Bool.false_ne_true⟩) Bool.false_ne_true rfl
      | exact eRight hU (fun x => absurd x hA) Bool.false_ne_true rfl

theorem box_met_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (j : Usize) (other : scene.Item)
    (hother : s.items.val[j.val]? = some other) (hbox : other.role = .Box)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.box_met s (i, item) edge (j, other) out
      ⦃ r => Adds (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f) 1
        out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have rr := (w.items _ _ hother).rectInRange
  have rs := (w.items _ _ hother).slotInRange
  have inRun : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  unfold route.box_met
  obtain ⟨x, hx, hx'⟩ := returns (holds_an_end_spec s hs j edge)
  obtain ⟨y, hy, hy'⟩ := returns (role_eq_spec item.role .Segment)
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
    ⦃ r => Adds (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f) 1 out.val r.val ⦄
  simp only [hx, Std.bind_ok]
  split
  · have holds : HoldsEnd s j.val edge := hx'.mp (by assumption)
    simp only [hy, Std.bind_ok]
    split
    · have seg : item.role = .Segment := hy'.mp (by assumption)
      obtain ⟨o, ho, ho'⟩ := returns (run_along_spec item.rect other.rect other.slot ri rr rs)
      obtain ⟨o2, ho2, first⟩ := returns (run_along_first item.rect other.rect other.slot ri rr rs)
      obtain rfl : o2 = o := by simpa using ho2.symm.trans ho
      simp only [ho, Std.bind_ok]
      cases o2 with
      | none => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
      | some side =>
        obtain ⟨_, inrange, running⟩ := ho'
        refine WP.spec_mono (require_clear_exact _ _ _ _ _ _ ri inrange out room)
          (fun r hr => hr.mono ?_)
        rintro f ⟨hrule, ha, hfb, near, amount⟩
        rw [ink_gap_val] at near amount
        refine ⟨hrule, j, hfb, ?_, fun it' edge' other' h1 h2 h3 => ?_⟩
        · rw [ha]
          refine ⟨item, edge, other, hit, hother, painted, hedge, hbox, ?_,
            Or.inr ⟨holds, seg, side, running, near⟩⟩
          simp [subjectOf, hrule, ha, hfb]
        · rw [ha] at h1
          cases hit.symm.trans h1
          cases hedge.symm.trans h2
          cases hother.symm.trans h3
          exact ⟨fun n => absurd holds n, fun n => absurd holds n,
            fun _ => ⟨side, first side rfl, amount⟩⟩
    · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  · have none : ¬HoldsEnd s j.val edge := fun h => absurd (hx'.mpr h) (by assumption)
    apply WP.spec_bind (least_from_box_spec s i item.role edge j inRun)
    intro least hl
    refine WP.spec_mono (require_clear_exact _ _ _ _ _ _ ri rr out room)
      (fun r hr => hr.mono ?_)
    rintro f ⟨hrule, ha, hfb, near, amount⟩
    refine ⟨hrule, j, hfb, ?_, fun it' edge' other' h1 h2 h3 => ?_⟩
    · rw [ha]
      refine ⟨item, edge, other, hit, hother, painted, hedge, hbox, ?_, Or.inl ⟨none, ?_⟩⟩
      · simp [subjectOf, hrule, ha, hfb]
      · intro l h0 h1024
        have : l = least.val := by
          by_cases hj : JoinedTo i.val item.role edge j.val
          · rw [h0 hj, hl.1 hj]
          · rw [h1024 hj, hl.2 hj]
        rw [this]; exact near
    · rw [ha] at h1 ⊢
      cases hit.symm.trans h1
      cases hedge.symm.trans h2
      cases hother.symm.trans h3
      refine ⟨fun _ hj => ?_, fun _ hj => ?_, fun h => absurd h none⟩
      · rw [hl.1 hj] at amount; exact amount
      · rw [hl.2 hj] at amount; exact amount

theorem boxes_met_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.boxes_met s i item edge out
      ⦃ r => Adds (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold route.boxes_met route.boxes_met_loop
  refine WP.spec_mono (scan_only (route.boxes_met_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o j _ hj ho
  unfold route.boxes_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact box_met_exact s w hs i item hit painted edge hedge j other hother
      (hb'.mp (by assumption)) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

theorem edge_through_box_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_through_box s out
      ⦃ r => Adds (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold route.edge_through_box route.edge_through_box_loop
  refine WP.spec_mono (scan_only (route.edge_through_box_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold route.edge_through_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
  obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
  simp only [hb, he, Std.bind_ok]
  split
  · have painted : Painted it := hb'.mp (by assumption)
    cases e with
    | none => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
    | some edge => exact boxes_met_exact s w hs i it hit painted edge he'.symm o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

/-! ## G007 -/

theorem overlapped_after_exact (s : scene.Scene) (w : WellFormed s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.overlap.overlapped_after s i item out
      ⦃ r => Adds (fun f => f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f)
        s.items.val.length out.val r.val ⦄ := by
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have ri := (w.items _ _ hit).rectInRange
  unfold route.overlap.overlapped_after route.overlap.overlapped_after_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_only_carry item (route.overlap.overlapped_after_loop.body s i) out k
    s.items.val.length 1 (fun f => f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f) (by omega)
    (by omega) ?_) (fun r hr => ⟨by have := hr.1; omega, hr.2⟩)
  intro o j hkj hj ho
  unfold route.overlap.overlapped_after_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail_carry item _ _ _ _ _ _ hlt hmax
  have ro := (w.items _ _ hother).rectInRange
  have quiet : (ok (item, o) : Result (scene.Item × alloc.vec.Vec scene.Finding))
      ⦃ r => r.1 = item ∧
        Adds (fun f => f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f) 1 o.val r.2.val ⦄ :=
    (WP.spec_ok _).mpr ⟨rfl, Adds.refl _ _ _⟩
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec other.role)
  obtain ⟨x, hx, hx'⟩ := returns (same_index_iff other.edge item.edge)
  obtain ⟨y, hy, hy'⟩ := returns (share_trunk_spec s w i j item other hit hother)
  obtain ⟨z, hz, hz'⟩ := returns (is_crossing_spec item other ri ro)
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
          apply WP.spec_bind (require_clear_exact _ _ _ _ _ _ ri ro o (ho hlt))
          intro r hr
          refine (WP.spec_ok _).mpr ⟨rfl, hr.mono ?_⟩
          rintro f ⟨hrule, ha, hfb, near, amount⟩
          rw [ink_gap_val] at near amount
          refine ⟨hrule, j, hfb, ?_, fun p q hp hq => ?_⟩
          · rw [ha]
            refine ⟨item, other, by omega, hit, hother, painted, hb'.mp rfl,
              fun e => (by cases hx'.mpr e), fun t => (by cases hy'.mpr t),
              fun c => (by cases hz'.mpr c), ?_, near⟩
            simp [subjectOf, hrule, ha, hfb]
          · rw [ha] at hp
            cases hit.symm.trans hp
            cases hother.symm.trans hq
            exact amount

theorem edge_overlap_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.overlap.edge_overlap s out
      ⦃ r => Adds (fun f => f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold route.overlap.edge_overlap route.overlap.edge_overlap_loop
  refine WP.spec_mono (scan_only (route.overlap.edge_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold route.overlap.edge_overlap_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact overlapped_after_exact s w i it hit (hb'.mp (by assumption)) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

/-! ## G008 -/

theorem labels_met_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.labels_met s i item.rect out
      ⦃ r => Adds (fun f => f.rule = .EdgeOverLabel ∧ ClaimsOverLabel s f)
        s.items.val.length out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  unfold route.labels_met route.labels_met_loop
  refine WP.spec_mono (scan_only (route.labels_met_loop.body s i item.rect) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .EdgeOverLabel ∧ ClaimsOverLabel s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o j _ hj ho
  unfold route.labels_met_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Label)
  simp only [hb, Std.bind_ok]
  split
  · have label : other.role = .Label := hb'.mp (by assumption)
    apply WP.spec_bind (room_spec other)
    rintro _ rfl
    have item_ok := w.items _ _ hother
    refine WP.spec_mono (require_clear_exact _ _ _ _ _ _ ri
      (roomOf_inRange item_ok.rectInRange item_ok.slotInRange) o (ho hlt))
      (fun r hr => hr.mono ?_)
    rintro f ⟨hrule, ha, hfb, near, amount⟩
    rw [ink_gap_val] at near amount
    refine ⟨hrule, j, hfb, ?_, fun p q hp hq => ?_⟩
    · rw [ha]
      refine ⟨item, other, hit, hother, painted, label, ?_, near⟩
      simp [subjectOf, hrule, ha, hfb]
    · rw [ha] at hp
      cases hit.symm.trans hp
      cases hother.symm.trans hq
      exact amount
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

theorem edge_over_label_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_over_label s out
      ⦃ r => Adds (fun f => f.rule = .EdgeOverLabel ∧ ClaimsOverLabel s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold route.edge_over_label route.edge_over_label_loop
  refine WP.spec_mono (scan_only (route.edge_over_label_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .EdgeOverLabel ∧ ClaimsOverLabel s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold route.edge_over_label_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
  simp only [hb, Std.bind_ok]
  split
  · exact labels_met_exact s w i it hit (hb'.mp (by assumption)) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

/-! ## G009 -/

/-- A finding with no amounts, from `broken`, that makes the claim. -/
theorem push_broken_exact (s : scene.Scene) (a : Usize) (b : Option Usize)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max)
    (claim : ClaimsRouteBroken s
      { rule := .RouteBroken, a := a, b := b, dx := 0#i32, dy := 0#i32 }) :
    (do
      let f ← route.chain.broken a b
      alloc.vec.Vec.push out f)
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1 out.val r.val ⦄ := by
  unfold route.chain.broken
  simp only [Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  exact Adds.push hr ⟨rfl, claim⟩

theorem break_between_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.break_between s i item edge j other out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1
        out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have run : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  -- A finding without amounts, for a break that is not two segments of the route meeting.
  have bare : BrokenAt s i.val j.val (.RouteBroken, i.val, some j.val) →
      ¬(other.role = .Segment ∧ i.val + 1 < j.val) →
      ClaimsRouteBroken s
        { rule := .RouteBroken, a := i, b := some j, dx := 0#i32, dy := 0#i32 } := by
    intro broken plain
    refine Or.inl ⟨j, rfl, broken, fun x y hx hy => ?_⟩
    cases hit.symm.trans hx
    cases hother.symm.trans hy
    exact ⟨fun h => absurd h plain, fun _ => by simp [NoAmount]⟩
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1 out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Adds.refl _ _ _)
  unfold route.chain.break_between
  simp only [lift, Std.bind_ok]
  have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
    rw [sat_add_val]; have : (1#usize).val = 1 := by simp
    omega
  cases hrole : other.role <;> dsimp only
  case Label => exact quiet
  case Curve => exact quiet
  case Mark => exact quiet
  case Box =>
    obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge run)
    have atFrom : (if i = edge.first then ok (decide (j = edge.«from»)) else ok false)
        ⦃ b => (b = true ↔ i.val = edge.first.val ∧ j.val = edge.«from».val) ⦄ := by
      split
      · simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac
    have atTo : (if i = l then ok (decide (j = edge.to)) else ok false)
        ⦃ b => (b = true ↔ i.val = lastOf edge ∧ j.val = edge.to.val) ⦄ := by
      rw [← hl']
      split
      · simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac
    apply WP.spec_bind atFrom
    intro af haf
    simp only [hl, Std.bind_ok]
    apply WP.spec_bind atTo
    intro at_ hat
    have starts := starts_on_spec s w hs item.rect ri edge run
    have ends := ends_on_spec s w hs item.rect ri edge run
    have first : (if af = true then do
          let b ← route.chain.starts_on s item.rect edge
          ok (item, decide ¬(b = true))
        else ok (item, false)) ⦃ p => p.1 = item ∧
          (p.2 = true ↔ af = true ∧ ¬StartsAt s item.rect edge) ⦄ := by
      split
      · apply WP.spec_bind starts
        intro b hb
        simp only [WP.spec_ok, decide_eq_true_eq, true_and]
        rw [hb]; simp [*]
      · simp_all [WP.spec_ok]
    apply WP.spec_bind first
    rintro ⟨item1, loose⟩ ⟨e1, hloose⟩
    dsimp only at e1 hloose ⊢
    subst item1
    have second : (if at_ = true then do
          let b ← route.chain.ends_on s item.rect edge
          ok (decide ¬(b = true))
        else ok false) ⦃ q => (q = true ↔ at_ = true ∧ ¬EndsAt s item.rect edge) ⦄ := by
      split
      · apply WP.spec_bind ends
        intro b hb
        simp only [WP.spec_ok, decide_eq_true_eq]
        rw [hb]; simp [*]
      · simp_all [WP.spec_ok]
    apply WP.spec_bind second
    intro loose_end hend
    have boxed : ((i.val = edge.first.val ∧ j.val = edge.«from».val ∧
          ¬StartsAt s item.rect edge) ∨
        (i.val = lastOf edge ∧ j.val = edge.to.val ∧ ¬EndsAt s item.rect edge)) →
        ClaimsRouteBroken s
          { rule := .RouteBroken, a := i, b := some j, dx := 0#i32, dy := 0#i32 } := by
      intro h
      refine bare ⟨item, edge, other, hit, hother, hseg, hedge, rfl, Or.inr ⟨hrole, h⟩⟩ ?_
      rw [hrole]; simp
    split
    · have l := hloose.mp (by assumption)
      have a := haf.mp l.1
      exact push_broken_exact s i (some j) out room (boxed (Or.inl ⟨a.1, a.2, l.2⟩))
    split
    · have l := hend.mp (by assumption)
      have a := hat.mp l.1
      exact push_broken_exact s i (some j) out room (boxed (Or.inr ⟨a.1, a.2, l.2⟩))
    exact quiet
  case Segment =>
    obtain ⟨b, hb, hb'⟩ := returns (same_index_iff other.edge item.edge)
    obtain ⟨c, hc, hc'⟩ := returns (join_spec item.rect other.rect ri ro)
    simp only [hb, hc, Std.bind_ok]
    cases b with
    | false =>
      simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
      exact quiet
    | true =>
      have same : other.edge = item.edge := hb'.mp rfl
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
          have apart : ¬Joins item.rect other.rect := fun h => by cases hc'.mpr h
          have claim := bare ⟨item, edge, other, hit, hother, hseg, hedge, rfl,
            Or.inl ⟨hrole, same, Or.inl ⟨h1, apart⟩⟩⟩ (fun h => h2 h.2)
          exact WP.spec_bind (push_broken_exact s i (some j) out room claim)
            (fun r hr => (WP.spec_ok _).mpr hr)
      · simp only [if_neg h1, Std.bind_ok]
        by_cases h2 : i.val + 1 < j.val
        · simp only [if_pos h2]
          refine WP.spec_mono (require_disjoint_exact _ i j _ _ ri ro out room)
            (fun r hr => hr.mono ?_)
          rintro f ⟨hrule, ha, hfb, meet, shared⟩
          refine ⟨hrule, Or.inl ⟨j, hfb, ?_, fun x y hx hy => ?_⟩⟩
          · rw [ha]
            refine ⟨item, edge, other, hit, hother, hseg, hedge, ?_,
              Or.inl ⟨hrole, same, Or.inr ⟨h2, meet⟩⟩⟩
            simp [subjectOf, hrule, ha, hfb]
          · rw [ha] at hx
            cases hit.symm.trans hx
            cases hother.symm.trans hy
            exact ⟨fun _ => shared, fun n => absurd ⟨hrole, by rw [ha]; exact h2⟩ n⟩
        · simp only [if_neg h2]
          exact quiet

theorem breaks_of_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.breaks_of s i item edge out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold route.chain.breaks_of route.chain.breaks_of_loop
  refine WP.spec_mono (scan_only (route.chain.breaks_of_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o j _ hj ho
  unfold route.chain.breaks_of_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  exact break_between_exact s w hs i item hit hseg edge hedge j other hother o (ho hlt)

theorem loose_mark_exact (s : scene.Scene) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.loose_mark s i item.rect edge out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1
        out.val r.val ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.chain.loose_mark route.chain.loose_mark_loop
  simp only [lift, Std.bind_ok]
  have hend : (core.num.Usize.saturating_add edge.first edge.count).val =
      edge.first.val + edge.count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add edge.first edge.count = last at hend
  apply loop.spec_decr_nat
    (measure := fun k : Usize => last.val - k.val)
    (inv := fun k : Usize => edge.first.val ≤ k.val ∧ ∀ (n : Nat) segment, edge.first.val ≤ n →
      n < k.val → n < last.val → s.items.val[n]? = some segment → ¬Meet item.rect segment.rect)
  · intro k ⟨hk, hinv⟩
    unfold route.chain.loose_mark_loop.body
    have one : (1#usize).val = 1 := by simp
    split
    swap
    · have past : last.val ≤ k.val := by scalar_tac
      have claim : ClaimsRouteBroken s
          { rule := .RouteBroken, a := i, b := none, dx := 0#i32, dy := 0#i32 } := by
        refine Or.inr (Or.inl ⟨rfl, ⟨item, edge, hit, hmark, hedge, rfl, fun n segment h1 h2 h3 => ?_⟩,
          by simp [NoAmount]⟩)
        exact hinv n segment h1 (by omega) (by omega) h3
      have push := push_broken_exact s i none out room claim
      unfold route.chain.broken at push ⊢
      simp only [Std.bind_ok] at push ⊢
      exact WP.spec_bind push (fun r hr => (WP.spec_ok _).mpr hr)
    have below : k.val < last.val := by scalar_tac
    have next : ∀ x, s.items.val[k.val]? = x →
        (∀ segment, x = some segment → ¬Meet item.rect segment.rect) →
        (do
          let s2 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont s2 : ControlFlow Usize (alloc.vec.Vec scene.Finding)))
          ⦃ r => match r with
            | .done y => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1
                out.val y.val
            | .cont k' => (edge.first.val ≤ k'.val ∧ ∀ (n : Nat) segment, edge.first.val ≤ n →
                n < k'.val → n < last.val → s.items.val[n]? = some segment →
                  ¬Meet item.rect segment.rect) ∧ last.val - k'.val < last.val - k.val ⦄ := by
      intro x hx free
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have e : k'.val = k.val + 1 := by scalar_tac
      refine (WP.spec_ok _).mpr ⟨⟨by omega, fun n segment h1 h2 h3 h4 => ?_⟩, by omega⟩
      by_cases h : n = k.val
      · subst h; exact free segment (hx.symm.trans h4)
      · exact hinv n segment h1 (by omega) h3 h4
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
    cases hx : s.items.val[k.val]? with
    | none =>
      dsimp only
      refine WP.spec_mono (next _ hx (by simp)) (fun r hr => ?_)
      cases r <;> exact hr
    | some segment =>
      obtain ⟨b, hb, hb'⟩ := returns (intersects_iff item.rect segment.rect)
      simp only [hb, Std.bind_ok]
      split
      · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
      · refine WP.spec_mono (next _ hx (fun seg' e met => ?_)) (fun r hr => by cases r <;> exact hr)
        cases e
        exact absurd (hb'.mpr met) (by assumption)
  · exact ⟨le_rfl, fun n _ h1 h2 => by omega⟩

theorem mark_break_between_exact (s : scene.Scene) (w : WellFormed s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (g : GoodEdge s edge)
    (lo hi : Usize) (hstand : StandsOn s i.val item edge lo.val hi.val)
    (hlo : lo.val + 1 ≤ Usize.max) (j : Usize) (other : scene.Item)
    (hother : s.items.val[j.val]? = some other) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) :
    route.chain.mark_break_between s (i, item) edge (lo, hi) (j, other) out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1
        out.val r.val ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have quiet : (ok out : Result (alloc.vec.Vec scene.Finding))
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) 1 out.val r.val ⦄ :=
    (WP.spec_ok _).mpr (Adds.refl _ _ _)
  have lift_sep : ∀ (body : (other.role = .Segment ∧ (j.val < hi.val - 1 ∨ lo.val + 1 < j.val)) ∨
        (other.role = .Mark ∧ i.val < j.val ∧ ∃ lo2 hi2, StandsOn s j.val other edge lo2 hi2 ∧
          ((hi.val < lo2 ∨ hi2 < lo.val) ∨ IsHead s item edge ∨ IsHead s other edge))),
      other.edge = item.edge →
      ∀ f, SeparatedBy .RouteBroken i j item.rect other.rect f →
        f.rule = .RouteBroken ∧ ClaimsRouteBroken s f := by
    intro body hsame f ⟨hr, ha, hb, hcont, hsh, hno⟩
    refine ⟨hr, Or.inr (Or.inr ⟨j, hb, ?_, fun it' o' h1 h2 => ?_⟩)⟩
    · refine ⟨item, edge, other, lo.val, hi.val, ha ▸ hit, hother, hmark, hedge, hsame,
        ha ▸ hstand, ?_, hcont, ha ▸ body⟩
      simp [subjectOf, hr, ha, hb]
    · rw [ha] at h1
      cases hit.symm.trans h1
      cases hother.symm.trans h2
      exact ⟨hsh, hno⟩
  unfold route.chain.mark_break_between
  apply WP.spec_bind (same_index_iff other.edge item.edge)
  intro b hb'
  cases b with
  | false => simp only [Bool.false_eq_true, ite_false]; exact quiet
  | true =>
    have hsame : other.edge = item.edge := hb'.mp rfl
    simp only [ite_true]
    cases hrole : other.role <;> dsimp only
    case Box => exact quiet
    case Label => exact quiet
    case Curve => exact quiet
    case Segment =>
      apply WP.spec_bind (outside_span_spec j lo hi hlo)
      intro b1 hb1
      split
      · refine WP.spec_mono (require_separated_exact _ i j item.rect other.rect ri ro out room)
          (fun r hr => hr.mono (lift_sep (Or.inl ⟨hrole, hb1.mp (by assumption)⟩) hsame))
      · exact quiet
    case Mark =>
      split
      swap
      · exact quiet
      have hlt : i.val < j.val := by scalar_tac
      obtain ⟨o2, ho2, ho2'⟩ := returns (stands_on_spec s j other edge g)
      simp only [ho2, Std.bind_ok]
      cases o2 with
      | none => exact quiet
      | some p =>
        obtain ⟨lo2, hi2⟩ := p
        dsimp only
        have hs2 : StandsOn s j.val other edge lo2.val hi2.val :=
          (ho2' lo2.val hi2.val).mpr ⟨lo2, hi2, rfl, rfl, rfl⟩
        apply WP.spec_bind (marks_must_part_spec s item other edge g ri ro lo hi lo2 hi2)
        intro b1 hb1
        split
        · refine WP.spec_mono (require_separated_exact _ i j item.rect other.rect ri ro out room)
            (fun r hr => hr.mono (lift_sep
              (Or.inr ⟨hrole, hlt, lo2.val, hi2.val, hs2, hb1.mp (by assumption)⟩) hsame))
        · exact quiet

theorem own_mark_breaks_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge) (g : GoodEdge s edge) (lo hi : Usize)
    (hstand : StandsOn s i.val item edge lo.val hi.val) (hlo : lo.val + 1 ≤ Usize.max)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.chain.own_mark_breaks s i item edge (lo, hi) out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f)
        s.items.val.length out.val r.val ⦄ := by
  unfold route.chain.own_mark_breaks route.chain.own_mark_breaks_loop
  refine WP.spec_mono (scan_only (route.chain.own_mark_breaks_loop.body s i item edge (lo, hi)) out 0#usize
    s.items.val.length 1 (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o j _ hj ho
  unfold route.chain.own_mark_breaks_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  exact mark_break_between_exact s w i item hit hmark edge hedge g lo hi hstand hlo j other
    hother o (ho hlt)

theorem route_broken_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.chain.route_broken s out
      ⦃ r => Adds (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f)
        (s.items.val.length * s.items.val.length) out.val r.val ⦄ := by
  unfold route.chain.route_broken route.chain.route_broken_loop
  refine WP.spec_mono (scan_only (route.chain.route_broken_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun f => f.rule = .RouteBroken ∧ ClaimsRouteBroken s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold route.chain.route_broken_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  have one : 1 ≤ s.items.val.length := by omega
  obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
  simp only [he, Std.bind_ok]
  cases e with
  | none => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  | some edge =>
    dsimp only
    have g : GoodEdge s edge := good_edge s w it edge he'.symm
    have run : edge.first.val + edge.count.val ≤ s.items.val.length := g.inItems
    cases hrole : it.role <;> dsimp only
    case Box => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
    case Label => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
    case Curve => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
    case Segment => exact breaks_of_exact s w hs i it hit hrole edge he'.symm o (ho hlt)
    case Mark =>
      obtain ⟨o2, ho2, ho2'⟩ := returns (stands_on_spec s i it edge g)
      simp only [ho2, Std.bind_ok]
      cases o2 with
      | none =>
        exact WP.spec_mono (loose_mark_exact s i it hit hrole edge he'.symm run o
          (by have := ho hlt; omega)) (fun r hr => hr.weaken one)
      | some p =>
        obtain ⟨lo, hi⟩ := p
        dsimp only
        have hst : StandsOn s i.val it edge lo.val hi.val :=
          (ho2' lo.val hi.val).mpr ⟨lo, hi, rfl, rfl, rfl⟩
        have hlo : lo.val + 1 ≤ Usize.max := by
          rcases hst with ⟨hs', _⟩ | ⟨_, tl, _⟩
          · rw [hrole] at hs'; cases hs'
          · have : lo.val < edge.first.val + edge.count.val := tl.2.1
            omega
        exact own_mark_breaks_exact s w i it hit hrole edge he'.symm g lo hi hst hlo o (ho hlt)

/-! ## All the route rules -/

/-- A finding of a route rule that makes the claim of its rule. -/
def RouteClaim (s : scene.Scene) (f : scene.Finding) : Prop :=
  (f.rule = .EdgeThroughBox ∧ ClaimsThroughBox s f) ∨
  (f.rule = .EdgeOverlap ∧ ClaimsEdgeOverlap s f) ∨
  (f.rule = .EdgeOverLabel ∧ ClaimsOverLabel s f) ∨
  (f.rule = .RouteBroken ∧ ClaimsRouteBroken s f)

theorem check_routes_exact (a : scene.Admitted) (w : WellFormed a.scene)
    (hs : ParentsEarlier a.scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 5 * (a.scene.items.val.length * a.scene.items.val.length)
      ≤ Usize.max) :
    route.check_routes a out ⦃ r =>
      Adds (RouteClaim a.scene) (5 * (a.scene.items.val.length * a.scene.items.val.length))
        out.val r.val ⦄ := by
  unfold route.check_routes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (edge_through_box_exact a.scene w hs out (by omega))
  intro o1 a1
  have l1 := a1.1
  apply WP.spec_bind (edge_overlap_exact a.scene w o1 (by omega))
  intro o2 a2
  have l2 := a2.1
  apply WP.spec_bind (edge_over_label_exact a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.1
  apply WP.spec_mono (route_broken_exact a.scene w hs o3 (by omega))
  intro r a4
  have b1 := a1.mono (Q := RouteClaim a.scene) (fun f h => Or.inl h)
  have b2 := a2.mono (Q := RouteClaim a.scene) (fun f h => Or.inr (Or.inl h))
  have b3 := a3.mono (Q := RouteClaim a.scene) (fun f h => Or.inr (Or.inr (Or.inl h)))
  have b4 := a4.mono (Q := RouteClaim a.scene) (fun f h => Or.inr (Or.inr (Or.inr h)))
  exact (((b1.trans b2).trans b3).trans b4).weaken (by omega)

end Tympan.Kernel
