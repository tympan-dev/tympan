import Proofs.Route
import Proofs.Snap
import Proofs.Sound
import Proofs.Stroke

/-!
# The rest of totality (T0)

`crossings` on a scene that `admit` gave, and `stroke_meets` and `snap_rect` on every input,
beyond the limits and the order that their other theorems assume.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## `stroke_meets` -/

theorem times_total (a b : I64) : snap.times a b ⦃ _ => True ⦄ := by
  unfold snap.times
  simp only [lift, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem spans_total (a b : I32) (low high : I64) : stroke.spans a b low high ⦃ _ => True ⦄ := by
  exact WP.spec_mono (spans_spec a b low high) (fun _ _ => trivial)

theorem side_total (a b : geom.Point) (x y : I64) : stroke.side a b x y ⦃ _ => True ⦄ := by
  unfold stroke.side
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  simp [WP.spec_ok]

theorem any_positive_total (a b c d : I64) : stroke.any_positive a b c d ⦃ _ => True ⦄ := by
  unfold stroke.any_positive
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  split <;> simp [WP.spec_ok]

theorem any_negative_total (a b c d : I64) : stroke.any_negative a b c d ⦃ _ => True ⦄ := by
  unfold stroke.any_negative
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  split <;> simp [WP.spec_ok]

theorem straddles_total (a b : geom.Point) (r : stroke.Wide) :
    stroke.straddles a b r ⦃ _ => True ⦄ := by
  unfold stroke.straddles
  apply WP.spec_bind (side_total _ _ _ _)
  intro p _
  apply WP.spec_bind (side_total _ _ _ _)
  intro q _
  apply WP.spec_bind (side_total _ _ _ _)
  intro t _
  apply WP.spec_bind (side_total _ _ _ _)
  intro u _
  apply WP.spec_bind (any_positive_total _ _ _ _)
  intro c _
  split
  · exact any_negative_total _ _ _ _
  · simp [WP.spec_ok]

/-- `stroke_meets` returns for every stroke and every rectangle, within the limits or not. -/
theorem stroke_meets_total (st : scene.Stroke) (r : geom.Rect) :
    stroke.stroke_meets st r ⦃ _ => True ⦄ := by
  unfold stroke.stroke_meets
  split
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (spans_total _ _ _ _)
  intro b _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (spans_total _ _ _ _)
  intro c _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (is_point_spec st)
  intro p _
  split
  · simp [WP.spec_ok]
  · exact straddles_total _ _ _

/-! ## `snap_rect` -/

theorem floor_div_total (n d : I64) : snap.floor_div n d ⦃ _ => True ⦄ := by
  unfold snap.floor_div
  simp only [lift, Std.bind_ok]
  repeat' split
  all_goals simp [WP.spec_ok]

theorem snap_total (c : I32) (r : snap.Ratio) : snap.snap c r ⦃ _ => True ⦄ := by
  unfold snap.snap
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (times_total _ _)
  intro _ _
  apply WP.spec_bind (floor_div_total _ _)
  intro q _
  apply WP.spec_mono (narrow_spec q)
  intro _ _
  trivial

/-- `snap_rect` returns for every rectangle, inverted or not, and every ratio. -/
theorem snap_rect_total (rect : geom.Rect) (r : snap.Ratio) :
    snap.snap_rect rect r ⦃ _ => True ⦄ := by
  unfold snap.snap_rect
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  apply WP.spec_bind (snap_total _ _)
  intro _ _
  repeat' split
  all_goals simp [WP.spec_ok]

/-- What comes of any rectangle: the near edges snapped, and each far edge snapped unless that
would put it before the near one. So the result is never inverted. -/
theorem snap_rect_any_spec (rect : geom.Rect) (r : snap.Ratio) (v : Valid r) :
    snap.snap_rect rect r ⦃ s =>
      s.x0.val = pixelOf r rect.x0 ∧ s.y0.val = pixelOf r rect.y0 ∧
      s.x1.val = max (pixelOf r rect.x0) (pixelOf r rect.x1) ∧
      s.y1.val = max (pixelOf r rect.y0) (pixelOf r rect.y1) ⦄ := by
  unfold snap.snap_rect
  apply WP.spec_bind (snap_spec rect.x0 r v)
  intro x0 h0
  apply WP.spec_bind (snap_spec rect.y0 r v)
  intro y0 h1
  apply WP.spec_bind (snap_spec rect.x1 r v)
  intro x1 h2
  apply WP.spec_bind (snap_spec rect.y1 r v)
  intro y1 h3
  unfold pixelOf
  have ix : ∀ {a b : I32}, a < b → a.val < b.val := fun h => by scalar_tac
  have iy : ∀ {a b : I32}, ¬a < b → b.val ≤ a.val := fun h => by scalar_tac
  by_cases hx : x1 < x0 <;> by_cases hy : y1 < y0
  all_goals
    simp only [hx, hy, ite_true, ite_false, Std.bind_ok, WP.spec_ok]
    first
      | have a := ix hx
      | have a := iy hx
    first
      | have b := ix hy
      | have b := iy hy
    refine ⟨h0, h1, ?_, ?_⟩ <;> omega

/-! ## `crossings` -/

/-- The segments of edge `e`, and of every edge below `n`. -/
def segmentsOf (s : scene.Scene) (e : Nat) : Nat := (s.edges.val[e]?.map (·.count.val)).getD 0

def segmentsBelow (s : scene.Scene) (n : Nat) : Nat := ∑ e ∈ Finset.range n, segmentsOf s e

theorem segmentsBelow_succ (s : scene.Scene) (n : Nat) :
    segmentsBelow s (n + 1) = segmentsBelow s n + segmentsOf s n := by
  simp [segmentsBelow, Finset.sum_range_succ]

theorem segmentsBelow_mono (s : scene.Scene) {m n : Nat} (h : m ≤ n) :
    segmentsBelow s m ≤ segmentsBelow s n :=
  Finset.sum_le_sum_of_subset (Finset.range_mono h)

/-- No two edges share a segment, so all their segments are no more than the items. -/
theorem segments_le_items (s : scene.Scene) (w : WellFormed s) :
    segmentsBelow s s.edges.val.length ≤ s.items.val.length := by
  let run : Nat → Finset Nat := fun e =>
    match s.edges.val[e]? with
    | some edge => Finset.Ico edge.first.val (edge.first.val + edge.count.val)
    | none => ∅
  have card : ∀ e, (run e).card = segmentsOf s e := by
    intro e
    simp only [run, segmentsOf]
    cases s.edges.val[e]? <;> simp
  have owned : ∀ e x, x ∈ run e → ∃ it own, s.items.val[x]? = some it ∧ it.edge = some own ∧
      own.val = e := by
    intro e x hx
    simp only [run] at hx
    cases h : s.edges.val[e]? with
    | none => simp [h] at hx
    | some edge =>
      simp only [h, Finset.mem_Ico] at hx
      obtain ⟨it, own, hit, _, hown, val⟩ := (w.edges e edge h).run x hx.1 hx.2
      exact ⟨it, own, hit, hown, val⟩
  have disjoint : (↑(Finset.range s.edges.val.length) : Set Nat).PairwiseDisjoint run := by
    intro a _ b _ ne
    refine Finset.disjoint_left.mpr fun x ha hb => ne ?_
    obtain ⟨i, o, hi, ho, va⟩ := owned a x ha
    obtain ⟨j, p, hj, hp, vb⟩ := owned b x hb
    obtain rfl : i = j := by simpa using hi.symm.trans hj
    obtain rfl : o = p := by simpa using ho.symm.trans hp
    omega
  have inside : (Finset.range s.edges.val.length).biUnion run ⊆ Finset.range s.items.val.length := by
    intro x hx
    obtain ⟨e, _, he⟩ := Finset.mem_biUnion.mp hx
    obtain ⟨it, _, hit, _⟩ := owned e x he
    exact Finset.mem_range.mpr (List.getElem?_eq_some_iff.mp hit).1
  have h := Finset.card_le_card inside
  rw [Finset.card_biUnion disjoint, Finset.card_range] at h
  simpa only [segmentsBelow, card] using h

theorem axis_total (r : geom.Rect) : route.convention.axis r ⦃ _ => True ⦄ := by
  unfold route.convention.axis
  apply WP.spec_bind (width_spec r)
  intro _ _
  apply WP.spec_bind (height_spec r)
  intro _ _
  repeat' split
  all_goals simp [WP.spec_ok]

theorem goes_past_total (low high lo hi by' : I32) :
    route.convention.goes_past low high lo hi by' ⦃ _ => True ⦄ := by
  unfold route.convention.goes_past
  simp only [lift, Std.bind_ok]
  split <;> simp [WP.spec_ok]

theorem crosses_total (a d : geom.Rect) : route.convention.crosses a d ⦃ _ => True ⦄ := by
  unfold route.convention.crosses
  apply WP.spec_bind (axis_total a)
  intro o _
  apply WP.spec_bind (Pₘ := fun _ => True)
  · repeat' split
    all_goals simp [WP.spec_ok]
  intro b _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (axis_total d)
  intro o1 _
  apply WP.spec_bind (Pₘ := fun _ => True)
  · repeat' split
    all_goals simp [WP.spec_ok]
  intro b1 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (height_spec a)
  intro _ _
  apply WP.spec_bind (goes_past_total _ _ _ _ _)
  intro b2 _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (width_spec d)
  intro _ _
  exact goes_past_total _ _ _ _ _

theorem cross_total (a b : geom.Rect) : route.convention.cross a b ⦃ _ => True ⦄ := by
  unfold route.convention.cross
  apply WP.spec_bind (crosses_total a b)
  intro c _
  split
  · simp [WP.spec_ok]
  · exact crosses_total b a

theorem rect_of_total (s : scene.Scene) (i : Usize) : route.rect_of s i ⦃ _ => True ⦄ := by
  unfold route.rect_of
  simp only [slice_get_eq, Std.bind_ok]
  split <;> simp [WP.spec_ok]

/-- A turn on each segment `j` of the second edge pushes one pair or none. -/
theorem crossings_at_loop_spec (s : scene.Scene) (ink : geom.Rect) (pair : Usize × Usize)
    (out : alloc.vec.Vec (Usize × Usize)) («end» j : Usize)
    (room : out.val.length + («end».val - j.val) ≤ Usize.max) :
    route.crossings_at_loop s ink pair out «end» j
      ⦃ r => r.val.length ≤ out.val.length + («end».val - j.val) ⦄ := by
  unfold route.crossings_at_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) => «end».val - p.2.val)
    (inv := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) =>
      p.1.val.length + («end».val - p.2.val) ≤ out.val.length + («end».val - j.val))
  · rintro ⟨o, k⟩ h
    dsimp only at h ⊢
    unfold route.crossings_at_loop.body
    split
    swap
    · simp only [WP.spec_ok]; omega
    have lt : k.val < «end».val := by scalar_tac
    apply WP.spec_bind (rect_of_total s k)
    intro found _
    apply WP.spec_bind (Pₘ := fun o' => o'.val.length ≤ o.val.length + 1)
    · cases found with
      | none => simp [WP.spec_ok]
      | some other =>
        simp only
        apply WP.spec_bind (cross_total ink other)
        intro c _
        split
        · apply WP.spec_mono (alloc.vec.Vec.push_spec o pair (by omega))
          intro o' ho
          simp [ho]
        · simp [WP.spec_ok]
    · intro o' ho
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      omega
  · simp

