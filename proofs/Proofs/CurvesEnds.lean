import Proofs.CurvesLines
import Proofs.Route

/-!
# Where lines end, and what a shaped box holds: what each predicate decides

The third part of `Curves.lean`: a route that ends at the rectangle of a shaped box where its
outline is not (G009), a curve that is not one chain from what it starts at to what it ends at
(G009), and a shaped box whose slot reaches its outline (G002).
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## The outline of a box -/

/-- The first entry of the table of outlines that is of item `i`. -/
def IsShapeOf (s : scene.Scene) (i : Nat) (outline : scene.Shape) : Prop :=
  ∃ k, s.curved.shapes.val[k]? = some outline ∧ outline.item.val = i ∧
    ∀ (n : Nat) (before : scene.Shape), n < k → s.curved.shapes.val[n]? = some before →
      before.item.val ≠ i

theorem shape_of_spec (s : scene.Scene) (i : Usize) :
    curves.ends.shape_of s i ⦃ r => (∀ outline, r = some outline ↔ IsShapeOf s i.val outline) ∧
      (r = none ↔ ∀ outline : scene.Shape, outline ∈ s.curved.shapes.val →
        outline.item.val ≠ i.val) ⦄ := by
  unfold curves.ends.shape_of curves.ends.shape_of_loop
  apply loop.spec_decr_nat (measure := fun k : Usize => s.curved.shapes.val.length - k.val)
    (inv := fun k : Usize => ∀ (n : Nat) (before : scene.Shape), n < k.val →
      s.curved.shapes.val[n]? = some before → before.item.val ≠ i.val)
  · intro k before
    unfold curves.ends.shape_of_loop.body
    have hmax : s.curved.shapes.val.length ≤ Usize.max := by scalar_tac
    dsimp only
    split
    swap
    · rename_i t
      have none_at : ∀ outline : scene.Shape, outline ∈ s.curved.shapes.val →
          outline.item.val ≠ i.val := by
        intro outline hm
        obtain ⟨n, hn⟩ := List.mem_iff_getElem?.mp hm
        have : n < s.curved.shapes.val.length := (List.getElem?_eq_some_iff.mp hn).1
        exact before n outline (by scalar_tac) hn
      simp only [WP.spec_ok, reduceCtorEq, false_iff, true_iff]
      refine ⟨?_, none_at⟩
      rintro outline ⟨n, hn, e, _⟩
      exact none_at outline (List.mem_iff_getElem?.mpr ⟨n, hn⟩) e
    have hlt : k.val < s.curved.shapes.val.length := by scalar_tac
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok, List.getElem?_eq_getElem hlt]
    split
    · rename_i t
      have t' : (s.curved.shapes.val[k.val]).item.val = i.val := by rw [t]
      simp only [WP.spec_ok, Option.some.injEq, reduceCtorEq, false_iff, not_forall]
      refine ⟨fun outline => ⟨?_, ?_⟩, _, List.getElem_mem hlt, by simp [t']⟩
      · rintro rfl
        exact ⟨k.val, List.getElem?_eq_getElem hlt, t', before⟩
      · rintro ⟨n, hn, e, first⟩
        rcases Nat.lt_trichotomy n k.val with h | h | h
        · exact absurd e (before n outline h hn)
        · subst h
          rw [List.getElem?_eq_getElem hlt] at hn
          exact Option.some.inj hn
        · exact absurd t' (first k.val _ h (List.getElem?_eq_getElem hlt))
    · rename_i t
      simp only [lift, Std.bind_ok, WP.spec_ok, next_index hlt hmax]
      refine ⟨fun n b hn hb => ?_, by omega⟩
      by_cases e : n = k.val
      · subst e
        rw [List.getElem?_eq_getElem hlt] at hb
        cases hb
        intro h; exact t (by scalar_tac)
      · exact before n b (by omega) hb
  · intro n b hn; simp at hn

/-- The point is on the port, as `point_on_port` decides: between its ends and on their line. -/
abbrev OnSpan (p : geom.Point) (port : shape.PortSpan) : Prop :=
  shape.point_on_port p port = ok true

/-- The port that a straight piece of outline is. -/
def spanOf (piece : curve.CurvePiece) : shape.PortSpan :=
  { a := piece.p0, b := piece.p3, nx := 0#i32, ny := 0#i32, on_boundary := 0#usize }

/-- The port lies on the outline that is drawn: on the straight piece it names, or, on a curved
piece, at one of its ends. -/
def OnOutline (s : scene.Scene) (outline : scene.Shape) (port : shape.PortSpan) : Prop :=
  port.on_boundary.val < outline.envelope.boundary_count.val ∧
  ∃ piece, s.curved.boundaries.val[outline.envelope.first_boundary.val + port.on_boundary.val]? =
      some piece ∧
    match piece.kind with
    | .Line => OnSpan port.a (spanOf piece) ∧ OnSpan port.b (spanOf piece)
    | _ => port.a = port.b ∧ (piece.p0 = port.a ∨ piece.p3 = port.a)

/-- The parts of an outline are in their tables. -/
structure OutlineIn (s : scene.Scene) (outline : scene.Shape) : Prop where
  boundaries : outline.envelope.first_boundary.val + outline.envelope.boundary_count.val ≤
    s.curved.boundaries.val.length
  ports : outline.envelope.first_port.val + outline.envelope.port_count.val ≤
    s.curved.ports.val.length

theorem IsShapeOf.inTables {s : scene.Scene} (w : WellFormed s) {i : Nat}
    {outline : scene.Shape} (h : IsShapeOf s i outline) : OutlineIn s outline := by
  obtain ⟨k, hk, _⟩ := h
  have ok := w.curved.shapes k outline hk
  exact ⟨ok.inBoundaries, ok.inPorts⟩

theorem at_end_of_spec (piece : curve.CurvePiece) (p : geom.Point) :
    curves.ends.at_end_of piece p ⦃ r => (r = true ↔ piece.p0 = p ∨ piece.p3 = p) ⦄ := by
  unfold curves.ends.at_end_of
  ask same_point_spec piece.p0 p with a
  · refine WP.spec_mono (same_point_spec piece.p3 p) (fun r hr => ?_)
    rw [hr]; simp [a]
  · simp [WP.spec_ok, a]

theorem on_outline_spec (s : scene.Scene) (outline : scene.Shape) (port : shape.PortSpan)
    (o : OutlineIn s outline) :
    curves.ends.on_outline s outline port ⦃ r => (r = true ↔ OnOutline s outline port) ⦄ := by
  unfold curves.ends.on_outline OnOutline
  split
  · have : ¬ port.on_boundary.val < outline.envelope.boundary_count.val := by scalar_tac
    simp [WP.spec_ok, this]
  have low : port.on_boundary.val < outline.envelope.boundary_count.val := by scalar_tac
  have hmax : s.curved.boundaries.val.length ≤ Usize.max := by scalar_tac
  have h1 := o.boundaries
  have hat : (core.num.Usize.saturating_add outline.envelope.first_boundary
      port.on_boundary).val = outline.envelope.first_boundary.val + port.on_boundary.val := by
    rw [sat_add_val]; omega
  simp only [lift, slice_get_eq, vec_deref_val, Std.bind_ok, hat]
  have ends : ∀ piece : curve.CurvePiece, (do
      let b ← curves.clash.same_point port.a port.b
      if b = true then curves.ends.at_end_of piece port.a else ok false)
      ⦃ r => (r = true ↔ port.a = port.b ∧ (piece.p0 = port.a ∨ piece.p3 = port.a)) ⦄ := by
    intro piece
    ask same_point_spec port.a port.b with a
    · simp [WP.spec_ok, a]
    · refine WP.spec_mono (at_end_of_spec piece port.a) (fun r hr => ?_)
      rw [hr]; simp [a]
  cases s.curved.boundaries.val[outline.envelope.first_boundary.val + port.on_boundary.val]? with
  | none => simp [WP.spec_ok]
  | some piece =>
    dsimp only
    simp only [low, true_and, Option.some.injEq, exists_eq_left']
    cases piece.kind with
    | Line =>
      dsimp only
      ask answers (point_on_port_total port.a (spanOf piece)) with a
      · simp [WP.spec_ok, a]
      · refine WP.spec_mono (answers (point_on_port_total port.b (spanOf piece))) (fun r hr => ?_)
        change r = true ↔ OnSpan port.b (spanOf piece) at hr
        rw [hr]; exact ⟨fun h => ⟨a, h⟩, fun h => h.2⟩
    | Quad c => exact ends piece
    | Cubic c1 c2 => exact ends piece

/-! ## A route and an outline (G009) -/

/-- Some port of the outline holds both points. -/
def OnOnePort (s : scene.Scene) (outline : scene.Shape) (a b : geom.Point) : Prop :=
  ∃ k, outline.envelope.first_port.val ≤ k ∧
    k < outline.envelope.first_port.val + outline.envelope.port_count.val ∧
    ∃ port, s.curved.ports.val[k]? = some port ∧ OnOutline s outline port ∧ OnSpan a port ∧
      OnSpan b port

theorem on_one_port_spec (s : scene.Scene) (outline : scene.Shape) (a b : geom.Point)
    (o : OutlineIn s outline) :
    curves.ends.on_one_port s outline a b ⦃ r => (r = true ↔ OnOnePort s outline a b) ⦄ := by
  unfold curves.ends.on_one_port curves.ends.on_one_port_loop
  have h1 := o.ports
  have hmax : s.curved.ports.val.length ≤ Usize.max := by scalar_tac
  simp only [lift, Std.bind_ok]
  have hend : (core.num.Usize.saturating_add outline.envelope.first_port
      outline.envelope.port_count).val =
      outline.envelope.first_port.val + outline.envelope.port_count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add outline.envelope.first_port
    outline.envelope.port_count = far at hend ⊢
  unfold OnOnePort
  rw [← hend]
  refine search_from (curves.ends.on_one_port_loop.body s outline.item outline.envelope.first_part
    outline.envelope.part_count outline.envelope.first_boundary outline.envelope.boundary_count
    outline.envelope.closed outline.envelope.first_port outline.envelope.port_count a b far)
    outline.envelope.first_port _ (fun n => s.curved.ports.val[n]?)
    (fun _ port => OnOutline s outline port ∧ OnSpan a port ∧ OnSpan b port) (fun i _ => ?_)
  unfold curves.ends.on_one_port_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < far.val := by scalar_tac
  have hm : far.val ≤ Usize.max := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.ports.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hm
  | some port =>
    dsimp only
    ask on_outline_spec s outline port o with x
    · exact turned_miss _ _ _ _ hlt hm (fun t => x t.1)
    ask answers (point_on_port_total a port) with y
    · exact turned_miss _ _ _ _ hlt hm (fun t => y t.2.1)
    ask answers (point_on_port_total b port) with z
    · exact turned_miss _ _ _ _ hlt hm (fun t => z t.2.2)
    exact turned_hit _ _ _ _ hlt ⟨x, y, z⟩

/-- The side by which a segment touches the rectangle of a box: the first that does, of above,
below, left and right. -/
def touchingSide (ink frame : geom.Rect) : Option (geom.Point × geom.Point) :=
  if ink.y1 = frame.y0 then some (⟨ink.x0, ink.y1⟩, ⟨ink.x1, ink.y1⟩)
  else if ink.y0 = frame.y1 then some (⟨ink.x0, ink.y0⟩, ⟨ink.x1, ink.y0⟩)
  else if ink.x1 = frame.x0 then some (⟨ink.x1, ink.y0⟩, ⟨ink.x1, ink.y1⟩)
  else if ink.x0 = frame.x1 then some (⟨ink.x0, ink.y0⟩, ⟨ink.x0, ink.y1⟩)
  else none

/-- The side by which the segment touches the rectangle lies on one port of the outline. -/
def EndsOnOutline (s : scene.Scene) (outline : scene.Shape) (ink frame : geom.Rect) : Prop :=
  ∃ side, touchingSide ink frame = some side ∧ OnOnePort s outline side.1 side.2

theorem ends_on_outline_spec (s : scene.Scene) (outline : scene.Shape) (ink frame : geom.Rect)
    (o : OutlineIn s outline) :
    curves.ends.ends_on_outline s outline ink frame
      ⦃ r => (r = true ↔ EndsOnOutline s outline ink frame) ⦄ := by
  unfold curves.ends.ends_on_outline EndsOnOutline touchingSide
  repeat' split
  all_goals first
    | (refine WP.spec_mono (on_one_port_spec s outline _ _ o) (fun r hr => ?_); rw [hr]; simp)
    | simp [WP.spec_ok]

/-- Some curve joins segment `i` and box `j`. -/
def GoesOn (s : scene.Scene) (i j : Nat) : Prop :=
  ∃ line ∈ s.curved.curves.val, (line.«from».val = i ∧ line.to.val = j) ∨
    (line.to.val = i ∧ line.«from».val = j)

theorem joins_both_spec (line : scene.Curve) (i j : Usize) :
    curves.ends.joins_both line i j ⦃ r => (r = true ↔
      (line.«from».val = i.val ∧ line.to.val = j.val) ∨
      (line.to.val = i.val ∧ line.«from».val = j.val)) ⦄ := by
  unfold curves.ends.joins_both
  repeat' split
  all_goals simp only [WP.spec_ok, Bool.false_eq_true, decide_eq_true_eq]
  all_goals constructor
  all_goals intros
  all_goals scalar_tac

theorem goes_on_spec (s : scene.Scene) (i j : Usize) :
    curves.ends.goes_on s i j ⦃ r => (r = true ↔ GoesOn s i.val j.val) ⦄ := by
  unfold curves.ends.goes_on curves.ends.goes_on_loop
  have found := search_from (curves.ends.goes_on_loop.body s i j) 0#usize s.curved.curves.val.length
    (fun n => s.curved.curves.val[n]?)
    (fun _ line => (line.«from».val = i.val ∧ line.to.val = j.val) ∨
      (line.to.val = i.val ∧ line.«from».val = j.val)) (fun k _ => by
    unfold curves.ends.goes_on_loop.body
    have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
    dsimp only
    split
    swap
    · exact turned_end _ _ _ _ (by scalar_tac)
    have hlt : k.val < s.curved.curves.val.length := by scalar_tac
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
    cases s.curved.curves.val[k.val]? with
    | none => exact turned_none _ _ _ hlt hmax
    | some line =>
      exact turned_some _ _ _ _ _ hlt hmax (joins_both_spec line i j))
  refine WP.spec_mono found (fun r hr => ?_)
  rw [hr]
  unfold GoesOn
  constructor
  · rintro ⟨k, _, _, line, hk, h⟩
    exact ⟨line, List.mem_iff_getElem?.mpr ⟨k, hk⟩, h⟩
  · rintro ⟨line, hm, h⟩
    obtain ⟨k, hk⟩ := List.mem_iff_getElem?.mp hm
    exact ⟨k, by simp, (List.getElem?_eq_some_iff.mp hk).1, line, hk, h⟩

/-- Segment `i` ends at the rectangle of box `j`, whose outline is elsewhere, and no curve takes
it on. -/
def StopsShort (s : scene.Scene) (i : Nat) (ink : geom.Rect) (j : Nat) (frame : geom.Rect) :
    Prop :=
  ∃ outline, IsShapeOf s j outline ∧ ¬GoesOn s i j ∧ ¬EndsOnOutline s outline ink frame

theorem IsShapeOf.unique {s : scene.Scene} {i : Nat} {a b : scene.Shape} (ha : IsShapeOf s i a)
    (hb : IsShapeOf s i b) : a = b := by
  obtain ⟨k, h1, h2, h3⟩ := ha
  obtain ⟨n, h4, h5, h6⟩ := hb
  rcases Nat.lt_trichotomy k n with h | h | h
  · exact absurd h2 (h6 k a h h1)
  · subst h; exact Option.some.inj (h1.symm.trans h4)
  · exact absurd h5 (h3 n b h h4)

theorem stops_short_spec (s : scene.Scene) (w : WellFormed s) (i j : Usize)
    (ink frame : geom.Rect) :
    curves.ends.stops_short s i ink j frame ⦃ r => (r = true ↔ StopsShort s i.val ink j.val frame) ⦄ := by
  unfold curves.ends.stops_short StopsShort
  apply WP.spec_bind (shape_of_spec s j)
  rintro r ⟨some_iff, _⟩
  cases r with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨outline, h, _⟩
    exact absurd ((some_iff outline).mpr h) (by simp)
  | some outline =>
    have is := (some_iff outline).mp rfl
    dsimp only
    ask goes_on_spec s i j with g
    · apply WP.spec_bind (ends_on_outline_spec s outline ink frame (is.inTables w))
      intro b hb
      simp only [WP.spec_ok, Bool.not_eq_true']
      constructor
      · intro t; exact ⟨outline, is, g, by rw [← hb]; simpa using t⟩
      · rintro ⟨o, h, _, e⟩
        rw [h.unique is, ← hb] at e
        simpa using e
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      rintro ⟨_, _, h, _⟩; exact h g

/-! ## The line of a curve (G009) -/

/-- The port with its outward side turned inward. -/
def turnedPort (port : shape.PortSpan) : shape.PortSpan :=
  { port with
    nx := core.num.I32.saturating_sub 0#i32 port.nx
    ny := core.num.I32.saturating_sub 0#i32 port.ny }

/-- The line leaves the port on its outer side, or its inner side when it goes inward: the end of
its piece and every control point of it, as `outward_dot` and `port_departure_ok` decide. -/
def LeavesPort (port : shape.PortSpan) (inward : Bool) (arrival : curves.ends.Arrival) : Prop :=
  (∃ d, shape.outward_dot arrival.contact arrival.near (if inward then turnedPort port else port) =
    ok d ∧ 0 ≤ d.val) ∧
  shape.port_departure_ok arrival.contact arrival.next arrival.after arrival.far
    (if inward then turnedPort port else port) = ok true

theorem leaves_port_spec (port : shape.PortSpan) (inward : Bool) (arrival : curves.ends.Arrival) :
    curves.ends.leaves port inward arrival ⦃ r => (r = true ↔ LeavesPort port inward arrival) ⦄ := by
  unfold curves.ends.leaves LeavesPort
  have turn : (if inward = true then curves.ends.turned port else ok port) =
      ok (if inward = true then turnedPort port else port) := by
    cases inward <;> simp [curves.ends.turned, turnedPort, lift]
  rw [turn]
  simp only [Std.bind_ok]
  generalize (if inward = true then turnedPort port else port) = p
  obtain ⟨d, hd, _⟩ := returns (outward_dot_total arrival.contact arrival.near p)
  rw [hd]
  simp only [Std.bind_ok]
  split
  · refine WP.spec_mono (answers (port_departure_ok_total _ _ _ _ p)) (fun r hr => ?_)
    rw [hr]
    have : 0 ≤ d.val := by scalar_tac
    simp [this]
  · have : ¬ 0 ≤ d.val := by scalar_tac
    simp [WP.spec_ok, this]

/-- The four sides of a rectangle as ports. -/
def sidesOf (r : geom.Rect) : List shape.PortSpan :=
  [ ⟨⟨r.x0, r.y0⟩, ⟨r.x1, r.y0⟩, 0#i32, (-1)#i32, 0#usize⟩,
    ⟨⟨r.x1, r.y0⟩, ⟨r.x1, r.y1⟩, 1#i32, 0#i32, 0#usize⟩,
    ⟨⟨r.x0, r.y1⟩, ⟨r.x1, r.y1⟩, 0#i32, 1#i32, 0#usize⟩,
    ⟨⟨r.x0, r.y0⟩, ⟨r.x0, r.y1⟩, (-1)#i32, 0#i32, 0#usize⟩ ]

theorem departs_rect_spec (r : geom.Rect) (inward : Bool) (arrival : curves.ends.Arrival) :
    curves.ends.departs_rect r inward arrival
      ⦃ b => (b = true ↔ ∃ side ∈ sidesOf r, LeavesPort side inward arrival) ⦄ := by
  unfold curves.ends.departs_rect sidesOf curves.ends.side
  simp only [Std.bind_ok, List.mem_cons, List.not_mem_nil, or_false, exists_eq_or_imp,
    exists_eq_left]
  ask leaves_port_spec _ inward arrival with a
  swap
  · simp [WP.spec_ok, a]
  ask leaves_port_spec _ inward arrival with c
  swap
  · simp [WP.spec_ok, c]
  ask leaves_port_spec _ inward arrival with d
  swap
  · simp [WP.spec_ok, d]
  refine WP.spec_mono (leaves_port_spec _ inward arrival) (fun b hb => ?_)
  rw [hb]; simp [a, c, d]

/-- The line leaves a port of the outline that lies on what is drawn. -/
def DepartsShape (s : scene.Scene) (outline : scene.Shape) (inward : Bool)
    (arrival : curves.ends.Arrival) : Prop :=
  ∃ k, outline.envelope.first_port.val ≤ k ∧
    k < outline.envelope.first_port.val + outline.envelope.port_count.val ∧
    ∃ port, s.curved.ports.val[k]? = some port ∧ OnOutline s outline port ∧
      LeavesPort port inward arrival

theorem departs_shape_spec (s : scene.Scene) (outline : scene.Shape) (inward : Bool)
    (arrival : curves.ends.Arrival) (o : OutlineIn s outline) :
    curves.ends.departs_shape s outline inward arrival
      ⦃ r => (r = true ↔ DepartsShape s outline inward arrival) ⦄ := by
  unfold curves.ends.departs_shape curves.ends.departs_shape_loop
  have h1 := o.ports
  have hmax : s.curved.ports.val.length ≤ Usize.max := by scalar_tac
  simp only [lift, Std.bind_ok]
  have hend : (core.num.Usize.saturating_add outline.envelope.first_port
      outline.envelope.port_count).val =
      outline.envelope.first_port.val + outline.envelope.port_count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add outline.envelope.first_port
    outline.envelope.port_count = far at hend ⊢
  unfold DepartsShape
  rw [← hend]
  refine search_from (curves.ends.departs_shape_loop.body s outline.item outline.envelope.first_part
    outline.envelope.part_count outline.envelope.first_boundary outline.envelope.boundary_count
    outline.envelope.closed outline.envelope.first_port outline.envelope.port_count inward arrival
    far) outline.envelope.first_port _ (fun n => s.curved.ports.val[n]?)
    (fun _ port => OnOutline s outline port ∧ LeavesPort port inward arrival) (fun i _ => ?_)
  unfold curves.ends.departs_shape_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < far.val := by scalar_tac
  have hm : far.val ≤ Usize.max := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.ports.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hm
  | some port =>
    dsimp only
    ask on_outline_spec s outline port o with x
    · exact turned_miss _ _ _ _ hlt hm (fun t => x t.1)
    ask leaves_port_spec port inward arrival with y
    · exact turned_miss _ _ _ _ hlt hm (fun t => y t.2)
    exact turned_hit _ _ _ _ hlt ⟨x, y⟩

/-- The line leaves box `e` from its outline: from a port of its shape when it has one, else from
a side of its rectangle. -/
def Departs (s : scene.Scene) (e : Nat) (it : scene.Item) (inward : Bool)
    (arrival : curves.ends.Arrival) : Prop :=
  (∃ outline, IsShapeOf s e outline ∧ DepartsShape s outline inward arrival) ∨
  ((∀ outline : scene.Shape, outline ∈ s.curved.shapes.val → outline.item.val ≠ e) ∧
    ∃ side ∈ sidesOf it.rect, LeavesPort side inward arrival)

theorem departs_spec (s : scene.Scene) (w : WellFormed s) (e : Usize) (it : scene.Item)
    (inward : Bool) (arrival : curves.ends.Arrival) :
    curves.ends.departs s e it inward arrival
      ⦃ r => (r = true ↔ Departs s e.val it inward arrival) ⦄ := by
  unfold curves.ends.departs Departs
  apply WP.spec_bind (shape_of_spec s e)
  rintro r ⟨some_iff, none_iff⟩
  cases r with
  | none =>
    have no := none_iff.mp rfl
    refine WP.spec_mono (departs_rect_spec it.rect inward arrival) (fun b hb => ?_)
    rw [hb]
    constructor
    · intro h; exact Or.inr ⟨no, h⟩
    · rintro (⟨outline, h, _⟩ | ⟨_, h⟩)
      · exact absurd ((some_iff outline).mpr h) (by simp)
      · exact h
  | some outline =>
    have is := (some_iff outline).mp rfl
    refine WP.spec_mono (departs_shape_spec s outline inward arrival (is.inTables w))
      (fun b hb => ?_)
    rw [hb]
    constructor
    · intro h; exact Or.inl ⟨outline, is, h⟩
    · rintro (⟨o, h, d⟩ | ⟨h, _⟩)
      · rwa [h.unique is] at d
      · exact absurd (none_iff.mpr h) (by simp)

theorem lead_gap_spec : curves.LEAD_GAP ⦃ g => g.val = 4096 ⦄ := by
  have := ink_gap_val
  delta curves.LEAD_GAP
  apply WP.spec_mono (I32.mul_spec (x := 4#i32) (y := INK_GAP) (by scalar_tac) (by scalar_tac))
  intro r hr; scalar_tac

/-- The point is at most four units from the rectangle on each axis. -/
def LeadsTo (target : geom.Rect) (p : geom.Point) : Prop :=
  max (target.x0.val - p.x.val) (p.x.val - target.x1.val) ≤ 4096 ∧
  max (target.y0.val - p.y.val) (p.y.val - target.y1.val) ≤ 4096

theorem leads_to_spec (target : geom.Rect) (p : geom.Point) (ht : InRange target)
    (hp : PointInRange p) :
    curves.ends.leads_to target p ⦃ r => (r = true ↔ LeadsTo target p) ⦄ := by
  unfold curves.ends.leads_to LeadsTo
  apply WP.spec_bind (gap_x_exact _ target hp ht); intro x hx
  obtain ⟨g, hg, hv⟩ := returns lead_gap_spec
  rw [hg]
  simp only [Std.bind_ok]
  dsimp only at hx
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro h; scalar_tac
  apply WP.spec_bind (gap_y_exact _ target hp ht); intro y hy
  dsimp only at hy
  simp only [WP.spec_ok, decide_eq_true_eq]
  constructor
  · intro h; constructor <;> scalar_tac
  · intro h; scalar_tac

/-- The line reaches what it says it ends at: it leaves a box from its outline, touches the
segment it goes on from, or stops within four units of the room of a label. -/
def Reaches (s : scene.Scene) (e other : Nat) (arrival : curves.ends.Arrival) : Prop :=
  ∃ it, s.items.val[e]? = some it ∧
    match it.role with
    | .Box => ∃ inward : Bool, (inward = true ↔ Anc s e other) ∧ Departs s e it inward arrival
    | .Segment => PointOn it.rect arrival.contact
    | .Label => LeadsTo (roomOf it) arrival.contact
    | .Mark => False
    | .Curve => False

theorem reaches_spec (s : scene.Scene) (w : WellFormed s) (parents : ParentsEarlier s)
    (e other : Usize) (arrival : curves.ends.Arrival) (hp : PointInRange arrival.contact) :
    curves.ends.reaches s e other arrival ⦃ r => (r = true ↔ Reaches s e.val other.val arrival) ⦄ := by
  unfold curves.ends.reaches Reaches
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases h : s.items.val[e.val]? with
  | none => simp [WP.spec_ok]
  | some it =>
    have ok := w.items e.val it h
    simp only [Option.some.injEq, exists_eq_left']
    cases it.role with
    | Box =>
      dsimp only
      apply WP.spec_bind (is_ancestor_spec s parents e other); intro inward hi
      refine WP.spec_mono (departs_spec s w e it inward arrival) (fun r hr => ?_)
      rw [hr]
      constructor
      · intro d; exact ⟨inward, hi, d⟩
      · rintro ⟨i, h1, d⟩
        have : i = inward := by rw [Bool.eq_iff_iff, h1, hi]
        rwa [this] at d
    | Label =>
      dsimp only
      apply WP.spec_bind (room_spec it); rintro _ rfl
      exact leads_to_spec _ _ (roomOf_inRange ok.rectInRange ok.slotInRange) hp
    | Segment => exact point_in_spec _ _
    | Mark => simp [WP.spec_ok]
    | Curve => simp [WP.spec_ok]

/-- The head, if there is one, covers its tip and the end of the line it is on. -/
def HeadHolds (head : Option scene.Head) (arrival : curves.ends.Arrival) : Prop :=
  ∀ h, head = some h → PointOn h.ink arrival.contact ∧ PointOn h.ink arrival.near

theorem head_holds_spec (head : Option scene.Head) (arrival : curves.ends.Arrival) :
    curves.ends.head_holds head arrival ⦃ r => (r = true ↔ HeadHolds head arrival) ⦄ := by
  unfold curves.ends.head_holds HeadHolds
  cases head with
  | none => simp [WP.spec_ok]
  | some h =>
    dsimp only
    ask point_in_spec h.ink arrival.contact with a
    · simp [WP.spec_ok, a]
    · refine WP.spec_mono (point_in_spec h.ink arrival.near) (fun r hr => ?_)
      rw [hr]; simp [a]

/-- The inner control points of a piece; those of a straight one are its ends. -/
def controlsOf (piece : curve.CurvePiece) : geom.Point × geom.Point :=
  match piece.kind with
  | .Line => (piece.p0, piece.p3)
  | .Quad c => (c, c)
  | .Cubic c1 c2 => (c1, c2)

theorem controls_eq (piece : curve.CurvePiece) :
    curves.ends.controls piece = ok (controlsOf piece) := by
  unfold curves.ends.controls controlsOf
  cases piece.kind <;> rfl

/-- The start of the curve, whose first piece is `piece`, read from that end. -/
def arrivalStart (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece) :
    curves.ends.Arrival :=
  { contact := startOf s line, near := piece.p0, next := (controlsOf piece).1
    after := (controlsOf piece).2, far := piece.p3 }

/-- The end of the curve, whose last piece is `piece`, read from that end. -/
def arrivalEnd (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece) :
    curves.ends.Arrival :=
  { contact := endOf s line, near := piece.p3, next := (controlsOf piece).2
    after := (controlsOf piece).1, far := piece.p0 }

/-- The curve starts at what it says it starts at. -/
def StartsWell (s : scene.Scene) (line : scene.Curve) : Prop :=
  ∃ piece, s.curved.pieces.val[line.first.val]? = some piece ∧
    HeadHolds line.tail (arrivalStart s line piece) ∧
    Reaches s line.«from».val line.to.val (arrivalStart s line piece)

/-- The curve ends at what it says it ends at. -/
def EndsWell (s : scene.Scene) (line : scene.Curve) : Prop :=
  ∃ piece, s.curved.pieces.val[line.first.val + line.count.val - 1]? = some piece ∧
    HeadHolds line.head (arrivalEnd s line piece) ∧
    Reaches s line.to.val line.«from».val (arrivalEnd s line piece)

theorem startOf_inRange {s : scene.Scene} (w : WellFormed s) {k : Nat} {line : scene.Curve}
    (h : s.curved.curves.val[k]? = some line) : PointInRange (startOf s line) := by
  obtain ⟨it, _, _, _, tail, _⟩ := (w.curved.curves k line h).item
  unfold startOf
  split
  · rename_i t ht; exact (tail t ht).2.2.2
  · split
    · rename_i p hp; exact (w.curved.pieces _ p hp).1
    · simp [PointInRange, InRange, Admissible, limit]

theorem endOf_inRange {s : scene.Scene} (w : WellFormed s) {k : Nat} {line : scene.Curve}
    (h : s.curved.curves.val[k]? = some line) : PointInRange (endOf s line) := by
  obtain ⟨it, _, _, head, _, _⟩ := (w.curved.curves k line h).item
  unfold endOf
  split
  · rename_i t ht; exact (head t ht).2.2.2
  · split
    · rename_i p hp; exact (w.curved.pieces _ p hp).2.1
    · simp [PointInRange, InRange, Admissible, limit]

theorem starts_well_spec (s : scene.Scene) (w : WellFormed s) (parents : ParentsEarlier s)
    (line : scene.Curve) (hp : PointInRange (startOf s line)) :
    curves.ends.starts_well s line ⦃ r => (r = true ↔ StartsWell s line) ⦄ := by
  unfold curves.ends.starts_well StartsWell
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[line.first.val]? with
  | none => simp [WP.spec_ok]
  | some piece =>
    simp only [controls_eq, Std.bind_ok, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (start_contact_spec s line); rintro _ rfl
    ask head_holds_spec line.tail (arrivalStart s line piece) with a
    · simp [WP.spec_ok, a]
    · refine WP.spec_mono (reaches_spec s w parents line.«from» line.to
        (arrivalStart s line piece) hp) (fun r hr => ?_)
      rw [hr]; simp [a]

theorem ends_well_spec (s : scene.Scene) (w : WellFormed s) (parents : ParentsEarlier s)
    (line : scene.Curve) (l : RunIn s line) (hp : PointInRange (endOf s line)) :
    curves.ends.ends_well s line ⦃ r => (r = true ↔ EndsWell s line) ⦄ := by
  unfold curves.ends.ends_well EndsWell
  dsimp only
  apply WP.spec_bind (end_of_spec s line l); intro far hfar
  have hi : (core.num.Usize.saturating_sub far 1#usize).val =
      line.first.val + line.count.val - 1 := by
    rw [sat_sub_val, hfar]; rfl
  simp only [lift, slice_get_eq, vec_deref_val, Std.bind_ok, hi]
  cases s.curved.pieces.val[line.first.val + line.count.val - 1]? with
  | none => simp [WP.spec_ok]
  | some piece =>
    simp only [controls_eq, Std.bind_ok, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (end_contact_spec s line l); rintro _ rfl
    ask head_holds_spec line.head (arrivalEnd s line piece) with a
    · simp [WP.spec_ok, a]
    · refine WP.spec_mono (reaches_spec s w parents line.to line.«from»
        (arrivalEnd s line piece) hp) (fun r hr => ?_)
      rw [hr]; simp [a]

/-- Each piece starts where the one before it ends. -/
def Chained (s : scene.Scene) (line : scene.Curve) : Prop :=
  ∀ k before piece, line.first.val + 1 ≤ k → k < line.first.val + line.count.val →
    s.curved.pieces.val[k - 1]? = some before → s.curved.pieces.val[k]? = some piece →
    before.p3 = piece.p0

theorem chained_spec (s : scene.Scene) (line : scene.Curve) (l : LineOk s line) :
    curves.ends.chained s line ⦃ r => (r = true ↔ Chained s line) ⦄ := by
  unfold curves.ends.chained curves.ends.chained_loop
  have hmax := run_max l.run
  have pos := l.nonempty
  simp only [lift, Std.bind_ok]
  have first : (core.num.Usize.saturating_add line.first 1#usize).val = line.first.val + 1 := by
    rw [sat_add_val]; scalar_tac
  apply loop.spec_decr_nat
    (measure := fun k : Usize => line.first.val + line.count.val - k.val)
    (inv := fun k : Usize => line.first.val + 1 ≤ k.val ∧ ∀ (n : Nat) before piece,
      line.first.val + 1 ≤ n → n < k.val → s.curved.pieces.val[n - 1]? = some before →
      s.curved.pieces.val[n]? = some piece → before.p3 = piece.p0)
  · rintro k ⟨low, done⟩
    unfold curves.ends.chained_loop.body
    apply WP.spec_bind (end_of_spec s line l.run); intro far hfar
    split
    swap
    · simp only [WP.spec_ok, true_iff]
      intro n before piece h1 h2 h3 h4
      exact done n before piece h1 (by scalar_tac) h3 h4
    have hlt : k.val < line.first.val + line.count.val := by scalar_tac
    have hk : k.val < s.curved.pieces.val.length := by have := l.run; unfold RunIn at this; omega
    have hk' : k.val - 1 < s.curved.pieces.val.length := by omega
    have prev : (core.num.Usize.saturating_sub k 1#usize).val = k.val - 1 := by
      rw [sat_sub_val]; rfl
    simp only [lift, slice_get_eq, vec_deref_val, Std.bind_ok, prev,
      List.getElem?_eq_getElem hk, List.getElem?_eq_getElem hk']
    ask same_point_spec (s.curved.pieces.val[k.val - 1]).p3 (s.curved.pieces.val[k.val]).p0 with e
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro h
      exact e (h k.val _ _ low hlt (List.getElem?_eq_getElem hk') (List.getElem?_eq_getElem hk))
    · simp only [WP.spec_ok, next_index hlt hmax]
      refine ⟨⟨by omega, fun n before piece h1 h2 h3 h4 => ?_⟩, by omega⟩
      by_cases t : n = k.val
      · subst t
        rw [List.getElem?_eq_getElem hk'] at h3
        rw [List.getElem?_eq_getElem hk] at h4
        cases h3; cases h4; exact e
      · exact done n before piece h1 (by omega) h3 h4
  · refine ⟨by omega, fun n before piece h1 h2 => by omega⟩

/-- No piece of the curve but the two nearest a head comes within a unit of that head. -/
def ClearsOwnHeads (s : scene.Scene) (line : scene.Curve) : Prop :=
  (∀ h, line.head = some h → ¬PieceNear s h.ink INK_GAP line.first.val
    (line.first.val + line.count.val - 2)) ∧
  (∀ h, line.tail = some h → ¬PieceNear s h.ink INK_GAP (line.first.val + 2)
    (line.first.val + line.count.val))

theorem clears_own_heads_spec (s : scene.Scene) (line : scene.Curve) (l : LineOk s line)
    (short : s.curved.pieces.val.length ≤ 65536) :
    curves.ends.clears_own_heads s line ⦃ r => (r = true ↔ ClearsOwnHeads s line) ⦄ := by
  unfold curves.ends.clears_own_heads ClearsOwnHeads
  have run := l.run
  unfold RunIn at run
  apply WP.spec_bind (end_of_spec s line l.run); intro far hfar
  simp only [lift, Std.bind_ok]
  have h2 : (core.num.Usize.saturating_add line.first 2#usize).val = line.first.val + 2 := by
    have : (65538 : Nat) ≤ Usize.max := by scalar_tac
    rw [sat_add_val]; scalar_tac
  have h3 : (core.num.Usize.saturating_sub far 2#usize).val =
      line.first.val + line.count.val - 2 := by
    rw [sat_sub_val, hfar]; rfl
  have near_tail : ∀ tail : scene.Head,
      curves.pieces_near s (core.num.Usize.saturating_add line.first 2#usize) far tail.ink INK_GAP
        ⦃ b => (b = true ↔ PieceNear s tail.ink INK_GAP (line.first.val + 2)
          (line.first.val + line.count.val)) ⦄ := by
    intro tail
    have := pieces_near_spec s (core.num.Usize.saturating_add line.first 2#usize) far tail.ink
      INK_GAP
    rwa [h2, hfar] at this
  have near_head : ∀ head : scene.Head,
      curves.pieces_near s line.first (core.num.Usize.saturating_sub far 2#usize) head.ink INK_GAP
        ⦃ b => (b = true ↔ PieceNear s head.ink INK_GAP line.first.val
          (line.first.val + line.count.val - 2)) ⦄ := by
    intro head
    have := pieces_near_spec s line.first (core.num.Usize.saturating_sub far 2#usize) head.ink
      INK_GAP
    rwa [h3] at this
  cases line.head with
  | none =>
    cases line.tail with
    | none => simp [WP.spec_ok]
    | some tail =>
      dsimp only
      ask near_tail tail with a
      · simp [WP.spec_ok, a]
      · simp [WP.spec_ok, a]
  | some head =>
    dsimp only
    ask near_head head with c
    swap
    · simp [WP.spec_ok, c]
    cases line.tail with
    | none => simp [WP.spec_ok, c]
    | some tail =>
      dsimp only
      ask near_tail tail with a
      · simp [WP.spec_ok, a, c]
      · simp [WP.spec_ok, a]

/-- The curve is one chain from what it starts at to what it ends at, and keeps off its own
heads. -/
def Joined (s : scene.Scene) (line : scene.Curve) : Prop :=
  Chained s line ∧ StartsWell s line ∧ EndsWell s line ∧ ClearsOwnHeads s line

theorem joined_spec (s : scene.Scene) (w : WellFormed s) (parents : ParentsEarlier s) (k : Nat)
    (line : scene.Curve) (hk : s.curved.curves.val[k]? = some line) :
    curves.ends.joined s line ⦃ r => (r = true ↔ Joined s line) ⦄ := by
  have l := line_ok w hk
  unfold curves.ends.joined Joined
  ask chained_spec s line l with a
  · simp [WP.spec_ok, a]
  ask starts_well_spec s w parents line (startOf_inRange w hk) with c
  · simp [WP.spec_ok, c]
  ask ends_well_spec s w parents line l.run (endOf_inRange w hk) with d
  · simp [WP.spec_ok, d]
  refine WP.spec_mono (clears_own_heads_spec s line l w.curved.pieceCount) (fun r hr => ?_)
  rw [hr]; simp [a, c, d]

end Tympan.Kernel
