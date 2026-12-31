import Aeneas
import Extracted.TympanKernel
import Proofs.CurveHull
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
  | none => role = .Box ∨ role = .Label ∨ role = .Curve
  | some e =>
    match role with
    | .Box | .Curve => False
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

/-- All control points of `piece` lie within `COORD_LIMIT` (`2^27`) and its stroke half-width is
within `[0, 2^20]`. -/
def PieceAdmissible (piece : curve.CurvePiece) : Prop :=
  PointInRange piece.p0 ∧ PointInRange piece.p3 ∧
  0 ≤ piece.half.val ∧ piece.half.val ≤ 1048576 ∧
  match piece.kind with
  | .Line => True
  | .Quad ctrl => PointInRange ctrl
  | .Cubic c1 c2 => PointInRange c1 ∧ PointInRange c2

/-- A port span has endpoints within `COORD_LIMIT` and outward normal within `HALFPLANE_NORM_LIMIT`. -/
def PortAdmissible (port : shape.PortSpan) : Prop :=
  PointInRange port.a ∧ PointInRange port.b ∧
  -65536 ≤ port.nx.val ∧ port.nx.val ≤ 65536 ∧ -65536 ≤ port.ny.val ∧ port.ny.val ≤ 65536

/-- Item `i` exists and is one a curve may end at. -/
def IsEnd (s : scene.Scene) (i : Nat) : Prop :=
  ∃ it, s.items.val[i]? = some it ∧ (it.role = .Box ∨ it.role = .Segment ∨ it.role = .Label)

/-- A head, if there is one, is an admitted rectangle within `outer` and its tip a point. -/
def HeadOk (outer : geom.Rect) (head : Option scene.Head) : Prop :=
  ∀ h, head = some h →
    InRange h.ink ∧ Ordered h.ink ∧ Within outer h.ink ∧ PointInRange h.tip

/-- What `admit` requires of curve `k`. -/
structure CurveOk (s : scene.Scene) (k : Nat) (line : scene.Curve) : Prop where
  fromEnd : IsEnd s line.«from».val
  toEnd : IsEnd s line.to.val
  nonempty : 0 < line.count.val
  inPieces : line.first.val + line.count.val ≤ s.curved.pieces.val.length
  /-- Its item is a curve that holds all of its ink. -/
  item : ∃ it, s.items.val[line.item.val]? = some it ∧ it.role = .Curve ∧
    HeadOk it.rect line.head ∧ HeadOk it.rect line.tail ∧
    ∀ (n : Nat) piece, line.first.val ≤ n → n < line.first.val + line.count.val →
      s.curved.pieces.val[n]? = some piece → curve.curve_in_rect piece it.rect = ok true
  /-- Curves are in the order of their items, so no two share one. -/
  follows : ∀ before, k ≠ 0 → s.curved.curves.val[k - 1]? = some before →
    before.item.val < line.item.val

/-- What `admit` requires of shape `k`. -/
structure ShapeOk (s : scene.Scene) (k : Nat) (outline : scene.Shape) : Prop where
  isBox : IsBox s outline.item.val
  noParts : outline.envelope.part_count.val = 0
  inBoundaries : outline.envelope.first_boundary.val + outline.envelope.boundary_count.val ≤
    s.curved.boundaries.val.length
  inPorts : outline.envelope.first_port.val + outline.envelope.port_count.val ≤
    s.curved.ports.val.length
  follows : ∀ before, k ≠ 0 → s.curved.shapes.val[k - 1]? = some before →
    before.item.val < outline.item.val

/-- Whether an item is a curve's. -/
def isCurveItem (it : scene.Item) : Bool :=
  match it.role with
  | .Curve => true
  | _ => false