theorem crossings_between_loop_spec (canvas : geom.Rect) (clearance : I32)
    (items : alloc.vec.Vec scene.Item) (edges : alloc.vec.Vec scene.Edge)
    (allows : alloc.vec.Vec scene.Allow) (strokes : alloc.vec.Vec scene.Stroke)
    (groups : alloc.vec.Vec scene.StrokeGroup) (e f : Usize)
    (out : alloc.vec.Vec (Usize × Usize)) (second : scene.Edge) («end» i : Usize)
    (room : out.val.length + («end».val - i.val) * second.count.val ≤ Usize.max) :
    route.crossings_between_loop canvas clearance items edges allows strokes groups e f out second
      «end» i ⦃ r => r.val.length ≤ out.val.length + («end».val - i.val) * second.count.val ⦄ := by
  unfold route.crossings_between_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) => «end».val - p.2.val)
    (inv := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) =>
      p.1.val.length + («end».val - p.2.val) * second.count.val
        ≤ out.val.length + («end».val - i.val) * second.count.val)
  · rintro ⟨o, k⟩ h
    dsimp only at h ⊢
    unfold route.crossings_between_loop.body
    split
    swap
    · simp only [WP.spec_ok]; omega
    have lt : k.val < «end».val := by scalar_tac
    have split_off : («end».val - k.val) * second.count.val
        = («end».val - (k.val + 1)) * second.count.val + second.count.val := by
      rw [← Nat.succ_mul]; congr 1; omega
    apply WP.spec_bind (rect_of_total _ k)
    intro found _
    apply WP.spec_bind (Pₘ := fun o' => o'.val.length ≤ o.val.length + second.count.val)
    · cases found with
      | none => simp [WP.spec_ok]
      | some ink =>
        simp only
        unfold route.crossings_at
        apply WP.spec_bind (sat_add_spec second.first second.count)
        intro far hf
        have : far.val - second.first.val ≤ second.count.val := by omega
        apply WP.spec_mono (crossings_at_loop_spec _ _ _ _ _ _ (by omega))
        intro r hr
        omega
    · intro o' ho
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      rw [this]
      omega
  · simp

