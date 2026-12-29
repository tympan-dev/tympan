import Proofs.Curve

/-!
# Certified generic shape envelopes and box-anchored captions (`tympan_kernel::shape`)

Total, exact, and rational-soundness theorems for every public function in
`crates/tympan-kernel/src/shape.rs`:

- `rect_in_halfplane` (convexity equivalence over `ℚ` for all points of an ordered rectangle)
- `rect_in_part` (bounds + all half-planes of a `ConvexPart`)
- `slot_in_shape` (union of `ConvexPart`s + strict interior clearance against all boundary curves)
- `point_on_port` (exact bounding-box + integer collinearity on a `PortSpan`)
- `outward_dot`, `port_departure_ok` (Bernstein outward half-space departure for `t ∈ (0, 1]`)
- `check_anchored_caption` (exact classification of `Ok` / `OverlapsAnchor` / `Detached` /
  `TooCloseForeign`)
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## Admissibility and pure geometric predicates -/

/-- A half-plane normal lies within `HALFPLANE_NORM_LIMIT = 2^16`. -/
def HalfPlaneAdmissible (hp : shape.HalfPlane) : Prop :=
  -65536 ≤ hp.nx.val ∧ hp.nx.val ≤ 65536 ∧ -65536 ≤ hp.ny.val ∧ hp.ny.val ≤ 65536

/-- A port span has endpoints within `COORD_LIMIT` and outward normal within `HALFPLANE_NORM_LIMIT`. -/
def PortAdmissible (port : shape.PortSpan) : Prop :=
  PointInRange port.a ∧ PointInRange port.b ∧
  -65536 ≤ port.nx.val ∧ port.nx.val ≤ 65536 ∧ -65536 ≤ port.ny.val ∧ port.ny.val ≤ 65536

/-- Every rational point in the closed rectangle `[r.x0, r.x1] × [r.y0, r.y1]` satisfies
`hp.nx * x + hp.ny * y ≤ hp.c`. -/
def RectInHalfPlaneQ (r : geom.Rect) (hp : shape.HalfPlane) : Prop :=
  ∀ x y : ℚ, (r.x0.val : ℚ) ≤ x → x ≤ r.x1.val → (r.y0.val : ℚ) ≤ y → y ≤ r.y1.val →
    (hp.nx.val : ℚ) * x + (hp.ny.val : ℚ) * y ≤ (hp.c.val : ℚ)

/-- Rectangle `r` lies inside `part.bounds` and satisfies every half-plane of `part`. -/
def RectInPartQ (r : geom.Rect) (part : shape.ConvexPart) (planes : List shape.HalfPlane) : Prop :=
  Within part.bounds r ∧
  part.first_plane.val + part.plane_count.val ≤ planes.length ∧
  ∀ (k : Nat) (hp : shape.HalfPlane),
    part.first_plane.val ≤ k → k < part.first_plane.val + part.plane_count.val →
    planes[k]? = some hp → RectInHalfPlaneQ r hp

/-- `(x, y)` lies strictly inside the open interior of rectangle `r`. -/
def OpenMemQ (r : geom.Rect) (x y : ℚ) : Prop :=
  (r.x0.val : ℚ) < x ∧ x < r.x1.val ∧ (r.y0.val : ℚ) < y ∧ y < r.y1.val

/-- Integer point `p` lies in the bounding box of `port.a..port.b` and is collinear with it. -/
def OnPort (p : geom.Point) (port : shape.PortSpan) : Prop :=
  min port.a.x.val port.b.x.val ≤ p.x.val ∧ p.x.val ≤ max port.a.x.val port.b.x.val ∧
  min port.a.y.val port.b.y.val ≤ p.y.val ∧ p.y.val ≤ max port.a.y.val port.b.y.val ∧
  (port.b.x.val - port.a.x.val) * (p.y.val - port.a.y.val) =
    (port.b.y.val - port.a.y.val) * (p.x.val - port.a.x.val)

/-- Exact specification of a valid box-anchored exterior caption. -/
def CaptionOk (label anchor : geom.Rect) (max_gap : Int) (foreign : List geom.Rect) : Prop :=
  ¬Meet label anchor ∧
  max (anchor.x0.val - label.x1.val) (label.x0.val - anchor.x1.val) ≤ max_gap ∧
  max (anchor.y0.val - label.y1.val) (label.y0.val - anchor.y1.val) ≤ max_gap ∧
  ∀ (k : Nat) (other : geom.Rect), foreign[k]? = some other →
    inkGap ≤ max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) ∨
    inkGap ≤ max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val)

/-! ## `rect_in_halfplane` -/

theorem point_in_halfplane_total (x y : I32) (hp : shape.HalfPlane) :
    shape.point_in_halfplane x y hp ⦃ _ => True ⦄ := by
  unfold shape.point_in_halfplane
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  simp [WP.spec_ok]

theorem point_in_halfplane_spec (x y : I32) (hp : shape.HalfPlane)
    (hx : Admissible x.val) (hy : Admissible y.val) (hhp : HalfPlaneAdmissible hp) :
    shape.point_in_halfplane x y hp ⦃ b =>
      b = true ↔ hp.nx.val * x.val + hp.ny.val * y.val ≤ hp.c.val ⦄ := by
  unfold Admissible limit at hx hy
  unfold HalfPlaneAdmissible at hhp
  unfold shape.point_in_halfplane
  simp only [lift, Std.bind_ok]
  have bx := mul_bound (a := hp.nx.val) (b := x.val) (m := 65536) (n := 134217728)
    hhp.1 hhp.2.1 hx.1 hx.2
  have by' := mul_bound (a := hp.ny.val) (b := y.val) (m := 65536) (n := 134217728)
    hhp.2.2.1 hhp.2.2.2 hy.1 hy.2
  apply WP.spec_bind (times_spec _ _
    (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega))
  intro p1 hp1
  simp only [i64_of_i32] at hp1
  apply WP.spec_bind (times_spec _ _
    (by simp only [i64_of_i32]; omega) (by simp only [i64_of_i32]; omega))
  intro p2 hp2
  simp only [i64_of_i32] at hp2
  have hadd : (core.num.I64.saturating_add p1 p2).val = hp.nx.val * x.val + hp.ny.val * y.val := by
    rw [i64_sat_add] <;> omega
  simp only [WP.spec_ok, decide_eq_true_eq, IScalar.le_equiv, hadd]

