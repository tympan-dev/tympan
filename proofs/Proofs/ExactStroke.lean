import Proofs.ExactRoute

/-!
# The findings about strokes are exact (T1c, a chart's lines: G001, G002, G013)

Every finding that a stroke rule appends makes a true claim. These findings have no amounts.
The stroke's ink is the one of `Stroke.lean`, the square of its half width swept along it.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- A pass over the strokes whose every turn appends at most one finding, satisfying `P`. -/
theorem group_scan_only (n : Nat)
    (body : alloc.vec.Vec scene.Finding → Usize → Usize →
      Result (ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
        (alloc.vec.Vec scene.Finding)))
    (out : alloc.vec.Vec scene.Finding) (P : scene.Finding → Prop)
    (room : out.val.length + n ≤ Usize.max)
    (turn : ∀ (o : alloc.vec.Vec scene.Finding) (u k : Usize), k.val ≤ n →
      (k.val < n → o.val.length + 1 ≤ Usize.max) →
      body o u k ⦃ r => match r with
        | .done o' => n ≤ k.val ∧ o' = o
        | .cont (o', _, k') => k.val < n ∧ k'.val = k.val + 1 ∧ Adds P 1 o.val o'.val ⦄) :
    loop (fun (o, u, k) => body o u k) (out, 0#usize, 0#usize)
      ⦃ r => Adds P n out.val r.val ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) => n - p.2.2.val)
    (inv := fun (p : alloc.vec.Vec scene.Finding × Usize × Usize) =>
      p.2.2.val ≤ n ∧ Adds P p.2.2.val out.val p.1.val)
  · rintro ⟨o, u, k⟩ ⟨hk, hadds⟩
    dsimp only at hk hadds ⊢
    have hroom : k.val < n → o.val.length + 1 ≤ Usize.max := by
      intro h
      have := hadds.1
      omega
    apply WP.spec_mono (turn o u k hk hroom)
    intro r hr
    cases r with
    | done o' =>
      obtain ⟨_, rfl⟩ := hr
      exact hadds.weaken hk
    | cont p =>
      obtain ⟨o', u', k'⟩ := p
      obtain ⟨hlt, hk', step⟩ := hr
      dsimp only
      refine ⟨⟨by omega, ?_⟩, by omega⟩
      rw [hk']; exact hadds.trans step
  · exact ⟨by simp, by simpa using Adds.refl P 0 out.val⟩

/-- Push one finding, which makes its claim, and move past its group. -/
theorem report_group_exact (P : scene.Finding → Prop) (o : alloc.vec.Vec scene.Finding)
    (rule : scene.Rule) (a : Usize) (b : Option Usize) (g : Usize)
    (room : o.val.length + 1 ≤ Usize.max)
    (claim : P { rule := rule, a := a, b := b, dx := 0#i32, dy := 0#i32 }) :
    (do
      let f ← stroke.finding rule a b
      let out ← alloc.vec.Vec.push o f
      let u ← lift (core.num.Usize.saturating_add g 1#usize)
      ok (out, u))
      ⦃ r => Adds P 1 o.val r.1.val ⦄ := by
  unfold stroke.finding
  simp only [Std.bind_ok]
  apply WP.spec_bind (alloc.vec.Vec.push_spec _ _ (by omega))
  intro out hout
  apply WP.spec_bind (sat_add_spec g 1#usize)
  intro u _
  simp only [WP.spec_ok]
  exact Adds.push hout claim

/-- The end of a turn: what the turn made of the findings, then the next stroke. -/
theorem stroke_tail (P : scene.Finding → Prop) (n : Nat)
    (part : Result (alloc.vec.Vec scene.Finding × Usize))
    (o : alloc.vec.Vec scene.Finding) (k : Usize) (hlt : k.val < n) (hmax : n ≤ Usize.max)
    (h : part ⦃ r => Adds P 1 o.val r.1.val ⦄) :
    (do
      let (o', u') ← part
      let k' ← lift (core.num.Usize.saturating_add k 1#usize)
      ok (cont (o', u', k') : ControlFlow (alloc.vec.Vec scene.Finding × Usize × Usize)
        (alloc.vec.Vec scene.Finding)))
      ⦃ r => match r with
        | .done o' => n ≤ k.val ∧ o' = o
        | .cont (o', _, k') => k.val < n ∧ k'.val = k.val + 1 ∧ Adds P 1 o.val o'.val ⦄ := by
  apply WP.spec_bind h
  rintro ⟨o', u'⟩ h'
  apply WP.spec_bind (sat_add_spec k 1#usize)
  intro k' hk'
  have : k'.val = k.val + 1 := by scalar_tac
  simp only [WP.spec_ok]
  exact ⟨hlt, this, h'⟩

theorem outside_canvas_strokes_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_canvas s out
      ⦃ r => Adds (fun f => f.rule = .StrokeOutsideCanvas ∧ ClaimsStrokeOutsideCanvas s f)
        s.strokes.val.length out.val r.val ⦄ := by
  unfold stroke.outside_canvas stroke.outside_canvas_loop
  refine group_scan_only s.strokes.val.length (stroke.outside_canvas_loop.body s) out _ room ?_
  intro o u k hk ho
  unfold stroke.outside_canvas_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply stroke_tail _ _ _ _ _ hlt hmax
  split
  · apply WP.spec_bind (ink_spec st sok.aInRange sok.bInRange sok.halfNonneg sok.halfSmall)
    intro ink hink
    obtain ⟨b, hb, hb'⟩ := returns (contains_spec s.canvas ink)
    simp only [hb, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _
    · have leaves : ¬InkWithin s.canvas st := fun h =>
        absurd (hb'.mpr ((hink _).mpr h)) (by assumption)
      refine report_group_exact _ o _ _ _ st.group (ho hlt)
        ⟨rfl, ⟨k.val, st, hst, leaves, ?_⟩, by simp [NoAmount]⟩
      simp [subjectOf]
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem outside_parent_strokes_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.outside_parent s out
      ⦃ r => Adds (fun f => f.rule = .StrokeOutsideParent ∧ ClaimsStrokeOutsideParent s f)
        s.strokes.val.length out.val r.val ⦄ := by
  unfold stroke.outside_parent stroke.outside_parent_loop
  refine group_scan_only s.strokes.val.length (stroke.outside_parent_loop.body s) out _ room ?_
  intro o u k hk ho
  unfold stroke.outside_parent_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply stroke_tail _ _ _ _ _ hlt hmax
  split
  · obtain ⟨b, hb, hb'⟩ := returns (held_spec s st sok.aInRange sok.bInRange sok.halfNonneg
      sok.halfSmall)
    simp only [hb, Std.bind_ok]
    split
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _
    · have loose : ¬HeldByParent s st := fun h => absurd (hb'.mpr h) (by assumption)
      refine report_group_exact _ o _ _ _ st.group (ho hlt)
        ⟨rfl, ⟨k.val, st, hst, loose, ?_⟩, by simp [NoAmount]⟩
      simp [subjectOf]
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem strokes_on_exact (s : scene.Scene) (w : WellFormed s) (i : Usize) (it : scene.Item)
    (hit : s.items.val[i.val]? = some it) (hlabel : it.role = .Label)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on s i (roomOf it) out
      ⦃ r => Adds (fun f => f.rule = .LabelOnStroke ∧ ClaimsLabelOnStroke s f)
        s.strokes.val.length out.val r.val ⦄ := by
  have item := w.items _ _ hit
  have hl := roomOf_inRange item.rectInRange item.slotInRange
  unfold stroke.strokes_on stroke.strokes_on_loop
  refine group_scan_only s.strokes.val.length (stroke.strokes_on_loop.body s i (roomOf it)) out _
    room ?_
  intro o u k hk ho
  unfold stroke.strokes_on_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply stroke_tail _ _ _ _ _ hlt hmax
  split
  · obtain ⟨b, hb, hb'⟩ := returns (stroke_meets_iff st (roomOf it) sok.aInRange sok.bInRange hl
      sok.halfNonneg sok.halfSmall)
    simp only [hb, Std.bind_ok]
    split
    · have comes : Comes st (roomOf it) := hb'.mp (by assumption)
      refine report_group_exact _ o _ _ _ st.group (ho hlt)
        ⟨rfl, ⟨it, k.val, st, hit, hlabel, hst, comes, ?_⟩, by simp [NoAmount]⟩
      simp [subjectOf]
    · simp only [WP.spec_ok]; exact Adds.refl _ _ _
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem on_labels_exact (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_labels s out
      ⦃ r => Adds (fun f => f.rule = .LabelOnStroke ∧ ClaimsLabelOnStroke s f)
        (s.items.val.length * s.strokes.val.length) out.val r.val ⦄ := by
  unfold stroke.on_labels stroke.on_labels_loop
  refine WP.spec_mono (scan_only (stroke.on_labels_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length
    (fun f => f.rule = .LabelOnStroke ∧ ClaimsLabelOnStroke s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold stroke.on_labels_loop.body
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
    exact strokes_on_exact s w i it hit (hb'.mp (by assumption)) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

theorem strokes_on_box_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (it : scene.Item) (hit : s.items.val[i.val]? = some it) (hbox : it.role = .Box)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.strokes.val.length ≤ Usize.max) :
    stroke.strokes_on_box s i it.rect out
      ⦃ r => Adds (fun f => f.rule = .StrokeThroughBox ∧ ClaimsStrokeThroughBox s f)
        s.strokes.val.length out.val r.val ⦄ := by
  have item := w.items _ _ hit
  unfold stroke.strokes_on_box stroke.strokes_on_box_loop
  refine group_scan_only s.strokes.val.length (stroke.strokes_on_box_loop.body s i it.rect) out _
    room ?_
  intro o u k hk ho
  unfold stroke.strokes_on_box_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨st, hst, hlt, hmax, hget⟩ := stroke_at s k (by assumption)
  have sok := w.strokes _ _ hst
  simp only [hget, Std.bind_ok]
  apply stroke_tail _ _ _ _ _ hlt hmax
  split
  · obtain ⟨bb, hbb, hbb'⟩ := returns (blocks_boxes_spec s w st.group)
    simp only [hbb, Std.bind_ok]
    cases bb with
    | false => simp only [Bool.false_eq_true, ite_false, WP.spec_ok]; exact Adds.refl _ _ _
    | true =>
      simp only [ite_true]
      have hblk : BlocksBoxes s st.group.val := hbb'.mp rfl
      obtain ⟨hh, hhh, hhh'⟩ := returns (holds_stroke_spec s hs i st.parent)
      simp only [hhh, Std.bind_ok]
      cases hh with
      | true => simp only [ite_true, WP.spec_ok]; exact Adds.refl _ _ _
      | false =>
        simp only [Bool.false_eq_true, ite_false]
        have hnh : ¬HoldsStroke s i.val st.parent := fun h => by have := hhh'.mpr h; cases this
        obtain ⟨cm, hcm, hcm'⟩ := returns (stroke_meets_iff st it.rect sok.aInRange sok.bInRange
          item.rectInRange sok.halfNonneg sok.halfSmall)
        simp only [hcm, Std.bind_ok]
        cases cm with
        | false => simp only [Bool.false_eq_true, ite_false, WP.spec_ok]; exact Adds.refl _ _ _
        | true =>
          simp only [ite_true]
          refine report_group_exact _ o _ _ _ st.group (ho hlt)
            ⟨rfl, ⟨it, k.val, st, hit, hbox, hst, hblk, hnh, hcm'.mp rfl, ?_⟩, by simp [NoAmount]⟩
          simp [subjectOf]
  · simp only [WP.spec_ok]; exact Adds.refl _ _ _

theorem on_boxes_exact (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.strokes.val.length ≤ Usize.max) :
    stroke.on_boxes s out
      ⦃ r => Adds (fun f => f.rule = .StrokeThroughBox ∧ ClaimsStrokeThroughBox s f)
        (s.items.val.length * s.strokes.val.length) out.val r.val ⦄ := by
  unfold stroke.on_boxes stroke.on_boxes_loop
  refine WP.spec_mono (scan_only (stroke.on_boxes_loop.body s) out 0#usize
    s.items.val.length s.strokes.val.length
    (fun f => f.rule = .StrokeThroughBox ∧ ClaimsStrokeThroughBox s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o i _ hi ho
  unfold stroke.on_boxes_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec it.role .Box)
  simp only [hb, Std.bind_ok]
  split
  · exact strokes_on_box_exact s w hs i it hit (hb'.mp (by assumption)) o (ho hlt)
  · exact (WP.spec_ok _).mpr (Adds.refl _ _ _)

theorem broken_arrows_exact (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.groups.val.length ≤ Usize.max) :
    stroke.broken_arrows s out
      ⦃ r => Adds (fun f => f.rule = .StrokeBroken ∧ ClaimsStrokeBroken s f)
        s.groups.val.length out.val r.val ⦄ := by
  unfold stroke.broken_arrows stroke.broken_arrows_loop
  refine WP.spec_mono (scan_only (stroke.broken_arrows_loop.body s) out 0#usize
    s.groups.val.length 1 (fun f => f.rule = .StrokeBroken ∧ ClaimsStrokeBroken s f) (by simp)
    (by simpa using room) ?_) (fun r hr => by simpa using hr)
  intro o k _ hk ho
  unfold stroke.broken_arrows_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨entry, hentry, hlt, hmax, hget⟩ := group_at s k (by assumption)
  simp only [hget, Std.bind_ok]
  apply only_tail _ _ _ _ _ _ hlt hmax
  cases hkind : entry.kind with
  | Line => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  | PassBox => exact (WP.spec_ok _).mpr (Adds.refl _ _ _)
  | Arrow fg tg =>
    obtain ⟨b, hb, hb'⟩ := returns (arrow_joined_spec s w entry.group fg tg)
    simp only [hb, Std.bind_ok]
    cases b with
    | true => simp only [ite_true, WP.spec_ok]; exact Adds.refl _ _ _
    | false =>
      simp only [Bool.false_eq_true, ite_false]
      unfold stroke.finding
      simp only [Std.bind_ok]
      apply WP.spec_mono (alloc.vec.Vec.push_spec o _ (by have := ho hlt; omega))
      intro r hr
      refine Adds.push hr ⟨rfl, ⟨k.val, entry, fg, tg, hentry, hkind,
        (fun hj => by have := hb'.mpr hj; cases this), ?_⟩, by simp [NoAmount]⟩
      simp [subjectOf]

/-- A finding of a stroke rule that makes the claim of its rule. -/
def StrokeClaim (s : scene.Scene) (f : scene.Finding) : Prop :=
  (f.rule = .StrokeOutsideCanvas ∧ ClaimsStrokeOutsideCanvas s f) ∨
  (f.rule = .StrokeOutsideParent ∧ ClaimsStrokeOutsideParent s f) ∨
  (f.rule = .LabelOnStroke ∧ ClaimsLabelOnStroke s f) ∨
  (f.rule = .StrokeThroughBox ∧ ClaimsStrokeThroughBox s f) ∨
  (f.rule = .StrokeBroken ∧ ClaimsStrokeBroken s f)

theorem check_strokes_exact (a : scene.Admitted) (w : WellFormed a.scene)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 537003008 ≤ Usize.max) :
    stroke.check_strokes a out
      ⦃ r => Adds (StrokeClaim a.scene) 537003008 out.val r.val ⦄ := by
  have hs_p : ParentsEarlier a.scene :=
    fun k x p hk hp => ((w.items k x hk).parentIsEarlierBox p hp).1
  have hn := w.itemCount
  have hs := w.strokeCount
  have hg := w.groupCount
  have product : a.scene.items.val.length * a.scene.strokes.val.length ≤ 268435456 :=
    Nat.mul_le_mul hn hs
  unfold stroke.check_strokes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (outside_canvas_strokes_exact a.scene w out (by omega))
  intro o1 a1
  have l1 := a1.1
  apply WP.spec_bind (outside_parent_strokes_exact a.scene w o1 (by omega))
  intro o2 a2
  have l2 := a2.1
  apply WP.spec_bind (on_labels_exact a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.1
  apply WP.spec_bind (on_boxes_exact a.scene w hs_p o3 (by omega))
  intro o4 a4
  have l4 := a4.1
  apply WP.spec_mono (broken_arrows_exact a.scene w o4 (by omega))
  intro r a5
  have b1 := a1.mono (Q := StrokeClaim a.scene) (fun f h => Or.inl h)
  have b2 := a2.mono (Q := StrokeClaim a.scene) (fun f h => Or.inr (Or.inl h))
  have b3 := a3.mono (Q := StrokeClaim a.scene) (fun f h => Or.inr (Or.inr (Or.inl h)))
  have b4 := a4.mono (Q := StrokeClaim a.scene) (fun f h => Or.inr (Or.inr (Or.inr (Or.inl h))))
  have b5 := a5.mono (Q := StrokeClaim a.scene) (fun f h => Or.inr (Or.inr (Or.inr (Or.inr h))))
  exact ((((b1.trans b2).trans b3).trans b4).trans b5).weaken (by omega)

end Tympan.Kernel