/-- What `admit` requires of the curves and the outlines. -/
structure CurvedOk (s : scene.Scene) : Prop where
  curveCount : s.curved.curves.val.length ≤ 1024
  pieceCount : s.curved.pieces.val.length ≤ 65536
  shapeCount : s.curved.shapes.val.length ≤ 4096
  boundaryCount : s.curved.boundaries.val.length ≤ 65536
  portCount : s.curved.ports.val.length ≤ 65536
  pieces : ∀ (k : Nat) piece, s.curved.pieces.val[k]? = some piece → PieceAdmissible piece
  curves : ∀ (k : Nat) line, s.curved.curves.val[k]? = some line → CurveOk s k line
  boundaries : ∀ (k : Nat) piece, s.curved.boundaries.val[k]? = some piece → PieceAdmissible piece
  ports : ∀ (k : Nat) port, s.curved.ports.val[k]? = some port → PortAdmissible port
  shapes : ∀ (k : Nat) outline, s.curved.shapes.val[k]? = some outline → ShapeOk s k outline
  /-- There are as many items of curves as curves. -/
  curveItems : s.items.val.countP isCurveItem = s.curved.curves.val.length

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
  curved : CurvedOk s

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
    scene.admits.point_in_range p ⦃ r => (r = true → PointInRange p) ⦄ := by
  unfold scene.admits.point_in_range PointInRange
  exact WP.spec_mono (in_range_spec _) (fun r hr h => hr.mp h)

theorem half_ok_spec (half : I32) :
    scene.admits.half_ok half ⦃ r => (r = true → 0 ≤ half.val ∧ half.val ≤ 1048576) ⦄ := by
  unfold scene.admits.half_ok
  split
  · simp [WP.spec_ok]
  · have limit : scene.HALF_LIMIT.val = 1048576 := by simp [global_simps, scene.HALF_LIMIT]
    simp only [WP.spec_ok, decide_eq_true_eq]
    intro t
    scalar_tac

theorem stroke_parent_ok_spec (s : scene.Scene) (parent : Option Usize) :
    scene.admits.stroke_parent_ok s parent ⦃ r => (r = true → ∀ p, parent = some p → IsBox s p.val) ⦄ := by
  unfold scene.admits.stroke_parent_ok
  cases parent with
  | none => simp [WP.spec_ok]
  | some q =>
    refine WP.spec_mono (is_box_spec s q) (fun r hr h p e => ?_)
    cases e
    exact hr h

theorem follows_spec (s : scene.Scene) (k : Usize) (st : scene.Stroke) :
    scene.admits.follows s k st ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.strokes.val[k.val - 1]? = some before →
      before.group.val < st.group.val ∨ (before.group = st.group ∧ before.parent = st.parent)) ⦄ := by
  unfold scene.admits.follows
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
    scene.admits.stroke_ok s k st ⦃ r => (r = true → StrokeOk s k.val st) ⦄ := by
  unfold scene.admits.stroke_ok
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
    scene.admits.refused_stroke s ⦃ r => (r = none → s.strokes.val.length ≤ 65536 ∧
      ∀ k st, s.strokes.val[k]? = some st → StrokeOk s k st) ⦄ := by
  have limit : scene.STROKE_LIMIT.val = 65536 := by simp [global_simps, scene.STROKE_LIMIT]
  unfold scene.admits.refused_stroke
  dsimp only
  split
  · simp [WP.spec_ok]
  have hlen : s.strokes.val.length ≤ 65536 := by scalar_tac
  unfold scene.admits.refused_stroke_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.strokes.val.length - i.val)
    (inv := fun i : Usize => ∀ k st, k < i.val → s.strokes.val[k]? = some st → StrokeOk s k st)
  · intro i hinv
    unfold scene.admits.refused_stroke_loop.body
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
    scene.admits.group_follows s k entry ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.groups.val[k.val - 1]? = some before → before.group.val < entry.group.val) ⦄ := by
  unfold scene.admits.group_follows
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
    scene.admits.group_kind_ok kind ⦃ r => (r = true →
      ∀ fg tg, kind = .Arrow fg tg → fg.val < 1024 ∧ tg.val < 1024) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.admits.group_kind_ok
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
    scene.admits.group_ok s k entry ⦃ r => (r = true → GroupOk s k.val entry) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.admits.group_ok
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
    scene.admits.refused_group s ⦃ r => (r = none → s.groups.val.length ≤ 1024 ∧
      ∀ k g, s.groups.val[k]? = some g → GroupOk s k g) ⦄ := by
  have limit : scene.GROUP_LIMIT.val = 1024 := by simp [global_simps, scene.GROUP_LIMIT]
  unfold scene.admits.refused_group
  dsimp only
  split
  · simp [WP.spec_ok]
  have hlen : s.groups.val.length ≤ 1024 := by scalar_tac
  unfold scene.admits.refused_group_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.groups.val.length - i.val)
    (inv := fun i : Usize => ∀ k g, k < i.val → s.groups.val[k]? = some g → GroupOk s k g)
  · intro i hinv
    unfold scene.admits.refused_group_loop.body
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