/-- `rect_in_halfplane` returns on every rectangle and half-plane. -/
theorem rect_in_halfplane_total (r : geom.Rect) (hp : shape.HalfPlane) :
    shape.rect_in_halfplane r hp ⦃ _ => True ⦄ := by
  unfold shape.rect_in_halfplane
  apply WP.spec_bind (point_in_halfplane_total _ _ _); intro _ _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (point_in_halfplane_total _ _ _); intro _ _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (point_in_halfplane_total _ _ _); intro _ _
  split
  · exact point_in_halfplane_total _ _ _
  · simp [WP.spec_ok]

/-- Exact equivalence of `rect_in_halfplane` with universal rational half-plane containment on
admitted ordered rectangles and admitted normals. -/
theorem rect_in_halfplane_iff (r : geom.Rect) (hp : shape.HalfPlane)
    (hr : InRange r) (hord : Ordered r) (hhp : HalfPlaneAdmissible hp) :
    shape.rect_in_halfplane r hp ⦃ b => b = true ↔ RectInHalfPlaneQ r hp ⦄ := by
  have qordx : (r.x0.val : ℚ) ≤ r.x1.val := by exact_mod_cast hord.1
  have qordy : (r.y0.val : ℚ) ≤ r.y1.val := by exact_mod_cast hord.2
  have hconv : RectInHalfPlaneQ r hp ↔
      (hp.nx.val * r.x0.val + hp.ny.val * r.y0.val ≤ hp.c.val ∧
       hp.nx.val * r.x1.val + hp.ny.val * r.y0.val ≤ hp.c.val ∧
       hp.nx.val * r.x1.val + hp.ny.val * r.y1.val ≤ hp.c.val ∧
       hp.nx.val * r.x0.val + hp.ny.val * r.y1.val ≤ hp.c.val) := by
    unfold RectInHalfPlaneQ
    rw [CurveGeom.rect_in_halfplane_convex _ _ _ _ _ _ _ qordx qordy]
    norm_cast
  unfold shape.rect_in_halfplane
  apply WP.spec_bind (point_in_halfplane_spec r.x0 r.y0 hp hr.1 hr.2.1 hhp); intro b0 hb0
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, hconv]
    exact fun h => absurd (hb0.mpr h.1) (by assumption)
  apply WP.spec_bind (point_in_halfplane_spec r.x1 r.y0 hp hr.2.2.1 hr.2.1 hhp); intro b1 hb1
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, hconv]
    exact fun h => absurd (hb1.mpr h.2.1) (by assumption)
  apply WP.spec_bind (point_in_halfplane_spec r.x1 r.y1 hp hr.2.2.1 hr.2.2.2 hhp); intro b2 hb2
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, hconv]
    exact fun h => absurd (hb2.mpr h.2.2.1) (by assumption)
  apply WP.spec_mono (point_in_halfplane_spec r.x0 r.y1 hp hr.1 hr.2.2.2 hhp)
  intro b3 hb3
  rw [hb3, hconv]
  have c0 := hb0.mp (by assumption)
  have c1 := hb1.mp (by assumption)
  have c2 := hb2.mp (by assumption)
  constructor
  · intro c3; exact ⟨c0, c1, c2, c3⟩
  · rintro ⟨_, _, _, c3⟩; exact c3

/-! ## `rect_in_part` -/

theorem rect_in_part_loop_total (r : geom.Rect) (planes : Slice shape.HalfPlane)
    («end» : Usize) (all_ok : Bool) (k : Usize) :
    shape.rect_in_part_loop r planes «end» all_ok k ⦃ _ => True ⦄ := by
  unfold shape.rect_in_part_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (_ : Bool × Usize) => True)
  · rintro ⟨ok_b, idx⟩ _
    unfold shape.rect_in_part_loop.body
    dsimp only
    split
    swap
    · simp [WP.spec_ok]
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun _ => True)
    · cases planes.val[idx.val]? with
      | none => simp [WP.spec_ok]
      | some hp =>
        apply WP.spec_bind (rect_in_halfplane_total r hp); intro _ _
        split <;> simp [WP.spec_ok]
    · intro _ _
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      exact ⟨trivial, by omega⟩
  · trivial

/-- `rect_in_part` returns on every rectangle, convex part, and half-plane slice. -/
theorem rect_in_part_total (r : geom.Rect) (part : shape.ConvexPart)
    (planes : Slice shape.HalfPlane) :
    shape.rect_in_part r part planes ⦃ _ => True ⦄ := by
  unfold shape.rect_in_part
  apply WP.spec_bind (contains_spec part.bounds r); intro b _
  split
  swap
  · simp [WP.spec_ok]
  simp only [lift, Std.bind_ok]
  split
  · simp [WP.spec_ok]
  · exact rect_in_part_loop_total r planes _ true part.first_plane

theorem rect_in_part_loop_sound (r : geom.Rect) (planes : Slice shape.HalfPlane)
    («end» start : Usize) (hr : InRange r) (hord : Ordered r)
    (hle : start.val ≤ «end».val)
    (hplanes : ∀ k hp, start.val ≤ k → k < «end».val → planes.val[k]? = some hp →
      HalfPlaneAdmissible hp) :
    shape.rect_in_part_loop r planes «end» true start ⦃ res =>
      res = true → ∀ k hp, start.val ≤ k → k < «end».val → planes.val[k]? = some hp →
        RectInHalfPlaneQ r hp ⦄ := by
  unfold shape.rect_in_part_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (p : Bool × Usize) =>
      start.val ≤ p.2.val ∧ p.2.val ≤ «end».val ∧
      (p.1 = true → ∀ k hp, start.val ≤ k → k < p.2.val → planes.val[k]? = some hp →
        RectInHalfPlaneQ r hp))
  · rintro ⟨ok_b, idx⟩ ⟨hge, hidx, hinv⟩
    have hsnd : (ok_b, idx).2 = idx := rfl
    rw [hsnd] at hge hidx hinv
    unfold shape.rect_in_part_loop.body
    dsimp only
    split
    swap
    · have heq : idx.val = «end».val := by scalar_tac
      simp only [WP.spec_ok]
      rw [← heq]; exact hinv
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun ok1 =>
      ok1 = true → ok_b = true ∧ ∀ hp, planes.val[idx.val]? = some hp → RectInHalfPlaneQ r hp)
    · cases hget : planes.val[idx.val]? with
      | none =>
        simp only [WP.spec_ok]
        intro h1; exact ⟨h1, fun hp h => by cases h⟩
      | some hp =>
        have hadm := hplanes idx.val hp hge hlt hget
        apply WP.spec_bind (rect_in_halfplane_iff r hp hr hord hadm); intro b hb
        split
        · simp only [WP.spec_ok]
          intro h1
          exact ⟨h1, fun hp' h' => by cases h'; exact hb.mp (by assumption)⟩
        · simp [WP.spec_ok]
    · intro ok1 hok1
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, by omega, fun h1 k hp hk0 hk1' hgetk => ?_⟩, by omega⟩
      obtain ⟨hokb, hcur⟩ := hok1 h1
      by_cases heq : k = idx.val
      · subst heq; exact hcur hp hgetk
      · exact hinv hokb k hp hk0 (by omega) hgetk
  · dsimp only [Prod.fst, Prod.snd]
    exact ⟨le_rfl, hle, fun _ _ _ h1 h2 => by omega⟩