theorem crossings_of_loop_spec (s : scene.Scene) (e : Usize) (first : scene.Edge)
    (he : s.edges.val[e.val]? = some first) (out : alloc.vec.Vec (Usize × Usize)) (f : Usize)
    (room : out.val.length + first.count.val *
      (segmentsBelow s s.edges.val.length - segmentsBelow s f.val) ≤ Usize.max) :
    route.crossings_of_loop s e out f ⦃ r => r.val.length ≤ out.val.length + first.count.val *
      (segmentsBelow s s.edges.val.length - segmentsBelow s f.val) ⦄ := by
  unfold route.crossings_of_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) => s.edges.val.length - p.2.val)
    (inv := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) =>
      p.1.val.length + first.count.val *
          (segmentsBelow s s.edges.val.length - segmentsBelow s p.2.val)
        ≤ out.val.length + first.count.val *
          (segmentsBelow s s.edges.val.length - segmentsBelow s f.val))
  · rintro ⟨o, k⟩ h
    dsimp only at h ⊢
    unfold route.crossings_of_loop.body
    dsimp only
    split
    swap
    · simp only [WP.spec_ok]; omega
    have lt : k.val < s.edges.val.length := by
      have : k.val < (alloc.vec.Vec.len s.edges).val := by scalar_tac
      simpa using this
    have hk : s.edges.val[k.val]? = some s.edges.val[k.val] := List.getElem?_eq_getElem lt
    set second := s.edges.val[k.val] with hsecond
    have count : segmentsOf s k.val = second.count.val := by simp [segmentsOf, hk]
    have next := segmentsBelow_succ s k.val
    have le := segmentsBelow_mono s (show k.val + 1 ≤ s.edges.val.length by omega)
    have split_off : first.count.val *
          (segmentsBelow s s.edges.val.length - segmentsBelow s k.val)
        = first.count.val * (segmentsBelow s s.edges.val.length - segmentsBelow s (k.val + 1))
          + first.count.val * second.count.val := by
      rw [← Nat.mul_add]; congr 1; omega
    apply WP.spec_bind
      (Pₘ := fun o' => o'.val.length ≤ o.val.length + first.count.val * second.count.val)
    · unfold route.crossings_between
      simp only [slice_get_eq, vec_deref_val, he, hk, Std.bind_ok]
      apply WP.spec_bind (sat_add_spec first.first first.count)
      intro far hf
      have : (far.val - first.first.val) * second.count.val
          ≤ first.count.val * second.count.val := Nat.mul_le_mul_right _ (by omega)
      apply WP.spec_mono
        (crossings_between_loop_spec _ _ _ _ _ _ _ _ _ _ _ _ _ (by omega))
      intro r hr
      omega
    · intro o' ho
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      rw [this]
      omega
  · simp