/-! ## Curves and outlines -/

theorem kind_ok_spec (kind : curve.CurveKind) :
    scene.admits.kind_ok kind ⦃ r => (r = true → match kind with
      | .Line => True
      | .Quad ctrl => PointInRange ctrl
      | .Cubic c1 c2 => PointInRange c1 ∧ PointInRange c2) ⦄ := by
  unfold scene.admits.kind_ok
  cases kind with
  | Line => simp [WP.spec_ok]
  | Quad ctrl => exact point_in_range_spec ctrl
  | Cubic c1 c2 =>
    apply WP.spec_bind (point_in_range_spec c1)
    intro b hb
    split
    · exact WP.spec_mono (point_in_range_spec c2) (fun r hr h => ⟨hb (by assumption), hr h⟩)
    · simp [WP.spec_ok]

theorem piece_ok_spec (piece : curve.CurvePiece) :
    scene.admits.piece_ok piece ⦃ r => (r = true → PieceAdmissible piece) ⦄ := by
  unfold scene.admits.piece_ok
  apply WP.spec_bind (point_in_range_spec piece.p0)
  intro b hb
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (point_in_range_spec piece.p3)
  intro b1 hb1
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (half_ok_spec piece.half)
  intro b2 hb2
  split
  swap
  · simp [WP.spec_ok]
  refine WP.spec_mono (kind_ok_spec piece.kind) (fun r hr h => ?_)
  exact ⟨hb (by assumption), hb1 (by assumption), (hb2 (by assumption)).1,
    (hb2 (by assumption)).2, hr h⟩