/-- Soundness of `rect_in_part`: returning `true` implies `r ⊆ part.bounds` and `r` satisfies
every half-plane of `part`. -/
theorem rect_in_part_sound (r : geom.Rect) (part : shape.ConvexPart)
    (planes : Slice shape.HalfPlane)
    (hr : InRange r) (hord : Ordered r)
    (hplanes_len : planes.val.length < Usize.max)
    (hplanes_adm : ∀ (k : Nat) hp, planes.val[k]? = some hp → HalfPlaneAdmissible hp) :
    shape.rect_in_part r part planes ⦃ b =>
      b = true → RectInPartQ r part planes.val ⦄ := by
  unfold shape.rect_in_part
  apply WP.spec_bind (contains_spec part.bounds r); intro bc hbc
  split
  swap
  · simp [WP.spec_ok]
  have hwithin : Within part.bounds r := hbc.mp (by assumption)
  simp only [lift, Std.bind_ok]
  set «end» := core.num.Usize.saturating_add part.first_plane part.plane_count with hend
  have hend_val : «end».val = min Usize.max (part.first_plane.val + part.plane_count.val) := by
    rw [hend, sat_add_val]
  split
  · simp [WP.spec_ok]
  have hend_le : «end».val ≤ planes.val.length := by scalar_tac
  have hsum : part.first_plane.val + part.plane_count.val = «end».val := by omega
  apply WP.spec_mono (rect_in_part_loop_sound r planes «end» part.first_plane hr hord (by omega)
    (fun k hp _ _ h => hplanes_adm k hp h))
  intro res hres htrue
  refine ⟨hwithin, by omega, fun k hp hk0 hk1 hget => hres htrue k hp hk0 (by omega) hget⟩

/-! ## `slot_in_shape` -/

theorem slot_in_some_part_loop_total (slot : geom.Rect) (parts : Slice shape.ConvexPart)
    (planes : Slice shape.HalfPlane) («end» : Usize) (found : Bool) (k : Usize) :
    shape.slot_in_some_part_loop slot parts planes «end» found k ⦃ _ => True ⦄ := by
  unfold shape.slot_in_some_part_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (_ : Bool × Usize) => True)
  · rintro ⟨f, idx⟩ _
    unfold shape.slot_in_some_part_loop.body
    dsimp only
    split
    swap
    · simp [WP.spec_ok]
    split
    · simp [WP.spec_ok]
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun _ => True)
    · cases parts.val[idx.val]? with
      | none => simp [WP.spec_ok]
      | some part =>
        apply WP.spec_bind (rect_in_part_total slot part planes); intro _ _
        split <;> simp [WP.spec_ok]
    · intro _ _
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      exact ⟨trivial, by omega⟩
  · trivial