theorem crossings_loop_spec (s : scene.Scene) (w : WellFormed s) :
    route.crossings_loop s (alloc.vec.Vec.new (Usize × Usize)) 0#usize ⦃ _ => True ⦄ := by
  have all : segmentsBelow s s.edges.val.length ≤ 4096 :=
    le_trans (segments_le_items s w) w.itemCount
  set S := segmentsBelow s s.edges.val.length with hS
  have fits : S * S ≤ Usize.max := by
    have : S * S ≤ 4096 * 4096 := Nat.mul_le_mul all all
    scalar_tac
  unfold route.crossings_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) => s.edges.val.length - p.2.val)
    (inv := fun (p : alloc.vec.Vec (Usize × Usize) × Usize) =>
      p.2.val ≤ s.edges.val.length ∧ p.1.val.length ≤ segmentsBelow s p.2.val * S)
  · rintro ⟨o, k⟩ ⟨hk, h⟩
    dsimp only at hk h ⊢
    unfold route.crossings_loop.body
    dsimp only
    split
    swap
    · simp [WP.spec_ok]
    have lt : k.val < s.edges.val.length := by
      have : k.val < (alloc.vec.Vec.len s.edges).val := by scalar_tac
      simpa using this
    have he : s.edges.val[k.val]? = some s.edges.val[k.val] := List.getElem?_eq_getElem lt
    set first := s.edges.val[k.val] with hfirst
    have count : segmentsOf s k.val = first.count.val := by simp [segmentsOf, he]
    have next := segmentsBelow_succ s k.val
    have le : segmentsBelow s (k.val + 1) ≤ S := segmentsBelow_mono s (by omega)
    unfold route.crossings_of
    apply WP.spec_bind (Pₘ := fun o' => o'.val.length ≤ segmentsBelow s (k.val + 1) * S)
    · apply WP.spec_bind (sat_add_spec k 1#usize)
      intro f hf
      have : f.val = k.val + 1 := by scalar_tac
      have grows : o.val.length + first.count.val * (S - segmentsBelow s f.val)
          ≤ segmentsBelow s (k.val + 1) * S := by
        rw [next, count, Nat.add_mul]
        exact Nat.add_le_add h (Nat.mul_le_mul_left _ (Nat.sub_le _ _))
      have top : segmentsBelow s (k.val + 1) * S ≤ S * S := Nat.mul_le_mul_right _ le
      apply WP.spec_mono (crossings_of_loop_spec s k first he o f (by rw [← hS]; omega))
      intro r hr
      rw [← hS] at hr
      omega
    · intro o' ho
      apply WP.spec_bind (sat_add_spec k 1#usize)
      intro k' hk'
      have : k'.val = k.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      rw [this]
      exact ⟨⟨by omega, ho⟩, by omega⟩
  · simp

/-- `crossings` returns on every scene that `admit` gave. -/
theorem crossings_total (s : scene.Scene) (a : scene.Admitted) (h : scene.admit s = ok (.Ok a)) :
    ∃ v, route.crossings a = ok v := by
  obtain ⟨hs, w⟩ := admitted s a h
  unfold route.crossings scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  obtain ⟨v, hv, _⟩ := returns (crossings_loop_spec a.scene (hs ▸ w))
  exact ⟨v, hv⟩

end Tympan.Kernel