theorem bad_piece_spec (pieces : Slice curve.CurvePiece) :
    scene.admits.bad_piece pieces ⦃ r => (r = none →
      ∀ (k : Nat) piece, pieces.val[k]? = some piece → PieceAdmissible piece) ⦄ := by
  unfold scene.admits.bad_piece scene.admits.bad_piece_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => pieces.val.length - i.val)
    (inv := fun i : Usize => ∀ (k : Nat) p, k < i.val → pieces.val[k]? = some p → PieceAdmissible p)
  · intro i hinv
    unfold scene.admits.bad_piece_loop.body
    dsimp only
    split
    swap
    · have hge : pieces.val.length ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _
      exact all_below hinv hge
    have hi : i.val < pieces.val.length := by scalar_tac
    have hmax : pieces.val.length ≤ Usize.max := by scalar_tac
    have hget : pieces.val[i.val]? = some pieces.val[i.val] := List.getElem?_eq_getElem hi
    simp only [slice_get_eq, hget, Std.bind_ok]
    apply WP.spec_bind (piece_ok_spec pieces.val[i.val])
    intro b hb
    split
    · apply WP.spec_bind (sat_add_spec i 1#usize)
      intro k1 hk1
      have hn : k1.val = i.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨hn ▸ extend_below (P := fun _ x => PieceAdmissible x) hinv (fun x hx => ?_),
        by omega⟩
      cases hget.symm.trans hx
      exact hb (by assumption)
    · simp [WP.spec_ok]
  · intro k g h; simp at h

theorem end_ok_spec (s : scene.Scene) (i : Usize) :
    scene.admits.end_ok s i ⦃ r => (r = true → IsEnd s i.val) ⦄ := by
  unfold scene.admits.end_ok IsEnd
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases h : s.items.val[i.val]? with
  | none => simp [WP.spec_ok]
  | some it => cases hr : it.role <;> simp [WP.spec_ok, hr]

theorem curve_follows_spec (s : scene.Scene) (k item : Usize) :
    scene.admits.curve_follows s k item ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.curved.curves.val[k.val - 1]? = some before → before.item.val < item.val) ⦄ := by
  unfold scene.admits.curve_follows
  split
  · simp only [WP.spec_ok]
    intro _ before h0
    exact absurd (by scalar_tac : k.val = 0) h0
  · simp only [lift, Std.bind_ok, slice_get_eq, vec_deref_val]
    have hi : (core.num.Usize.saturating_sub k 1#usize).val = k.val - 1 := by
      rw [sat_sub_val]; rfl
    rw [hi]
    cases hb : s.curved.curves.val[k.val - 1]? with
    | none => simp [WP.spec_ok]
    | some before =>
      simp only [WP.spec_ok, decide_eq_true_eq]
      intro t b' _ h
      cases h
      scalar_tac

theorem shape_follows_spec (s : scene.Scene) (k item : Usize) :
    scene.admits.shape_follows s k item ⦃ r => (r = true → ∀ before, k.val ≠ 0 →
      s.curved.shapes.val[k.val - 1]? = some before → before.item.val < item.val) ⦄ := by
  unfold scene.admits.shape_follows
  split
  · simp only [WP.spec_ok]
    intro _ before h0
    exact absurd (by scalar_tac : k.val = 0) h0
  · simp only [lift, Std.bind_ok, slice_get_eq, vec_deref_val]
    have hi : (core.num.Usize.saturating_sub k 1#usize).val = k.val - 1 := by
      rw [sat_sub_val]; rfl
    rw [hi]
    cases hb : s.curved.shapes.val[k.val - 1]? with
    | none => simp [WP.spec_ok]
    | some before =>
      simp only [WP.spec_ok, decide_eq_true_eq]
      intro t b' _ h
      cases h
      scalar_tac

theorem head_ok_spec (head : Option scene.Head) (outer : geom.Rect) :
    scene.admits.head_ok head outer ⦃ r => (r = true → HeadOk outer head) ⦄ := by
  unfold scene.admits.head_ok HeadOk
  cases head with
  | none => simp [WP.spec_ok]
  | some h =>
    dsimp only
    apply WP.spec_bind (in_range_spec h.ink)
    intro b hb
    split
    swap
    · simp [WP.spec_ok]
    apply WP.spec_bind (ordered_spec h.ink)
    intro b1 hb1
    split
    swap
    · simp [WP.spec_ok]
    apply WP.spec_bind (contains_spec outer h.ink)
    intro b2 hb2
    split
    swap
    · simp [WP.spec_ok]
    refine WP.spec_mono (point_in_range_spec h.tip) (fun r hr t h' e => ?_)
    cases e
    exact ⟨hb.mp (by assumption), hb1.mp (by assumption), hb2.mp (by assumption), hr t⟩

theorem ink_within_spec (s : scene.Scene) (first «end» : Usize) (outer : geom.Rect) :
    scene.admits.ink_within s first «end» outer ⦃ r => (r = true →
      ∀ (n : Nat) piece, first.val ≤ n → n < «end».val → s.curved.pieces.val[n]? = some piece →
        curve.curve_in_rect piece outer = ok true) ⦄ := by
  unfold scene.admits.ink_within scene.admits.ink_within_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => «end».val - i.val)
    (inv := fun i : Usize => ∀ (n : Nat) piece, first.val ≤ n → n < i.val →
      s.curved.pieces.val[n]? = some piece → curve.curve_in_rect piece outer = ok true)
  · intro i hinv
    unfold scene.admits.ink_within_loop.body
    dsimp only
    split
    swap
    · have hge : «end».val ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _ n piece h1 h2 h3
      exact hinv n piece h1 (by omega) h3
    have hi : i.val < «end».val := by scalar_tac
    have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
      rw [sat_add_val]; scalar_tac
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok, lift]
    cases hget : s.curved.pieces.val[i.val]? with
    | none =>
      simp only [WP.spec_ok]
      refine ⟨fun n piece h1 h2 h3 => ?_, by omega⟩
      by_cases h : n = i.val
      · subst h; simp [hget] at h3
      · exact hinv n piece h1 (by omega) h3
    | some p =>
      dsimp only
      obtain ⟨b, hb, _⟩ := returns (curve_in_rect_total p outer)
      simp only [hb, Std.bind_ok]
      cases b with
      | false => simp [WP.spec_ok]
      | true =>
        simp only [WP.spec_ok, ite_true]
        refine ⟨fun n piece h1 h2 h3 => ?_, by omega⟩
        by_cases h : n = i.val
        · subst h; cases hget.symm.trans h3; exact hb
        · exact hinv n piece h1 (by omega) h3
  · intro n piece h1 h2; omega

theorem curve_ok_spec (s : scene.Scene) (k : Usize) (line : scene.Curve) :
    scene.admits.curve_ok s k line ⦃ r => (r = true → CurveOk s k.val line) ⦄ := by
  unfold scene.admits.curve_ok
  apply WP.spec_bind (end_ok_spec s line.«from»)
  intro b hb
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (end_ok_spec s line.to)
  intro b1 hb1
  split
  swap
  · simp [WP.spec_ok]
  split
  · simp [WP.spec_ok]
  rename_i nonzero
  apply WP.spec_bind (curve_follows_spec s k line.item)
  intro b2 hb2
  split
  swap
  · simp [WP.spec_ok]
  simp only [lift, Std.bind_ok]
  have added := core.num.checked_add_UScalar_bv_spec line.first line.count
  cases hend : Usize.checked_add line.first line.count with
  | none => simp [WP.spec_ok]
  | some far =>
    have hfar : far.val = line.first.val + line.count.val := by
      have h := added
      unfold Usize.checked_add at hend
      rw [hend] at h
      exact h.2.1
    dsimp only
    split
    · simp [WP.spec_ok]
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
    cases hit : s.items.val[line.item.val]? with
    | none => simp [WP.spec_ok]
    | some it =>
      dsimp only
      apply WP.spec_bind (role_eq_spec it.role .Curve)
      intro b3 hb3
      split
      swap
      · simp [WP.spec_ok]
      apply WP.spec_bind (head_ok_spec line.head it.rect)
      intro b4 hb4
      split
      swap
      · simp [WP.spec_ok]
      apply WP.spec_bind (head_ok_spec line.tail it.rect)
      intro b5 hb5
      split
      swap
      · simp [WP.spec_ok]
      refine WP.spec_mono (ink_within_spec s line.first far it.rect) (fun r hr t => ?_)
      exact ⟨hb (by assumption), hb1 (by assumption), by scalar_tac, by scalar_tac,
        ⟨it, hit, hb3.mp (by assumption), hb4 (by assumption), hb5 (by assumption),
          fun n piece h1 h2 h3 => hr t n piece h1 (by omega) h3⟩, hb2 (by assumption)⟩

theorem curve_items_spec (items : Slice scene.Item) :
    scene.admits.curve_items items ⦃ r => r.val = items.val.countP isCurveItem ⦄ := by
  unfold scene.admits.curve_items scene.admits.curve_items_loop
  have hmax : items.val.length ≤ Usize.max := by scalar_tac
  apply loop.spec_decr_nat
    (measure := fun p : Usize × Usize => items.val.length - p.2.val)
    (inv := fun p : Usize × Usize => p.2.val ≤ items.val.length ∧
      p.1.val = (items.val.take p.2.val).countP isCurveItem)
  · rintro ⟨found, i⟩ ⟨h1, h2⟩
    dsimp only at h1 h2 ⊢
    unfold scene.admits.curve_items_loop.body
    dsimp only
    split
    swap
    · have hge : items.val.length ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      rw [h2, List.take_of_length_le hge]
    have hi : i.val < items.val.length := by scalar_tac
    have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
      rw [sat_add_val]; scalar_tac
    have grow : items.val.take (i.val + 1) = items.val.take i.val ++ [items.val[i.val]] := by
      rw [List.take_add_one, List.getElem?_eq_getElem hi]; rfl
    have small : found.val ≤ i.val := by
      rw [h2]; exact le_trans List.countP_le_length (by simp)
    simp only [slice_get_eq, List.getElem?_eq_getElem hi, Std.bind_ok, lift]
    apply WP.spec_bind (Pₘ := fun f : Usize =>
      f.val = (items.val.take (i.val + 1)).countP isCurveItem)
    · apply WP.spec_bind (role_eq_spec _ .Curve)
      intro b hb
      split
      · have yes : isCurveItem items.val[i.val] = true := by
          unfold isCurveItem; rw [hb.mp (by assumption)]
        simp only [WP.spec_ok]
        rw [grow, List.countP_append, ← h2, sat_add_val]
        simp [yes]; scalar_tac
      · have no : isCurveItem items.val[i.val] = false := by
          unfold isCurveItem
          split
          · exact absurd (hb.mpr (by assumption)) (by assumption)
          · rfl
        simp only [WP.spec_ok]
        rw [grow, List.countP_append, ← h2]
        simp [no]
    · intro f hf
      simp only [WP.spec_ok]
      exact ⟨⟨by omega, by rw [next]; exact hf⟩, by omega⟩
  · simp

theorem refused_curve_spec (s : scene.Scene) :
    scene.admits.refused_curve s ⦃ r => (r = none →
      (∀ (k : Nat) line, s.curved.curves.val[k]? = some line → CurveOk s k line) ∧
      s.items.val.countP isCurveItem = s.curved.curves.val.length) ⦄ := by
  unfold scene.admits.refused_curve scene.admits.refused_curve_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.curved.curves.val.length - i.val)
    (inv := fun i : Usize => ∀ (k : Nat) g, k < i.val → s.curved.curves.val[k]? = some g →
      CurveOk s k g)
  · intro i hinv
    unfold scene.admits.refused_curve_loop.body
    dsimp only
    split
    swap
    · have hge : s.curved.curves.val.length ≤ i.val := by scalar_tac
      apply WP.spec_bind (curve_items_spec _)
      intro n hn
      rw [vec_deref_val] at hn
      split
      · simp [WP.spec_ok]
      · rename_i same
        simp only [WP.spec_ok]
        intro _
        refine ⟨all_below hinv hge, ?_⟩
        rw [← hn]
        simpa using same
    have hi : i.val < s.curved.curves.val.length := by scalar_tac
    have hmax : s.curved.curves.val.length ≤ Usize.max := by scalar_tac
    have hget : s.curved.curves.val[i.val]? = some s.curved.curves.val[i.val] :=
      List.getElem?_eq_getElem hi
    simp only [slice_get_eq, vec_deref_val, hget, Std.bind_ok]
    apply WP.spec_bind (curve_ok_spec s i s.curved.curves.val[i.val])
    intro b hb
    split
    · apply WP.spec_bind (sat_add_spec i 1#usize)
      intro k1 hk1
      have hn : k1.val = i.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨hn ▸ extend_below (P := fun k x => CurveOk s k x) hinv (fun x hx => ?_), by omega⟩
      cases hget.symm.trans hx
      exact hb (by assumption)
    · simp [WP.spec_ok]
  · intro k g h; simp at h

theorem normal_ok_spec (n : I32) :
    scene.admits.normal_ok n ⦃ r => (r = true → -65536 ≤ n.val ∧ n.val ≤ 65536) ⦄ := by
  have limit : shape.HALFPLANE_NORM_LIMIT.val = 65536 := by
    simp [global_simps, shape.HALFPLANE_NORM_LIMIT]
  unfold scene.admits.normal_ok
  split
  · simp [WP.spec_ok]
  · have hi := saturating_sub_val 0#i32 n
    unfold clamp at hi
    simp only [lift, Std.bind_ok, WP.spec_ok, decide_eq_true_eq]
    intro t
    constructor <;> scalar_tac

theorem port_ok_spec (port : shape.PortSpan) :
    scene.admits.port_ok port ⦃ r => (r = true → PortAdmissible port) ⦄ := by
  unfold scene.admits.port_ok
  apply WP.spec_bind (point_in_range_spec port.a)
  intro b hb
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (point_in_range_spec port.b)
  intro b1 hb1
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (normal_ok_spec port.nx)
  intro b2 hb2
  split
  swap
  · simp [WP.spec_ok]
  refine WP.spec_mono (normal_ok_spec port.ny) (fun r hr h => ?_)
  exact ⟨hb (by assumption), hb1 (by assumption), (hb2 (by assumption)).1,
    (hb2 (by assumption)).2, (hr h).1, (hr h).2⟩

theorem refused_port_spec (s : scene.Scene) :
    scene.admits.refused_port s ⦃ r => (r = none →
      ∀ (k : Nat) port, s.curved.ports.val[k]? = some port → PortAdmissible port) ⦄ := by
  unfold scene.admits.refused_port scene.admits.refused_port_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.curved.ports.val.length - i.val)
    (inv := fun i : Usize => ∀ (k : Nat) g, k < i.val → s.curved.ports.val[k]? = some g →
      PortAdmissible g)
  · intro i hinv
    unfold scene.admits.refused_port_loop.body
    dsimp only
    split
    swap
    · have hge : s.curved.ports.val.length ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _
      exact all_below hinv hge
    have hi : i.val < s.curved.ports.val.length := by scalar_tac
    have hmax : s.curved.ports.val.length ≤ Usize.max := by scalar_tac
    have hget : s.curved.ports.val[i.val]? = some s.curved.ports.val[i.val] :=
      List.getElem?_eq_getElem hi
    simp only [slice_get_eq, vec_deref_val, hget, Std.bind_ok]
    apply WP.spec_bind (port_ok_spec s.curved.ports.val[i.val])
    intro b hb
    split
    · apply WP.spec_bind (sat_add_spec i 1#usize)
      intro k1 hk1
      have hn : k1.val = i.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨hn ▸ extend_below (P := fun _ x => PortAdmissible x) hinv (fun x hx => ?_),
        by omega⟩
      cases hget.symm.trans hx
      exact hb (by assumption)
    · simp [WP.spec_ok]
  · intro k g h; simp at h

theorem run_within_spec (first count limit : Usize) :
    scene.admits.run_within first count limit ⦃ r => (r = true →
      first.val + count.val ≤ limit.val) ⦄ := by
  unfold scene.admits.run_within
  simp only [lift, Std.bind_ok]
  have added := core.num.checked_add_UScalar_bv_spec first count
  cases hend : Usize.checked_add first count with
  | none => simp [WP.spec_ok]
  | some far =>
    have hfar : far.val = first.val + count.val := by
      have h := added
      unfold Usize.checked_add at hend
      rw [hend] at h
      exact h.2.1
    simp only [WP.spec_ok, decide_eq_true_eq]
    intro t
    scalar_tac

theorem shape_ok_spec (s : scene.Scene) (k : Usize) (outline : scene.Shape) :
    scene.admits.shape_ok s k outline ⦃ r => (r = true → ShapeOk s k.val outline) ⦄ := by
  unfold scene.admits.shape_ok
  apply WP.spec_bind (is_box_spec s outline.item)
  intro b hb
  split
  swap
  · simp [WP.spec_ok]
  apply WP.spec_bind (shape_follows_spec s k outline.item)
  intro b1 hb1
  split
  swap
  · simp [WP.spec_ok]
  split
  swap
  · simp [WP.spec_ok]
  rename_i hzero
  dsimp only
  apply WP.spec_bind (run_within_spec _ _ _)
  intro b2 hb2
  split
  swap
  · simp [WP.spec_ok]
  refine WP.spec_mono (run_within_spec _ _ _) (fun r hr h => ?_)
  have h2 := hb2 (by assumption)
  have h3 := hr h
  exact ⟨hb (by assumption), by scalar_tac, by simpa using h2, by simpa using h3,
    hb1 (by assumption)⟩

theorem refused_shape_spec (s : scene.Scene) :
    scene.admits.refused_shape s ⦃ r => (r = none →
      ∀ (k : Nat) outline, s.curved.shapes.val[k]? = some outline → ShapeOk s k outline) ⦄ := by
  unfold scene.admits.refused_shape scene.admits.refused_shape_loop
  apply loop.spec_decr_nat
    (measure := fun i : Usize => s.curved.shapes.val.length - i.val)
    (inv := fun i : Usize => ∀ (k : Nat) g, k < i.val → s.curved.shapes.val[k]? = some g →
      ShapeOk s k g)
  · intro i hinv
    unfold scene.admits.refused_shape_loop.body
    dsimp only
    split
    swap
    · have hge : s.curved.shapes.val.length ≤ i.val := by scalar_tac
      simp only [WP.spec_ok]
      intro _
      exact all_below hinv hge
    have hi : i.val < s.curved.shapes.val.length := by scalar_tac
    have hmax : s.curved.shapes.val.length ≤ Usize.max := by scalar_tac
    have hget : s.curved.shapes.val[i.val]? = some s.curved.shapes.val[i.val] :=
      List.getElem?_eq_getElem hi
    simp only [slice_get_eq, vec_deref_val, hget, Std.bind_ok]
    apply WP.spec_bind (shape_ok_spec s i s.curved.shapes.val[i.val])
    intro b hb
    split
    · apply WP.spec_bind (sat_add_spec i 1#usize)
      intro k1 hk1
      have hn : k1.val = i.val + 1 := by scalar_tac
      simp only [WP.spec_ok]
      refine ⟨hn ▸ extend_below (P := fun k x => ShapeOk s k x) hinv (fun x hx => ?_), by omega⟩
      cases hget.symm.trans hx
      exact hb (by assumption)
    · simp [WP.spec_ok]
  · intro k g h; simp at h

theorem too_many_pieces_spec (c : scene.Curved) :
    scene.admits.too_many_pieces c ⦃ r => (r = false →
      c.curves.val.length ≤ 1024 ∧ c.pieces.val.length ≤ 65536 ∧ c.shapes.val.length ≤ 4096 ∧
      c.boundaries.val.length ≤ 65536 ∧ c.ports.val.length ≤ 65536) ⦄ := by
  have l1 : scene.CURVE_LIMIT.val = 1024 := by simp [global_simps, scene.CURVE_LIMIT]
  have l2 : scene.PIECE_LIMIT.val = 65536 := by simp [global_simps, scene.PIECE_LIMIT]
  have l3 : scene.ITEM_LIMIT.val = 4096 := by simp [global_simps, scene.ITEM_LIMIT]
  unfold scene.admits.too_many_pieces
  dsimp only
  repeat' split
  all_goals simp only [WP.spec_ok]
  all_goals intro h
  all_goals first
    | (have h' := of_decide_eq_false h
       exact ⟨by scalar_tac, by scalar_tac, by scalar_tac, by scalar_tac, by scalar_tac⟩)
    | cases h

theorem refused_curved_spec (s : scene.Scene) :
    scene.admits.refused_curved s ⦃ r => (r = none → CurvedOk s) ⦄ := by
  unfold scene.admits.refused_curved
  apply WP.spec_bind (too_many_pieces_spec s.curved)
  intro b hb
  split
  · simp [WP.spec_ok]
  obtain ⟨n1, n2, n3, n4, n5⟩ := hb (by simpa using (by assumption : ¬b = true))
  dsimp only
  apply WP.spec_bind (bad_piece_spec _)
  intro o ho
  cases o with
  | some _ => simp [WP.spec_ok]
  | none =>
    dsimp only
    apply WP.spec_bind (refused_curve_spec s)
    intro o1 ho1
    cases o1 with
    | some _ => simp [WP.spec_ok]
    | none =>
      dsimp only
      apply WP.spec_bind (bad_piece_spec _)
      intro o2 ho2
      cases o2 with
      | some _ => simp [WP.spec_ok]
      | none =>
        dsimp only
        apply WP.spec_bind (refused_port_spec s)
        intro o3 ho3
        cases o3 with
        | some _ => simp [WP.spec_ok]
        | none =>
          refine WP.spec_mono (refused_shape_spec s) (fun r hr t => ?_)
          have p1 := ho rfl
          have p2 := ho2 rfl
          rw [vec_deref_val] at p1 p2
          exact ⟨n1, n2, n3, n4, n5, p1, (ho1 rfl).1, p2, ho3 rfl, hr t, (ho1 rfl).2⟩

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
  have h7 := refused_curved_spec
  step*
  have hc := b_post (by assumption)
  exact ⟨by scalar_tac, by scalar_tac, by scalar_tac, hc.1, hc.2.1, hc.2.2.1, hc.2.2.2,
    o_post (by assumption), o1_post (by assumption), o2_post (by assumption),
    (o3_post (by assumption)).1, (o3_post (by assumption)).2,
    (o4_post (by assumption)).1, (o4_post (by assumption)).2, r_post (by assumption)⟩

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