theorem slot_in_some_part_total (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (parts : Slice shape.ConvexPart) (planes : Slice shape.HalfPlane) :
    shape.slot_in_some_part slot env parts planes ⦃ _ => True ⦄ := by
  unfold shape.slot_in_some_part
  simp only [lift, Std.bind_ok]
  split
  · simp [WP.spec_ok]
  · exact slot_in_some_part_loop_total slot parts planes _ false env.first_part

theorem slot_clears_boundaries_loop_total (slot : geom.Rect) (boundaries : Slice curve.CurvePiece)
    («end» : Usize) (clear : Bool) (k : Usize) :
    shape.slot_clears_boundaries_loop slot boundaries «end» clear k ⦃ _ => True ⦄ := by
  unfold shape.slot_clears_boundaries_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (_ : Bool × Usize) => True)
  · rintro ⟨cl, idx⟩ _
    unfold shape.slot_clears_boundaries_loop.body
    dsimp only
    split
    swap
    · simp [WP.spec_ok]
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun _ => True)
    · cases boundaries.val[idx.val]? with
      | none => simp [WP.spec_ok]
      | some piece =>
        apply WP.spec_bind (curve_meets_rect_gap_total piece slot 0#i32); intro _ _
        split <;> simp [WP.spec_ok]
    · intro _ _
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      exact ⟨trivial, by omega⟩
  · trivial

theorem slot_clears_boundaries_total (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (boundaries : Slice curve.CurvePiece) :
    shape.slot_clears_boundaries slot env boundaries ⦃ _ => True ⦄ := by
  unfold shape.slot_clears_boundaries
  simp only [lift, Std.bind_ok]
  split
  · simp [WP.spec_ok]
  · exact slot_clears_boundaries_loop_total slot boundaries _ true env.first_boundary

/-- `slot_in_shape` returns on every slot, envelope, and slice inputs. -/
theorem slot_in_shape_total (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (parts : Slice shape.ConvexPart) (planes : Slice shape.HalfPlane)
    (boundaries : Slice curve.CurvePiece) :
    shape.slot_in_shape slot env parts planes boundaries ⦃ _ => True ⦄ := by
  unfold shape.slot_in_shape
  split
  · apply WP.spec_bind (slot_in_some_part_total slot env parts planes); intro b _
    split
    · exact slot_clears_boundaries_total slot env boundaries
    · simp [WP.spec_ok]
  · exact slot_clears_boundaries_total slot env boundaries

theorem slot_in_some_part_sound (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (parts : Slice shape.ConvexPart) (planes : Slice shape.HalfPlane)
    (hslot : InRange slot) (hord : Ordered slot)
    (hparts_len : parts.val.length < Usize.max)
    (hplanes_len : planes.val.length < Usize.max)
    (hplanes_adm : ∀ (k : Nat) hp, planes.val[k]? = some hp → HalfPlaneAdmissible hp) :
    shape.slot_in_some_part slot env parts planes ⦃ res =>
      res = true →
        env.first_part.val + env.part_count.val ≤ parts.val.length ∧
        ∃ k part, env.first_part.val ≤ k ∧ k < env.first_part.val + env.part_count.val ∧
          parts.val[k]? = some part ∧ RectInPartQ slot part planes.val ⦄ := by
  unfold shape.slot_in_some_part
  simp only [lift, Std.bind_ok]
  set «end» := core.num.Usize.saturating_add env.first_part env.part_count with hend
  have hend_val : «end».val = min Usize.max (env.first_part.val + env.part_count.val) := by
    rw [hend, sat_add_val]
  split
  · simp [WP.spec_ok]
  have hend_le : «end».val ≤ parts.val.length := by scalar_tac
  have hsum : env.first_part.val + env.part_count.val = «end».val := by omega
  clear hend_val
  unfold shape.slot_in_some_part_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (p : Bool × Usize) =>
      env.first_part.val ≤ p.2.val ∧ p.2.val ≤ «end».val ∧
      (p.1 = true → ∃ k part, env.first_part.val ≤ k ∧ k < p.2.val ∧
        parts.val[k]? = some part ∧ RectInPartQ slot part planes.val))
  · rintro ⟨f, idx⟩ ⟨hge, hidx, hinv⟩
    have hsnd : (f, idx).2 = idx := rfl
    rw [hsnd] at hge hidx hinv
    unfold shape.slot_in_some_part_loop.body
    dsimp only
    split
    swap
    · simp only [WP.spec_ok]
      intro hf
      obtain ⟨k, part, hk0, hk1, hget, hrp⟩ := hinv hf
      exact ⟨by omega, k, part, hk0, by omega, hget, hrp⟩
    split
    · simp only [WP.spec_ok]
      intro hf
      obtain ⟨k, part, hk0, hk1, hget, hrp⟩ := hinv hf
      exact ⟨by omega, k, part, hk0, by omega, hget, hrp⟩
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun f1 =>
      f1 = true → ∃ k part, env.first_part.val ≤ k ∧ k < idx.val + 1 ∧
        parts.val[k]? = some part ∧ RectInPartQ slot part planes.val)
    · cases hget : parts.val[idx.val]? with
      | none =>
        simp only [WP.spec_ok]
        intro hf; obtain ⟨k, part, hk0, hk1, hg, hrp⟩ := hinv hf
        exact ⟨k, part, hk0, by omega, hg, hrp⟩
      | some part =>
        apply WP.spec_bind (rect_in_part_sound slot part planes hslot hord hplanes_len hplanes_adm)
        intro b hb
        split
        · simp only [WP.spec_ok]
          intro _
          exact ⟨idx.val, part, hge, by omega, hget, hb (by assumption)⟩
        · simp only [WP.spec_ok]
          intro hf; obtain ⟨k, part', hk0, hk1, hg, hrp⟩ := hinv hf
          exact ⟨k, part', hk0, by omega, hg, hrp⟩
    · intro f1 hf1
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, by omega, ?_⟩, by omega⟩
      rw [ek]; exact hf1
  · dsimp only [Prod.fst, Prod.snd]
    exact ⟨le_rfl, by omega, fun h => by cases h⟩

theorem slot_clears_boundaries_sound (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (boundaries : Slice curve.CurvePiece)
    (hslot : InRange slot)
    (hbounds_len : boundaries.val.length < Usize.max)
    (hbounds_adm : ∀ k piece, env.first_boundary.val ≤ k →
      k < env.first_boundary.val + env.boundary_count.val →
      boundaries.val[k]? = some piece → PieceAdmissible piece) :
    shape.slot_clears_boundaries slot env boundaries ⦃ res =>
      res = true →
        env.first_boundary.val + env.boundary_count.val ≤ boundaries.val.length ∧
        ∀ k piece, env.first_boundary.val ≤ k →
          k < env.first_boundary.val + env.boundary_count.val →
          boundaries.val[k]? = some piece →
          ∀ x y : ℚ, BezierSweeps piece x y → ¬OpenMemQ slot x y ⦄ := by
  unfold shape.slot_clears_boundaries
  simp only [lift, Std.bind_ok]
  set «end» := core.num.Usize.saturating_add env.first_boundary env.boundary_count with hend
  have hend_val : «end».val = min Usize.max (env.first_boundary.val + env.boundary_count.val) := by
    rw [hend, sat_add_val]
  split
  · simp [WP.spec_ok]
  have hend_le : «end».val ≤ boundaries.val.length := by scalar_tac
  have hsum : env.first_boundary.val + env.boundary_count.val = «end».val := by omega
  clear hend_val
  unfold shape.slot_clears_boundaries_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => «end».val - p.2.val)
    (inv := fun (p : Bool × Usize) =>
      env.first_boundary.val ≤ p.2.val ∧ p.2.val ≤ «end».val ∧
      (p.1 = true → ∀ k piece, env.first_boundary.val ≤ k → k < p.2.val →
        boundaries.val[k]? = some piece →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬OpenMemQ slot x y))
  · rintro ⟨cl, idx⟩ ⟨hge, hidx, hinv⟩
    have hsnd : (cl, idx).2 = idx := rfl
    rw [hsnd] at hge hidx hinv
    unfold shape.slot_clears_boundaries_loop.body
    dsimp only
    split
    swap
    · have heq : idx.val = «end».val := by scalar_tac
      simp only [WP.spec_ok]
      intro hcl
      refine ⟨by omega, fun k piece hk0 hk1 hget => hinv hcl k piece hk0 (by omega) hget⟩
    have hlt : idx.val < «end».val := by scalar_tac
    have hmax : «end».val ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun cl1 =>
      cl1 = true → cl = true ∧ ∀ piece, boundaries.val[idx.val]? = some piece →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬OpenMemQ slot x y)
    · cases hget : boundaries.val[idx.val]? with
      | none =>
        simp only [WP.spec_ok]
        intro h1; exact ⟨h1, fun piece h => by cases h⟩
      | some piece =>
        have hadm := hbounds_adm idx.val piece hge (by omega) hget
        have zero0 : (0#i32).val = 0 := by simp
        apply WP.spec_bind (curve_meets_rect_gap_sound piece slot 0#i32 hadm hslot
          (by omega) (by unfold limit; omega))
        intro b hb
        split
        · simp [WP.spec_ok]
        · simp only [WP.spec_ok]
          intro hcl
          refine ⟨hcl, fun piece' h' x y hsw hmem => ?_⟩
          cases h'
          have hbfalse : b = false := by cases b <;> simp_all
          have hx : slot.x0.val < slot.x1.val := by
            exact_mod_cast (show (slot.x0.val : ℚ) < slot.x1.val by linarith [hmem.1, hmem.2.1])
          have hy : slot.y0.val < slot.y1.val := by
            exact_mod_cast (show (slot.y0.val : ℚ) < slot.y1.val by
              linarith [hmem.2.2.1, hmem.2.2.2])
          have hnear : NearbyGap slot (0#i32).val x y := by
            unfold NearbyGap; rw [zero0]; simp only [Int.cast_zero, sub_zero, add_zero]
            exact hmem
          exact hb hbfalse hx hy x y hsw hnear
    · intro cl1 hcl1
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, by omega, fun h1 k piece hk0 hk1' hgetk => ?_⟩, by omega⟩
      obtain ⟨hcl, hcur⟩ := hcl1 h1
      by_cases heq : k = idx.val
      · subst heq; exact hcur piece hgetk
      · exact hinv hcl k piece hk0 (by omega) hgetk
  · dsimp only [Prod.fst, Prod.snd]
    exact ⟨le_rfl, by omega, fun _ _ _ h1 h2 => by omega⟩

/-- Soundness of `slot_in_shape`: returning `true` implies `slot` lies in some `ConvexPart`
(when `env.part_count > 0`) and no rational point of any boundary `CurvePiece`'s `BezierSweeps`
enters the open interior of `slot`. -/
theorem slot_in_shape_sound (slot : geom.Rect) (env : shape.ShapeEnvelope)
    (parts : Slice shape.ConvexPart) (planes : Slice shape.HalfPlane)
    (boundaries : Slice curve.CurvePiece)
    (hslot : InRange slot) (hord : Ordered slot)
    (hparts_len : parts.val.length < Usize.max)
    (hplanes_len : planes.val.length < Usize.max)
    (hbounds_len : boundaries.val.length < Usize.max)
    (hplanes_adm : ∀ (k : Nat) hp, planes.val[k]? = some hp → HalfPlaneAdmissible hp)
    (hbounds_adm : ∀ k piece, env.first_boundary.val ≤ k →
      k < env.first_boundary.val + env.boundary_count.val →
      boundaries.val[k]? = some piece → PieceAdmissible piece) :
    shape.slot_in_shape slot env parts planes boundaries ⦃ b =>
      b = true →
        (0 < env.part_count.val →
          env.first_part.val + env.part_count.val ≤ parts.val.length ∧
          ∃ k part, env.first_part.val ≤ k ∧ k < env.first_part.val + env.part_count.val ∧
            parts.val[k]? = some part ∧ RectInPartQ slot part planes.val) ∧
        (env.first_boundary.val + env.boundary_count.val ≤ boundaries.val.length ∧
          ∀ k piece, env.first_boundary.val ≤ k →
            k < env.first_boundary.val + env.boundary_count.val →
            boundaries.val[k]? = some piece →
            ∀ x y : ℚ, BezierSweeps piece x y → ¬OpenMemQ slot x y) ⦄ := by
  unfold shape.slot_in_shape
  split
  · apply WP.spec_bind (slot_in_some_part_sound slot env parts planes hslot hord hparts_len
      hplanes_len hplanes_adm)
    intro bpart hbpart
    split
    · apply WP.spec_mono (slot_clears_boundaries_sound slot env boundaries hslot hbounds_len
        hbounds_adm)
      intro bcl hbcl htrue
      exact ⟨fun _ => hbpart (by assumption), hbcl htrue⟩
    · simp [WP.spec_ok]
  · have hzero : env.part_count.val = 0 := by scalar_tac
    apply WP.spec_mono (slot_clears_boundaries_sound slot env boundaries hslot hbounds_len
      hbounds_adm)
    intro bcl hbcl htrue
    exact ⟨fun hpos => by omega, hbcl htrue⟩

/-! ## `point_on_port`, `outward_dot`, and `port_departure_ok` -/

theorem shape_lesser_spec (a b : I32) :
    shape.lesser a b ⦃ r => r.val = min a.val b.val ⦄ := by
  unfold shape.lesser
  split <;> simp only [WP.spec_ok] <;> scalar_tac

theorem shape_greater_spec (a b : I32) :
    shape.greater a b ⦃ r => r.val = max a.val b.val ⦄ := by
  unfold shape.greater
  split <;> simp only [WP.spec_ok] <;> scalar_tac

/-- `point_on_port` returns on every point and port span. -/
theorem point_on_port_total (p : geom.Point) (port : shape.PortSpan) :
    shape.point_on_port p port ⦃ _ => True ⦄ := by
  unfold shape.point_on_port
  apply WP.spec_bind (shape_lesser_spec _ _); intro _ _
  apply WP.spec_bind (shape_greater_spec _ _); intro _ _
  apply WP.spec_bind (shape_lesser_spec _ _); intro _ _
  apply WP.spec_bind (shape_greater_spec _ _); intro _ _
  repeat' split
  all_goals try simp [WP.spec_ok]
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  simp [WP.spec_ok]

/-- Exact specification of `point_on_port`: returns `true` iff `p` lies in the bounding box of
`port.a..port.b` and is collinear with `port.a..port.b`. -/
theorem point_on_port_spec (p : geom.Point) (port : shape.PortSpan)
    (hp : PointInRange p) (ha : PointInRange port.a) (hb : PointInRange port.b) :
    shape.point_on_port p port ⦃ b => b = true ↔ OnPort p port ⦄ := by
  unfold PointInRange InRange Admissible limit at hp ha hb
  dsimp only at hp ha hb
  unfold shape.point_on_port OnPort
  apply WP.spec_bind (shape_lesser_spec port.a.x port.b.x); intro lox hlox
  apply WP.spec_bind (shape_greater_spec port.a.x port.b.x); intro hix hhix
  apply WP.spec_bind (shape_lesser_spec port.a.y port.b.y); intro loy hloy
  apply WP.spec_bind (shape_greater_spec port.a.y port.b.y); intro hiy hhiy
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; scalar_tac
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; scalar_tac
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; scalar_tac
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro h; scalar_tac
  have bx0 : min port.a.x.val port.b.x.val ≤ p.x.val := by scalar_tac
  have bx1 : p.x.val ≤ max port.a.x.val port.b.x.val := by scalar_tac
  have by0 : min port.a.y.val port.b.y.val ≤ p.y.val := by scalar_tac
  have by1 : p.y.val ≤ max port.a.y.val port.b.y.val := by scalar_tac
  simp only [lift, Std.bind_ok]
  have habx : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from port.b.x)
      (core.convert.num.FromI64I32.from port.a.x)).val = port.b.x.val - port.a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have haby : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from port.b.y)
      (core.convert.num.FromI64I32.from port.a.y)).val = port.b.y.val - port.a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hapx : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from p.x)
      (core.convert.num.FromI64I32.from port.a.x)).val = p.x.val - port.a.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hapy : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from p.y)
      (core.convert.num.FromI64I32.from port.a.y)).val = p.y.val - port.a.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have m1 := mul_bound (a := port.b.x.val - port.a.x.val) (b := p.y.val - port.a.y.val)
    (m := 268435456) (n := 268435456) (by omega) (by omega) (by omega) (by omega)
  have m2 := mul_bound (a := port.b.y.val - port.a.y.val) (b := p.x.val - port.a.x.val)
    (m := 268435456) (n := 268435456) (by omega) (by omega) (by omega) (by omega)
  apply WP.spec_bind (times_spec _ _ (by rw [habx, hapy]; omega) (by rw [habx, hapy]; omega))
  intro c1 hc1
  apply WP.spec_bind (times_spec _ _ (by rw [haby, hapx]; omega) (by rw [haby, hapx]; omega))
  intro c2 hc2
  rw [habx, hapy] at hc1
  rw [haby, hapx] at hc2
  simp only [WP.spec_ok, decide_eq_true_eq]
  constructor
  · intro heq
    have : c1.val = c2.val := congrArg IScalar.val heq
    exact ⟨bx0, bx1, by0, by1, by omega⟩
  · rintro ⟨_, _, _, _, hcol⟩
    apply IScalar.eq_of_val_eq
    omega

theorem outward_dot_total (p0 q : geom.Point) (port : shape.PortSpan) :
    shape.outward_dot p0 q port ⦃ _ => True ⦄ := by
  unfold shape.outward_dot
  simp only [lift, Std.bind_ok]
  apply WP.spec_bind (times_total _ _); intro _ _
  apply WP.spec_bind (times_total _ _); intro _ _
  simp [WP.spec_ok]

theorem outward_dot_spec (p0 q : geom.Point) (port : shape.PortSpan)
    (hp0 : PointInRange p0) (hq : PointInRange q) (hport : PortAdmissible port) :
    shape.outward_dot p0 q port ⦃ d =>
      d.val = port.nx.val * (q.x.val - p0.x.val) + port.ny.val * (q.y.val - p0.y.val) ⦄ := by
  unfold PointInRange InRange Admissible limit at hp0 hq
  dsimp only at hp0 hq
  obtain ⟨_, _, hnx0, hnx1, hny0, hny1⟩ := hport
  unfold shape.outward_dot
  simp only [lift, Std.bind_ok]
  have hdx : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from q.x)
      (core.convert.num.FromI64I32.from p0.x)).val = q.x.val - p0.x.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have hdy : (core.num.I64.saturating_sub (core.convert.num.FromI64I32.from q.y)
      (core.convert.num.FromI64I32.from p0.y)).val = q.y.val - p0.y.val := by
    rw [i64_sat_sub] <;> simp only [i64_of_i32] <;> omega
  have m1 := mul_bound (a := port.nx.val) (b := q.x.val - p0.x.val)
    (m := 65536) (n := 268435456) hnx0 hnx1 (by omega) (by omega)
  have m2 := mul_bound (a := port.ny.val) (b := q.y.val - p0.y.val)
    (m := 65536) (n := 268435456) hny0 hny1 (by omega) (by omega)
  apply WP.spec_bind (times_spec _ _
    (by simp only [i64_of_i32, hdx]; omega) (by simp only [i64_of_i32, hdx]; omega))
  intro t1 ht1
  simp only [i64_of_i32, hdx] at ht1
  apply WP.spec_bind (times_spec _ _
    (by simp only [i64_of_i32, hdy]; omega) (by simp only [i64_of_i32, hdy]; omega))
  intro t2 ht2
  simp only [i64_of_i32, hdy] at ht2
  simp only [WP.spec_ok]
  rw [i64_sat_add] <;> omega

/-- `port_departure_ok` returns on every four control points and port span. -/
theorem port_departure_ok_total (p0 ctrl1 ctrl2 p3 : geom.Point) (port : shape.PortSpan) :
    shape.port_departure_ok p0 ctrl1 ctrl2 p3 port ⦃ _ => True ⦄ := by
  unfold shape.port_departure_ok
  apply WP.spec_bind (point_on_port_total p0 port); intro _ _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (outward_dot_total p0 ctrl1 port); intro _ _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (outward_dot_total p0 ctrl2 port); intro _ _
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (outward_dot_total p0 p3 port); intro _ _
  simp [WP.spec_ok]

/-- Soundness of `port_departure_ok`: returning `true` implies `p0` lies on `port` and for all
`0 < t ≤ 1`, the cubic Bézier `C(t)` stays strictly in the outward half-space
`n · (C(t) - p0) > 0`. -/
theorem port_departure_ok_sound (p0 ctrl1 ctrl2 p3 : geom.Point) (port : shape.PortSpan)
    (hp0 : PointInRange p0) (hc1 : PointInRange ctrl1)
    (hc2 : PointInRange ctrl2) (hp3 : PointInRange p3) (hport : PortAdmissible port) :
    shape.port_departure_ok p0 ctrl1 ctrl2 p3 port ⦃ b =>
      b = true →
        OnPort p0 port ∧
        ∀ t : ℚ, 0 < t → t ≤ 1 →
          (0 : ℚ) < (port.nx.val : ℚ) *
              (CurveGeom.cubicBez p0.x.val ctrl1.x.val ctrl2.x.val p3.x.val t - p0.x.val) +
            (port.ny.val : ℚ) *
              (CurveGeom.cubicBez p0.y.val ctrl1.y.val ctrl2.y.val p3.y.val t - p0.y.val) ⦄ := by
  unfold shape.port_departure_ok
  apply WP.spec_bind (point_on_port_spec p0 port hp0 hport.1 hport.2.1); intro bon hbon
  split
  swap
  · simp [WP.spec_ok]
  have hon : OnPort p0 port := hbon.mp (by assumption)
  apply WP.spec_bind (outward_dot_spec p0 ctrl1 port hp0 hc1 hport); intro d1 hd1
  split
  swap
  · simp [WP.spec_ok]
  have h1 : 0 ≤ port.nx.val * (ctrl1.x.val - p0.x.val) + port.ny.val * (ctrl1.y.val - p0.y.val) := by
    have : 0 ≤ d1.val := by scalar_tac
    omega
  apply WP.spec_bind (outward_dot_spec p0 ctrl2 port hp0 hc2 hport); intro d2 hd2
  split
  swap
  · simp [WP.spec_ok]
  have h2 : 0 ≤ port.nx.val * (ctrl2.x.val - p0.x.val) + port.ny.val * (ctrl2.y.val - p0.y.val) := by
    have : 0 ≤ d2.val := by scalar_tac
    omega
  apply WP.spec_bind (outward_dot_spec p0 p3 port hp0 hp3 hport); intro d3 hd3
  simp only [WP.spec_ok, decide_eq_true_eq]
  intro hd3_pos
  have h3 : 0 < port.nx.val * (p3.x.val - p0.x.val) + port.ny.val * (p3.y.val - p0.y.val) := by
    have : 0 < d3.val := by scalar_tac
    omega
  refine ⟨hon, fun t ht0 ht1 => ?_⟩
  apply CurveGeom.outward_halfplane_cubic
    p0.x.val p0.y.val ctrl1.x.val ctrl1.y.val ctrl2.x.val ctrl2.y.val p3.x.val p3.y.val
    port.nx.val port.ny.val t ht0 ht1
  · exact_mod_cast h1
  · exact_mod_cast h2
  · exact_mod_cast h3

/-! ## `check_anchored_caption` -/

theorem check_anchored_caption_loop_total (label : geom.Rect) (foreign : Slice geom.Rect)
    (clear : Bool) (k : Usize) :
    shape.check_anchored_caption_loop label foreign clear k ⦃ _ => True ⦄ := by
  unfold shape.check_anchored_caption_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => foreign.val.length - p.2.val)
    (inv := fun (_ : Bool × Usize) => True)
  · rintro ⟨cl, idx⟩ _
    unfold shape.check_anchored_caption_loop.body
    dsimp only
    split
    swap
    · simp [WP.spec_ok]
    split
    swap
    · simp [WP.spec_ok]
    have hlt : idx.val < foreign.val.length := by scalar_tac
    have hmax : foreign.val.length ≤ Usize.max := by scalar_tac
    simp only [slice_get_eq, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun _ => True)
    · cases foreign.val[idx.val]? with
      | none => simp [WP.spec_ok]
      | some other =>
        apply WP.spec_bind (gap_x_spec label other); intro _ _
        split
        · apply WP.spec_bind (gap_y_spec label other); intro _ _
          split <;> simp [WP.spec_ok]
        · simp [WP.spec_ok]
    · intro _ _
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      exact ⟨trivial, by omega⟩
  · trivial

/-- `check_anchored_caption` returns on every label, anchor, gap, and foreign box slice. -/
theorem check_anchored_caption_total (label anchor : geom.Rect) (max_gap : I32)
    (foreign : Slice geom.Rect) :
    shape.check_anchored_caption label anchor max_gap foreign ⦃ _ => True ⦄ := by
  unfold shape.check_anchored_caption
  apply WP.spec_bind (intersects_iff label anchor); intro _ _
  split
  · simp [WP.spec_ok]
  apply WP.spec_bind (gap_x_spec label anchor); intro _ _
  split
  · simp [WP.spec_ok]
  apply WP.spec_bind (gap_y_spec label anchor); intro _ _
  split
  · simp [WP.spec_ok]
  apply WP.spec_bind (check_anchored_caption_loop_total label foreign true 0#usize); intro _ _
  split <;> simp [WP.spec_ok]

theorem check_anchored_caption_loop_exact (label : geom.Rect) (foreign : Slice geom.Rect)
    (hl : InRange label)
    (hf : ∀ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other → InRange other) :
    shape.check_anchored_caption_loop label foreign true 0#usize ⦃ clear =>
      clear = true ↔
        ∀ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other →
          inkGap ≤ max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) ∨
          inkGap ≤ max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val) ⦄ := by
  have hgap : INK_GAP.val = 1024 := by simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]
  unfold shape.check_anchored_caption_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Bool × Usize) => foreign.val.length - p.2.val)
    (inv := fun (p : Bool × Usize) =>
      p.2.val ≤ foreign.val.length ∧
      (p.1 = true ↔ ∀ (k : Nat) (other : geom.Rect), k < p.2.val → foreign.val[k]? = some other →
        inkGap ≤ max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) ∨
        inkGap ≤ max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val)))
  · rintro ⟨cl, idx⟩ ⟨hidx, hinv⟩
    dsimp only at hidx hinv ⊢
    unfold shape.check_anchored_caption_loop.body
    dsimp only
    split
    swap
    · have heq : idx.val = foreign.val.length := by scalar_tac
      simp only [WP.spec_ok]
      rw [hinv]
      constructor
      · intro h k other hget
        have hk : k < foreign.val.length := (List.getElem?_eq_some_iff.mp hget).1
        exact h k other (by omega) hget
      · intro h k other _ hget
        exact h k other hget
    have hlt : idx.val < foreign.val.length := by scalar_tac
    have hmax : foreign.val.length ≤ Usize.max := by scalar_tac
    split
    swap
    · simp only [WP.spec_ok]
      have hcf : cl = false := by cases cl <;> simp_all
      rw [hcf]
      simp only [Bool.false_eq_true, false_iff]
      intro hall
      have := hinv.mpr (fun k other _ hget => hall k other hget)
      rw [hcf] at this; cases this
    have hclt : cl = true := by assumption
    have hget : foreign.val[idx.val]? = some foreign.val[idx.val] := List.getElem?_eq_getElem hlt
    set other := foreign.val[idx.val] with hother
    have hother_r : InRange other := hf idx.val other hget
    simp only [slice_get_eq, hget, Std.bind_ok]
    apply WP.spec_bind (Pₘ := fun cl1 =>
      cl1 = true ↔
        inkGap ≤ max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) ∨
        inkGap ≤ max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val))
    · apply WP.spec_bind (gap_x_exact label other hl hother_r); intro gx hgx
      split
      · have hxlt : gx.val < 1024 := by
          have : gx.val < INK_GAP.val := by scalar_tac
          omega
        apply WP.spec_bind (gap_y_exact label other hl hother_r); intro gy hgy
        split
        · have hylt : gy.val < 1024 := by
            have : gy.val < INK_GAP.val := by scalar_tac
            omega
          simp only [WP.spec_ok, Bool.false_eq_true, false_iff, inkGap]
          omega
        · have hyge : 1024 ≤ gy.val := by
            have : INK_GAP.val ≤ gy.val := by scalar_tac
            omega
          simp only [WP.spec_ok, hclt, true_iff, inkGap]
          omega
      · have hxge : 1024 ≤ gx.val := by
          have : INK_GAP.val ≤ gx.val := by scalar_tac
          omega
        simp only [WP.spec_ok, hclt, true_iff, inkGap]
        omega
    · intro cl1 hcl1
      apply WP.spec_bind (sat_add_spec idx 1#usize); intro k1 hk1
      have ek : k1.val = idx.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, ?_⟩, by omega⟩
      rw [hcl1, ek]
      constructor
      · intro hcur k other' hk hgetk
        by_cases heq : k = idx.val
        · subst heq
          cases hget.symm.trans hgetk
          exact hcur
        · exact hinv.mp hclt k other' (by omega) hgetk
      · intro hall
        exact hall idx.val other (by omega) hget
  · exact ⟨Nat.zero_le _, by simp⟩

/-- Exact classification theorem for `check_anchored_caption`: characterizes all four
`CaptionStatus` outcomes on admitted rectangles. -/
theorem check_anchored_caption_exact (label anchor : geom.Rect) (max_gap : I32)
    (foreign : Slice geom.Rect)
    (hl : InRange label) (ha : InRange anchor)
    (hf : ∀ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other → InRange other) :
    shape.check_anchored_caption label anchor max_gap foreign ⦃ st =>
      (st = .Ok ↔ CaptionOk label anchor max_gap.val foreign.val) ∧
      (st = .OverlapsAnchor ↔ Meet label anchor) ∧
      (st = .Detached ↔ ¬Meet label anchor ∧
        (max_gap.val < max (anchor.x0.val - label.x1.val) (label.x0.val - anchor.x1.val) ∨
         max_gap.val < max (anchor.y0.val - label.y1.val) (label.y0.val - anchor.y1.val))) ∧
      (st = .TooCloseForeign ↔ ¬Meet label anchor ∧
        max (anchor.x0.val - label.x1.val) (label.x0.val - anchor.x1.val) ≤ max_gap.val ∧
        max (anchor.y0.val - label.y1.val) (label.y0.val - anchor.y1.val) ≤ max_gap.val ∧
        ∃ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other ∧
          max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) < inkGap ∧
          max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val) < inkGap) ⦄ := by
  unfold shape.check_anchored_caption CaptionOk
  apply WP.spec_bind (intersects_iff label anchor); intro bi hbi
  split
  · have hmeet : Meet label anchor := hbi.mp (by assumption)
    rw [WP.spec_ok]
    exact ⟨⟨(fun h => by cases h), fun h => absurd hmeet h.1⟩,
      ⟨fun _ => hmeet, fun _ => rfl⟩,
      ⟨(fun h => by cases h), fun h => absurd hmeet h.1⟩,
      ⟨(fun h => by cases h), fun h => absurd hmeet h.1⟩⟩
  have hnmeet : ¬Meet label anchor := fun h => absurd (hbi.mpr h) (by assumption)
  apply WP.spec_bind (gap_x_exact label anchor hl ha); intro gx hgx
  split
  · have hxgt : max_gap.val < max (anchor.x0.val - label.x1.val) (label.x0.val - anchor.x1.val) := by
      have : max_gap.val < gx.val := by scalar_tac
      omega
    rw [WP.spec_ok]
    exact ⟨⟨(fun h => by cases h), fun h => by omega⟩,
      ⟨(fun h => by cases h), fun h => absurd h hnmeet⟩,
      ⟨fun _ => ⟨hnmeet, Or.inl hxgt⟩, fun _ => rfl⟩,
      ⟨(fun h => by cases h), fun h => by omega⟩⟩
  have hxle : max (anchor.x0.val - label.x1.val) (label.x0.val - anchor.x1.val) ≤ max_gap.val := by
    have : gx.val ≤ max_gap.val := by scalar_tac
    omega
  apply WP.spec_bind (gap_y_exact label anchor hl ha); intro gy hgy
  split
  · have hygt : max_gap.val < max (anchor.y0.val - label.y1.val) (label.y0.val - anchor.y1.val) := by
      have : max_gap.val < gy.val := by scalar_tac
      omega
    rw [WP.spec_ok]
    exact ⟨⟨(fun h => by cases h), fun h => by omega⟩,
      ⟨(fun h => by cases h), fun h => absurd h hnmeet⟩,
      ⟨fun _ => ⟨hnmeet, Or.inr hygt⟩, fun _ => rfl⟩,
      ⟨(fun h => by cases h), fun h => by omega⟩⟩
  have hyle : max (anchor.y0.val - label.y1.val) (label.y0.val - anchor.y1.val) ≤ max_gap.val := by
    have : gy.val ≤ max_gap.val := by scalar_tac
    omega
  apply WP.spec_bind (check_anchored_caption_loop_exact label foreign hl hf); intro clear hclear
  split
  · have hall := hclear.mp (by assumption)
    rw [WP.spec_ok]
    refine ⟨⟨fun _ => ⟨hnmeet, hxle, hyle, hall⟩, fun _ => rfl⟩,
      ⟨(fun h => by cases h), fun h => absurd h hnmeet⟩,
      ⟨(fun h => by cases h), fun h => by omega⟩,
      ⟨(fun h => by cases h), fun ⟨_, _, _, k, other, hget, hx, hy⟩ => ?_⟩⟩
    rcases hall k other hget with h | h <;> omega
  · have hnotall : ¬∀ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other →
        inkGap ≤ max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) ∨
        inkGap ≤ max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val) :=
      fun h => absurd (hclear.mpr h) (by assumption)
    have hex : ∃ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other ∧
        max (other.x0.val - label.x1.val) (label.x0.val - other.x1.val) < inkGap ∧
        max (other.y0.val - label.y1.val) (label.y0.val - other.y1.val) < inkGap := by
      classical
      by_contra hnone
      apply hnotall
      intro k other hget
      by_contra hbad
      push Not at hbad
      exact hnone ⟨k, other, hget, hbad.1, hbad.2⟩
    rw [WP.spec_ok]
    exact ⟨⟨(fun h => by cases h), fun h => absurd h.2.2.2 hnotall⟩,
      ⟨(fun h => by cases h), fun h => absurd h hnmeet⟩,
      ⟨(fun h => by cases h), fun h => by omega⟩,
      ⟨fun _ => ⟨hnmeet, hxle, hyle, hex⟩, fun _ => rfl⟩⟩

/-- Soundness corollary of `check_anchored_caption_exact`. -/
theorem check_anchored_caption_sound (label anchor : geom.Rect) (max_gap : I32)
    (foreign : Slice geom.Rect)
    (hl : InRange label) (ha : InRange anchor)
    (hf : ∀ (k : Nat) (other : geom.Rect), foreign.val[k]? = some other → InRange other) :
    shape.check_anchored_caption label anchor max_gap foreign ⦃ st =>
      st = .Ok → CaptionOk label anchor max_gap.val foreign.val ⦄ :=
  WP.spec_mono (check_anchored_caption_exact label anchor max_gap foreign hl ha hf)
    (fun _ h => h.1.mp)

end Tympan.Kernel
