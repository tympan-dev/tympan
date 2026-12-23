import Proofs.Check

/-!
# The rules about routes

What G006 to G009 forbid, stated over items and edges without reference to the code, and that
each rule reports all of it. The sections follow one pattern: the predicates the rule asks
(each exactly), the pair, the inner pass, the outer pass.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## What the rules talk about -/

def HasArea (r : geom.Rect) : Prop := r.x0.val < r.x1.val ∧ r.y0.val < r.y1.val

/-- Both have area and less than `least` lies between them on both axes. -/
def Nearer (least : Int) (a b : geom.Rect) : Prop := HasArea a ∧ HasArea b ∧ Close least a b

/-- Wider than it is high, with some height: a segment that runs across. -/
def Across (r : geom.Rect) : Prop :=
  0 < r.y1.val - r.y0.val ∧ r.y1.val - r.y0.val < r.x1.val - r.x0.val

/-- Higher than it is wide, with some width: a segment that runs down. -/
def Down (r : geom.Rect) : Prop :=
  0 < r.x1.val - r.x0.val ∧ r.x1.val - r.x0.val < r.y1.val - r.y0.val

/-- An across segment and a down segment of one width meet in the square of that width, at an
end of each. -/
def Cornered (a d : geom.Rect) : Prop :=
  Across a ∧ Down d ∧ d.x1.val - d.x0.val = a.y1.val - a.y0.val ∧
  max a.x0.val d.x0.val < min a.x1.val d.x1.val ∧
  max a.y0.val d.y0.val < min a.y1.val d.y1.val ∧
  min a.x1.val d.x1.val - max a.x0.val d.x0.val = a.y1.val - a.y0.val ∧
  min a.y1.val d.y1.val - max a.y0.val d.y0.val = a.y1.val - a.y0.val ∧
  (max a.x0.val d.x0.val = a.x0.val ∨ min a.x1.val d.x1.val = a.x1.val) ∧
  (max a.y0.val d.y0.val = d.y0.val ∨ min a.y1.val d.y1.val = d.y1.val)

/-- Two segments join at a corner. -/
def Joins (a b : geom.Rect) : Prop := Cornered a b ∨ Cornered b a

/-- The line from `low` to `high` goes at least `by'` past both `lo` and `hi`. -/
def GoesPast (low high lo hi by' : Int) : Prop := by' ≤ lo - low ∧ by' ≤ high - hi

def CrossesOver (a d : geom.Rect) : Prop :=
  Across a ∧ Down d ∧ GoesPast a.x0.val a.x1.val d.x0.val d.x1.val (a.y1.val - a.y0.val) ∧
  GoesPast d.y0.val d.y1.val a.y0.val a.y1.val (d.x1.val - d.x0.val)

/-- Two segments that cross, each going a stroke past the other on both sides. -/
def Crossing (a b : scene.Item) : Prop :=
  a.role = .Segment ∧ b.role = .Segment ∧ (CrossesOver a.rect b.rect ∨ CrossesOver b.rect a.rect)

def Painted (it : scene.Item) : Prop := it.role = .Segment ∨ it.role = .Mark

/-- The edge an item belongs to. -/
def edgeOf (s : scene.Scene) (it : scene.Item) : Option scene.Edge :=
  it.edge.bind (fun e => s.edges.val[e.val]?)

/-- Two items of edges that share a trunk and an end. -/
def SharedTrunk (s : scene.Scene) (a b : scene.Item) : Prop :=
  ∃ first second, edgeOf s a = some first ∧ edgeOf s b = some second ∧
    (∃ t, first.trunk = some t ∧ second.trunk = some t) ∧
    (first.«from» = second.«from» ∨ first.to = second.to)

/-- Box `j` holds an end of the edge. -/
def HoldsEnd (s : scene.Scene) (j : Nat) (edge : scene.Edge) : Prop :=
  Anc s j edge.«from».val ∨ Anc s j edge.to.val

def lastOf (edge : scene.Edge) : Nat := edge.first.val + edge.count.val - 1

/-- The box a segment or mark is joined to, and so may touch. -/
def JoinedTo (i : Nat) (role : scene.Role) (edge : scene.Edge) (j : Nat) : Prop :=
  (role = .Segment ∧ ((i = edge.first.val ∧ j = edge.«from».val) ∨
    (i = lastOf edge ∧ j = edge.to.val))) ∨
  (role = .Mark ∧ (j = edge.«from».val ∨ j = edge.to.val))

/-- The four sides of a box's border: what is outside its slot, side by side. -/
def topOf (outer inner : geom.Rect) : geom.Rect := { outer with y1 := inner.y0 }
def bottomOf (outer inner : geom.Rect) : geom.Rect := { outer with y0 := inner.y1 }
def leftOf (outer inner : geom.Rect) : geom.Rect := { outer with x1 := inner.x0 }
def rightOf (outer inner : geom.Rect) : geom.Rect := { outer with x0 := inner.x1 }

/-- `side` is a side of the border that runs the way the segment does. -/
def RunningSide (segment outer inner side : geom.Rect) : Prop :=
  (segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val ∧
    (side = topOf outer inner ∨ side = bottomOf outer inner)) ∨
  (segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val ∧
    (side = leftOf outer inner ∨ side = rightOf outer inner))

def transposedRect (r : geom.Rect) : geom.Rect := { x0 := r.y0, y0 := r.x0, x1 := r.y1, y1 := r.x1 }

/-- The low (or high) end of an across segment is on a side of the box, within its height: on
the outer side, or, where the box holds the other end too, on the inner side. -/
def AcrossEndOn (seg : geom.Rect) (low : Bool) (box : geom.Rect) (inside : Prop) : Prop :=
  box.x0.val < box.x1.val ∧ box.y0.val ≤ seg.y0.val ∧ seg.y1.val ≤ box.y1.val ∧
  ((if low then seg.x0.val else seg.x1.val) = (if low then box.x1.val else box.x0.val) ∨
    (inside ∧ (if low then seg.x0.val else seg.x1.val) =
      (if low then box.x0.val else box.x1.val)))

def EndOn (seg : geom.Rect) (low : Bool) (box : geom.Rect) (inside : Prop) : Prop :=
  (Across seg ∧ AcrossEndOn seg low box inside) ∨
  (Down seg ∧ AcrossEndOn (transposedRect seg) low (transposedRect box) inside)

/-- The end of `seg` is where `other` turns off it. -/
def ContinuedAt (seg : geom.Rect) (low : Bool) (other : geom.Rect) : Prop :=
  Joins seg other ∧
  ((Across seg ∧ (if low then other.x0.val = seg.x0.val else other.x1.val = seg.x1.val)) ∨
   (Down seg ∧ (if low then other.y0.val = seg.y0.val else other.y1.val = seg.y1.val)))

/-- Some end of `seg` is on the box and is not where the neighbouring segment turns off. -/
def FreeEndOn (seg : geom.Rect) (neighbour : Option geom.Rect) (box : geom.Rect)
    (inside : Prop) : Prop :=
  ∃ low, EndOn seg low box inside ∧ ∀ other, neighbour = some other → ¬ContinuedAt seg low other

def rectAt (s : scene.Scene) (i : Nat) : Option geom.Rect := (s.items.val[i]?).map (·.rect)

/-- The segment reaches the box its edge comes from. -/
def StartsAt (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ box, rectAt s edge.«from».val = some box ∧
    FreeEndOn seg (if 1 < edge.count.val then rectAt s (edge.first.val + 1) else none) box
      (Anc s edge.«from».val edge.to.val)

/-- One segment with one end on each of the two boxes. -/
def SpansBoth (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) (target : geom.Rect) : Prop :=
  ∃ box, rectAt s edge.«from».val = some box ∧ ∃ low,
    EndOn seg low box (Anc s edge.«from».val edge.to.val) ∧
    EndOn seg (!low) target (Anc s edge.to.val edge.«from».val)

/-- The segment reaches the box its edge goes to; a single segment that starts on the first box
must do so at its other end. -/
def EndsAt (s : scene.Scene) (seg : geom.Rect) (edge : scene.Edge) : Prop :=
  ∃ target, rectAt s edge.to.val = some target ∧
    (1 < edge.count.val →
      FreeEndOn seg (rectAt s (lastOf edge - 1)) target (Anc s edge.to.val edge.«from».val)) ∧
    (¬1 < edge.count.val →
      (StartsAt s seg edge → SpansBoth s seg edge target) ∧
      (¬StartsAt s seg edge → FreeEndOn seg none target (Anc s edge.to.val edge.«from».val)))

/-! ### The violations -/

/-- G006: a segment or mark is too near a box that holds neither end of its edge, or a segment
runs along the border of one that does. -/
def ThroughBox (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it edge other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    edgeOf s it = some edge ∧ other.role = .Box ∧ v = (.EdgeThroughBox, i, some j) ∧
    ((¬HoldsEnd s j edge ∧
        ∀ least : Int, (JoinedTo i it.role edge j → least = 0) →
          (¬JoinedTo i it.role edge j → least = 1024) → Nearer least it.rect other.rect) ∨
      (HoldsEnd s j edge ∧ it.role = .Segment ∧
        ∃ side, RunningSide it.rect other.rect other.slot side ∧ Nearer 1024 it.rect side))

/-- G007: segments or marks of two edges are too near, and are neither a crossing nor a shared
trunk. -/
def Overlapping (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, i < j ∧ s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    Painted other ∧ other.edge ≠ it.edge ∧ ¬SharedTrunk s it other ∧ ¬Crossing it other ∧
    v = (.EdgeOverlap, i, some j) ∧ Nearer 1024 it.rect other.rect

/-- G008: a segment or mark is too near a label's room. -/
def OverLabel (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧ Painted it ∧
    other.role = .Label ∧ v = (.EdgeOverLabel, i, some j) ∧ Nearer 1024 it.rect (roomOf other)

/-- G009, about segment `i` and item `j`. -/
def BrokenAt (s : scene.Scene) (i j : Nat) (v : Subject) : Prop :=
  ∃ it edge other, s.items.val[i]? = some it ∧ s.items.val[j]? = some other ∧
    it.role = .Segment ∧ edgeOf s it = some edge ∧ v = (.RouteBroken, i, some j) ∧
    ((other.role = .Segment ∧ other.edge = it.edge ∧
        ((j = i + 1 ∧ ¬Joins it.rect other.rect) ∨ (i + 1 < j ∧ Meet it.rect other.rect))) ∨
      (other.role = .Box ∧
        ((i = edge.first.val ∧ j = edge.«from».val ∧ ¬StartsAt s it.rect edge) ∨
          (i = lastOf edge ∧ j = edge.to.val ∧ ¬EndsAt s it.rect edge))))

/-- G009: a mark that meets no segment of its edge. -/
def Hanging (s : scene.Scene) (i : Nat) (v : Subject) : Prop :=
  ∃ it edge, s.items.val[i]? = some it ∧ it.role = .Mark ∧ edgeOf s it = some edge ∧
    v = (.RouteBroken, i, none) ∧
    ∀ k segment, edge.first.val ≤ k → k < edge.first.val + edge.count.val →
      s.items.val[k]? = some segment → ¬Meet it.rect segment.rect

/-- Everything the rules about routes forbid. -/
def ViolatesRoute (s : scene.Scene) (v : Subject) : Prop :=
  (∃ i j, ThroughBox s i j v) ∨ (∃ i j, Overlapping s i j v) ∨ (∃ i j, OverLabel s i j v) ∨
  (∃ i j, BrokenAt s i j v) ∨ (∃ i, Hanging s i v)

/-! ## Shared predicates -/

/-! The shapes `&&` and `||` translate into. -/

theorem decide_spec (c : Prop) [Decidable c] :
    (ok (decide c) : Result Bool) ⦃ b => (b = true ↔ c) ⦄ := by
  simp [WP.spec_ok]

theorem and_spec (c : Prop) [Decidable c] (m : Result Bool) (q : Prop)
    (h : c → m ⦃ b => (b = true ↔ q) ⦄) :
    (if c then m else ok false) ⦃ b => (b = true ↔ c ∧ q) ⦄ := by
  split
  · rename_i t
    exact WP.spec_mono (h t) (fun b hb => by simp [hb, t])
  · rename_i t
    simp [WP.spec_ok, t]

theorem or_spec (c : Prop) [Decidable c] (m : Result Bool) (q : Prop)
    (h : ¬c → m ⦃ b => (b = true ↔ q) ⦄) :
    (if c then ok true else m) ⦃ b => (b = true ↔ c ∨ q) ⦄ := by
  split
  · rename_i t
    simp [WP.spec_ok, t]
  · rename_i t
    exact WP.spec_mono (h t) (fun b hb => by simp [hb, t])

theorem has_area_spec (r : geom.Rect) :
    route.has_area r ⦃ b => (b = true ↔ HasArea r) ⦄ := by
  unfold route.has_area HasArea
  apply WP.spec_bind (width_spec r)
  intro w hw
  split
  · apply WP.spec_bind (height_spec r)
    intro h hh
    simp only [WP.spec_ok, decide_eq_true_eq]
    unfold clamp at hw hh
    have : 0 < w.val := by scalar_tac
    constructor
    · intro t
      have : 0 < h.val := by scalar_tac
      omega
    · intro t
      have : 0 < h.val := by omega
      scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    unfold clamp at hw
    have : w.val ≤ 0 := by scalar_tac
    omega

theorem ink_gap_val : INK_GAP.val = 1024 := by
  simp [global_simps, INK_GAP, SUBUNITS_PER_UNIT]

theorem require_clear_spec (rule : scene.Rule) (least : I32) (i j : Usize) (a b : geom.Rect)
    (ha : InRange a) (hb : InRange b)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_clear rule least i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (rule, i.val, some j.val) ∧ Nearer least.val a b) ⦄ := by
  unfold route.require_clear Nearer Close
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  obtain ⟨m, hm, hm'⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, hn'⟩ := returns (has_area_spec b)
  have not_needed : (m = false ∨ n = false ∨ ¬gx < least ∨ ¬gy < least) →
      Appends out.val out.val 1 (fun v => v = (rule, i.val, some j.val) ∧ HasArea a ∧ HasArea b ∧
        max (b.x0.val - a.x1.val) (a.x0.val - b.x1.val) < least.val ∧
        max (b.y0.val - a.y1.val) (a.y0.val - b.y1.val) < least.val) := by
    intro h
    refine Appends.refl (fun v ⟨_, p, q, x, y⟩ => ?_)
    rcases h with h | h | h | h
    · rw [hm'.mpr p] at h; cases h
    · rw [hn'.mpr q] at h; cases h
    · exact h (by scalar_tac)
    · exact h (by scalar_tac)
  simp only [hm, hn, Std.bind_ok, lift]
  cases m with
  | false => exact (WP.spec_ok _).mpr (not_needed (Or.inl rfl))
  | true =>
    cases n with
    | false => exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inl rfl)))
    | true =>
      simp only [ite_true]
      split
      swap
      · exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inr (Or.inl (by assumption)))))
      split
      swap
      · exact (WP.spec_ok _).mpr (not_needed (Or.inr (Or.inr (Or.inr (by assumption)))))
      apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
      intro r hr
      rw [hr]
      refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
      rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

theorem intersection_value (a b : geom.Rect) :
    geom.intersection a b ⦃ o =>
      (o = none ↔ ¬(max a.x0.val b.x0.val < min a.x1.val b.x1.val ∧
        max a.y0.val b.y0.val < min a.y1.val b.y1.val)) ∧
      ∀ c, o = some c → c.x0.val = max a.x0.val b.x0.val ∧ c.y0.val = max a.y0.val b.y0.val ∧
        c.x1.val = min a.x1.val b.x1.val ∧ c.y1.val = min a.y1.val b.y1.val ⦄ := by
  unfold geom.intersection
  have hg := greater_spec
  have hl := lesser_spec
  step*
  all_goals simp_all <;> scalar_tac

theorem require_disjoint_spec (rule : scene.Rule) (i j : Usize) (a b : geom.Rect)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.require_disjoint rule i j a b out ⦃ r => Appends out.val r.val 1
      (fun v => v = (rule, i.val, some j.val) ∧ Meet a b) ⦄ := by
  unfold route.require_disjoint
  apply WP.spec_bind (intersection_spec a b)
  intro o ho
  cases o with
  | none => exact (WP.spec_ok _).mpr (Appends.refl (fun _ h => ho h.2))
  | some c =>
    apply WP.spec_bind (width_spec c)
    intro dx _
    apply WP.spec_bind (height_spec c)
    intro dy _
    apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
    intro r hr
    rw [hr]
    refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
    rw [hv.1]; exact ⟨rfl, rfl, rfl⟩

theorem axis_spec (r : geom.Rect) (h : InRange r) :
    route.axis r ⦃ o => (o = some .Across ↔ Across r) ∧ (o = some .Down ↔ Down r) ⦄ := by
  unfold route.axis Across Down
  apply WP.spec_bind (width_exact r h)
  intro w hw
  apply WP.spec_bind (height_exact r h)
  intro ht hh
  repeat' split
  all_goals simp only [WP.spec_ok, reduceCtorEq, Option.some.injEq, false_iff, true_iff,
    iff_true, iff_false]
  all_goals constructor
  all_goals scalar_tac

theorem painted_spec (role : scene.Role) :
    route.is_painted_route role ⦃ b => (b = true ↔ role = .Segment ∨ role = .Mark) ⦄ := by
  unfold route.is_painted_route
  cases role <;> simp [WP.spec_ok]

theorem edge_of_spec (s : scene.Scene) (it : scene.Item) :
    route.edge_of s it ⦃ o => o = edgeOf s it ⦄ := by
  unfold route.edge_of edgeOf
  cases it.edge with
  | none => simp [WP.spec_ok]
  | some e =>
    simp only [slice_get_eq, Std.bind_ok, vec_deref_val, Option.bind_some]
    cases s.edges.val[e.val]? <;> simp [WP.spec_ok]

theorem same_index_iff (a b : Option Usize) :
    scene.same_index a b ⦃ r => (r = true ↔ a = b) ⦄ := same_index_spec a b

theorem last_of_spec (s : scene.Scene) (edge : scene.Edge)
    (h : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.last_of edge ⦃ r => r.val = lastOf edge ⦄ := by
  unfold route.last_of lastOf
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  simp only [lift, Std.bind_ok, WP.spec_ok]
  rw [sat_sub_val, sat_add_val]
  have : (1#usize).val = 1 := by simp
  omega

/-! ## G006 -/

theorem near_spec (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    route.near a b ⦃ r => (r = true ↔ Nearer 1024 a b) ⦄ := by
  unfold route.near Nearer Close
  obtain ⟨m, hm, hm'⟩ := returns (has_area_spec a)
  obtain ⟨n, hn, hn'⟩ := returns (has_area_spec b)
  simp only [hm, hn, Std.bind_ok, ← hm', ← hn']
  cases m with
  | false => simp [WP.spec_ok]
  | true =>
    cases n with
    | false => simp [WP.spec_ok]
    | true =>
      simp only [ite_true, true_and]
      apply WP.spec_bind (gap_x_exact a b ha hb)
      intro gx hgx
      split
      · apply WP.spec_bind (gap_y_exact a b ha hb)
        intro gy hgy
        have g := ink_gap_val
        simp only [WP.spec_ok, decide_eq_true_eq]
        constructor
        · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
        · intro t; scalar_tac
      · have g := ink_gap_val
        simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
        intro t
        exfalso
        scalar_tac

/-- What `run_along` answers: nothing only if no side that runs the segment's way is near, and
otherwise a side that is. -/
def RunsAlong (segment outer inner : geom.Rect) (o : Option geom.Rect) : Prop :=
  match o with
  | none => ∀ side, RunningSide segment outer inner side → ¬Nearer 1024 segment side
  | some side => Nearer 1024 segment side ∧ InRange side ∧ RunningSide segment outer inner side

theorem run_along_spec (segment outer inner : geom.Rect) (hs : InRange segment)
    (ho : InRange outer) (hi : InRange inner) :
    route.run_along segment outer inner ⦃ o => RunsAlong segment outer inner o ⦄ := by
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
  unfold topOf at h1 k1 top
  unfold bottomOf at h2 k2 bottom
  unfold leftOf at h3 k3 left
  unfold rightOf at h4 k4 right
  have across : (w ≥ h) ↔
      segment.y1.val - segment.y0.val ≤ segment.x1.val - segment.x0.val := by
    constructor <;> intro t <;> scalar_tac
  have upright : (h ≥ w) ↔
      segment.x1.val - segment.x0.val ≤ segment.y1.val - segment.y0.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [h1, h2, h3, h4, Std.bind_ok, across, upright]
  repeat' split
  all_goals simp only [WP.spec_ok, RunsAlong, RunningSide, topOf, bottomOf, leftOf, rightOf]
  all_goals first
    | (refine ⟨?_, ?_, ?_⟩
       · simp_all
       · assumption
       · simp_all)
    | (rintro side (⟨a, rfl | rfl⟩ | ⟨a, rfl | rfl⟩) <;> simp_all)

theorem holds_an_end_spec (s : scene.Scene) (hs : ParentsEarlier s) (j : Usize)
    (edge : scene.Edge) :
    route.holds_an_end s j edge ⦃ r => (r = true ↔ HoldsEnd s j.val edge) ⦄ := by
  unfold route.holds_an_end HoldsEnd
  obtain ⟨x, hx, hx'⟩ := returns (is_ancestor_spec s hs j edge.«from»)
  obtain ⟨y, hy, hy'⟩ := returns (is_ancestor_spec s hs j edge.to)
  simp only [hx, hy, Std.bind_ok, ← hx', ← hy']
  cases x <;> simp [WP.spec_ok]

theorem least_from_box_spec (s : scene.Scene) (i : Usize) (role : scene.Role)
    (edge : scene.Edge) (j : Usize) (h : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.least_from_box i role edge j ⦃ r =>
      (JoinedTo i.val role edge j.val → r.val = 0) ∧
      (¬JoinedTo i.val role edge j.val → r.val = 1024) ⦄ := by
  have g := ink_gap_val
  have finish : ∀ (joined : Bool), (joined = true ↔ JoinedTo i.val role edge j.val) →
      (if joined then ok 0#i32 else ok INK_GAP : Result I32) ⦃ r =>
        (JoinedTo i.val role edge j.val → r.val = 0) ∧
        (¬JoinedTo i.val role edge j.val → r.val = 1024) ⦄ := by
    intro joined hj
    cases joined with
    | true =>
      simp only [ite_true, WP.spec_ok]
      exact ⟨fun _ => rfl, fun n => absurd (hj.mp rfl) n⟩
    | false =>
      simp only [Bool.false_eq_true, ite_false, WP.spec_ok]
      exact ⟨fun t => absurd (hj.mpr t) (by simp), fun _ => g⟩
  unfold route.least_from_box
  cases role <;> dsimp only <;> (try simp only [Std.bind_ok])
  case Box => exact finish false (by simp [JoinedTo])
  case Label => exact finish false (by simp [JoinedTo])
  case Segment =>
    have : route.either_end i edge j ⦃ b => (b = true ↔
        JoinedTo i.val .Segment edge j.val) ⦄ := by
      unfold route.either_end JoinedTo
      obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge h)
      have a : (i = edge.first) ↔ i.val = edge.first.val := by
        constructor <;> intro t <;> scalar_tac
      have b : (j = edge.«from») ↔ j.val = edge.«from».val := by
        constructor <;> intro t <;> scalar_tac
      have c : (i = l) ↔ i.val = lastOf edge := by
        rw [← hl']; constructor <;> intro t <;> scalar_tac
      have d : (j = edge.to) ↔ j.val = edge.to.val := by
        constructor <;> intro t <;> scalar_tac
      simp only [hl, Std.bind_ok, a, c]
      repeat' split
      all_goals simp_all [WP.spec_ok]
      all_goals split <;> simp_all [WP.spec_ok]
    apply WP.spec_bind this
    exact finish
  case Mark =>
    have : route.either_index j edge.«from» j edge.to ⦃ b => (b = true ↔
        JoinedTo i.val .Mark edge j.val) ⦄ := by
      unfold route.either_index JoinedTo
      have b : (j = edge.«from») ↔ j.val = edge.«from».val := by
        constructor <;> intro t <;> scalar_tac
      have d : (j = edge.to) ↔ j.val = edge.to.val := by
        constructor <;> intro t <;> scalar_tac
      split <;> simp_all [WP.spec_ok]
    apply WP.spec_bind this
    exact finish

theorem box_met_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (j : Usize) (other : scene.Item)
    (hother : s.items.val[j.val]? = some other) (hbox : other.role = .Box)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.box_met s (i, item) edge (j, other) out
      ⦃ r => Appends out.val r.val 1 (ThroughBox s i.val j.val) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have rr := (w.items _ _ hother).rectInRange
  have rs := (w.items _ _ hother).slotInRange
  have inRun : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  have open_ : ∀ v, ThroughBox s i.val j.val v → v = (.EdgeThroughBox, i.val, some j.val) ∧
      ((¬HoldsEnd s j.val edge ∧
          ∀ least : Int, (JoinedTo i.val item.role edge j.val → least = 0) →
            (¬JoinedTo i.val item.role edge j.val → least = 1024) →
            Nearer least item.rect other.rect) ∨
        (HoldsEnd s j.val edge ∧ item.role = .Segment ∧
          ∃ side, RunningSide item.rect other.rect other.slot side ∧
            Nearer 1024 item.rect side)) := by
    rintro v ⟨it', edge', other', h1, h2, _, h4, _, hv, h⟩
    cases hit.symm.trans h1
    cases hother.symm.trans h2
    cases hedge.symm.trans h4
    exact ⟨hv, h⟩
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
    ⦃ r => Appends out.val r.val 1 (ThroughBox s i.val j.val) ⦄
  simp only [hx, Std.bind_ok]
  split
  · have holds : HoldsEnd s j.val edge := hx'.mp (by assumption)
    simp only [hy, Std.bind_ok]
    split
    · have seg : item.role = .Segment := hy'.mp (by assumption)
      apply WP.spec_bind (run_along_spec item.rect other.rect other.slot ri rr rs)
      intro o ho
      cases o with
      | none =>
        refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
        rcases (open_ v hv).2 with ⟨h, _⟩ | ⟨_, _, side, hside, near⟩
        · exact h holds
        · exact ho side hside near
      | some side =>
        obtain ⟨near, inrange, _⟩ := ho
        refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri inrange out room)
          (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
        exact ⟨(open_ v hv).1, by rw [ink_gap_val]; exact near⟩
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
      rcases (open_ v hv).2 with ⟨h, _⟩ | ⟨_, seg, _⟩
      · exact h holds
      · exact absurd (hy'.mpr seg) (by assumption)
  · have none : ¬HoldsEnd s j.val edge := fun h => absurd (hx'.mpr h) (by assumption)
    apply WP.spec_bind (least_from_box_spec s i item.role edge j inRun)
    intro least hl
    refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri rr out room)
      (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
    obtain ⟨e, h⟩ := open_ v hv
    rcases h with ⟨_, h⟩ | ⟨h, _⟩
    · exact ⟨e, h least.val hl.1 hl.2⟩
    · exact absurd h none

theorem boxes_met_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (edge : scene.Edge) (hedge : edgeOf s item = some edge) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.boxes_met s i item edge out
      ⦃ r => Appends out.val r.val s.items.val.length
        (fun v => ∃ j, ThroughBox s i.val j v) ⦄ := by
  unfold route.boxes_met route.boxes_met_loop
  refine WP.spec_mono (scan_spec (route.boxes_met_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (ThroughBox s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.boxes_met_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Box)
    simp only [hb, Std.bind_ok]
    split
    · exact box_met_spec s w hs i item hit painted edge hedge j other hother
        (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, _, y, _, hy, _, _, hr, _⟩ => ?_))
      cases hother.symm.trans hy
      exact absurd (hb'.mpr hr) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem edge_through_box_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_through_box s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, ThroughBox s i j v) ⦄ := by
  unfold route.edge_through_box route.edge_through_box_loop
  refine WP.spec_mono (scan_spec (route.edge_through_box_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, ThroughBox s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.edge_through_box_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    have none : (¬Painted it ∨ edgeOf s it = none) →
        Appends o.val o.val s.items.val.length (fun v => ∃ j, ThroughBox s i.val j v) := by
      intro h
      refine Appends.refl (fun v ⟨_, x, e, _, hx, _, hp, he, _⟩ => ?_)
      cases hit.symm.trans hx
      rcases h with h | h
      · exact h hp
      · rw [h] at he; cases he
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
    simp only [hb, he, Std.bind_ok]
    split
    · have painted : Painted it := hb'.mp (by assumption)
      cases e with
      | none => exact (WP.spec_ok _).mpr (none (Or.inr he'.symm))
      | some edge => exact boxes_met_spec s w hs i it hit painted edge he'.symm o (ho hlt)
    · exact (WP.spec_ok _).mpr (none (Or.inl (fun h => absurd (hb'.mpr h) (by assumption))))
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G007 -/

theorem goes_past_spec (low high lo hi by' : I32)
    (h1 : -268435456 ≤ lo.val - low.val ∧ lo.val - low.val ≤ 268435456)
    (h2 : -268435456 ≤ high.val - hi.val ∧ high.val - hi.val ≤ 268435456) :
    route.goes_past low high lo hi by' ⦃ r => (r = true ↔
      GoesPast low.val high.val lo.val hi.val by'.val) ⦄ := by
  unfold route.goes_past GoesPast
  have a : (core.num.I32.saturating_sub lo low).val = lo.val - low.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  have b : (core.num.I32.saturating_sub high hi).val = high.val - hi.val := by
    rw [saturating_sub_val]; unfold clamp; omega
  simp only [lift, Std.bind_ok]
  split
  · simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    exfalso
    scalar_tac

/-- Whether `axis` answered "across", as `crosses` and `corner` ask it. -/
theorem is_across (r : geom.Rect) (h : InRange r) :
    (do
      let o ← route.axis r
      match o with
      | none => ok false
      | some a => match a with
        | route.Axis.Across => ok true
        | route.Axis.Down => ok false) ⦃ b => (b = true ↔ Across r) ⦄ := by
  apply WP.spec_bind (axis_spec r h)
  rintro o ⟨ha, _⟩
  rcases o with _ | ⟨_ | _⟩ <;> simp_all [WP.spec_ok]

theorem is_down (r : geom.Rect) (h : InRange r) :
    (do
      let o ← route.axis r
      match o with
      | none => ok false
      | some a => match a with
        | route.Axis.Across => ok false
        | route.Axis.Down => ok true) ⦃ b => (b = true ↔ Down r) ⦄ := by
  apply WP.spec_bind (axis_spec r h)
  rintro o ⟨_, hd⟩
  rcases o with _ | ⟨_ | _⟩ <;> simp_all [WP.spec_ok]

theorem crosses_spec (a d : geom.Rect) (ha : InRange a) (hd : InRange d) :
    route.crosses a d ⦃ r => (r = true ↔ CrossesOver a d) ⦄ := by
  have ha' := ha
  have hd' := hd
  unfold InRange Admissible limit at ha' hd'
  unfold route.crosses CrossesOver
  obtain ⟨o, ho, ho'⟩ := returns (axis_spec a ha)
  obtain ⟨p, hp, hp'⟩ := returns (axis_spec d hd)
  obtain ⟨h, hh, hh'⟩ := returns (height_exact a ha)
  obtain ⟨wd, hw, hw'⟩ := returns (width_exact d hd)
  obtain ⟨x, hx, hx'⟩ := returns (goes_past_spec a.x0 a.x1 d.x0 d.x1 h (by omega) (by omega))
  obtain ⟨y, hy, hy'⟩ := returns (goes_past_spec d.y0 d.y1 a.y0 a.y1 wd (by omega) (by omega))
  rw [hh'] at hx'
  rw [hw'] at hy'
  simp only [ho, hp, hh, hw, Std.bind_ok, ← ho'.1, ← hp'.2, ← hx', ← hy']
  rcases o with _ | ⟨_ | _⟩ <;> rcases p with _ | ⟨_ | _⟩ <;> simp [WP.spec_ok, hx, hy] <;>
    cases x <;> simp [WP.spec_ok, hy]

theorem is_crossing_spec (a b : scene.Item) (ha : InRange a.rect) (hb : InRange b.rect) :
    route.is_crossing a b ⦃ r => (r = true ↔ Crossing a b) ⦄ := by
  unfold route.is_crossing route.cross Crossing
  obtain ⟨x, hx, hx'⟩ := returns (role_eq_spec a.role .Segment)
  obtain ⟨y, hy, hy'⟩ := returns (role_eq_spec b.role .Segment)
  obtain ⟨c, hc, hc'⟩ := returns (crosses_spec a.rect b.rect ha hb)
  obtain ⟨d, hd, hd'⟩ := returns (crosses_spec b.rect a.rect hb ha)
  simp only [hx, hy, hc, hd, Std.bind_ok, ← hx', ← hy', ← hc', ← hd']
  cases x <;> cases y <;> cases c <;> simp [WP.spec_ok]

theorem share_trunk_spec (s : scene.Scene) (a b : scene.Item) :
    route.share_trunk s a b ⦃ r => (r = true ↔ SharedTrunk s a b) ⦄ := by
  unfold route.share_trunk SharedTrunk
  obtain ⟨x, hx, hx'⟩ := returns (edge_of_spec s a)
  obtain ⟨y, hy, hy'⟩ := returns (edge_of_spec s b)
  simp only [hx, hy, Std.bind_ok, ← hx', ← hy']
  cases x with
  | none => simp [WP.spec_ok]
  | some first =>
    cases y with
    | none => simp [WP.spec_ok]
    | some second =>
      have trunk : route.same_trunk first.trunk second.trunk ⦃ t => (t = true ↔
          ∃ k, first.trunk = some k ∧ second.trunk = some k) ⦄ := by
        unfold route.same_trunk
        cases first.trunk with
        | none => simp [WP.spec_ok]
        | some p =>
          cases second.trunk with
          | none => simp [WP.spec_ok]
          | some q =>
            simp only [WP.spec_ok, decide_eq_true_eq, Option.some.injEq]
            constructor
            · intro t; exact ⟨p, rfl, t.symm⟩
            · rintro ⟨k, rfl, rfl⟩; rfl
      obtain ⟨z, hz, hz'⟩ := returns trunk
      have both : (∃ f g, some first = some f ∧ some second = some g ∧
          (∃ t, f.trunk = some t ∧ g.trunk = some t) ∧ (f.«from» = g.«from» ∨ f.to = g.to)) ↔
          (z = true ∧ (first.«from» = second.«from» ∨ first.to = second.to)) := by
        rw [hz']
        constructor
        · rintro ⟨f, g, e, e', h⟩
          cases e
          cases e'
          exact h
        · intro h
          exact ⟨_, _, rfl, rfl, h⟩
      rw [both]
      simp only [hz, Std.bind_ok]
      cases z with
      | false => simp [WP.spec_ok]
      | true =>
        simp only [ite_true, true_and]
        split <;> simp_all [WP.spec_ok]

theorem overlapped_after_spec (s : scene.Scene) (w : WellFormed s) (i : Usize)
    (item : scene.Item) (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.overlapped_after s i item out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, Overlapping s i.val j v) ⦄ := by
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have ri := (w.items _ _ hit).rectInRange
  unfold route.overlapped_after route.overlapped_after_loop
  apply WP.spec_bind (sat_add_spec i 1#usize)
  intro k hk
  have hk' : k.val = i.val + 1 := by scalar_tac
  refine WP.spec_mono (scan_carry_spec item (route.overlapped_after_loop.body s i) out k
    s.items.val.length 1 (Overlapping s i.val) (by omega) (by omega) ?_) ?_
  swap
  · intro r hr
    refine hr.weaken (by omega) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hij, _, hj, _⟩ := h'
    exact ⟨j, by omega, (List.getElem?_eq_some_iff.mp hj).1, h⟩
  intro o j hj ho
  unfold route.overlapped_after_loop.body
  dsimp only
  split
  case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
  obtain ⟨other, hother, hlt, _, hget⟩ := item_at s j (by assumption)
  simp only [hget, Std.bind_ok]
  apply turn_tail_carry item _ _ _ _ _ _ hlt hmax
  have ro := (w.items _ _ hother).rectInRange
  have none : (¬Painted other ∨ other.edge = item.edge ∨ SharedTrunk s item other ∨
      Crossing item other) →
      (ok (item, o) : Result (scene.Item × alloc.vec.Vec scene.Finding))
        ⦃ r => r.1 = item ∧ Appends o.val r.2.val 1 (Overlapping s i.val j.val) ⦄ := by
    intro h
    refine (WP.spec_ok _).mpr ⟨rfl, Appends.refl (fun v ⟨x, y, _, hx, hy, _, hp, he, ht, hc, _⟩ => ?_)⟩
    cases hit.symm.trans hx
    cases hother.symm.trans hy
    rcases h with h | h | h | h
    · exact h hp
    · exact he h
    · exact ht h
    · exact hc h
  obtain ⟨b, hb, hb'⟩ := returns (painted_spec other.role)
  obtain ⟨x, hx, hx'⟩ := returns (same_index_iff other.edge item.edge)
  obtain ⟨y, hy, hy'⟩ := returns (share_trunk_spec s item other)
  obtain ⟨z, hz, hz'⟩ := returns (is_crossing_spec item other ri ro)
  simp only [hb, Std.bind_ok]
  cases b with
  | false => exact none (Or.inl (fun h => by have := hb'.mpr h; cases this))
  | true =>
    simp only [ite_true, hx, Std.bind_ok]
    cases x with
    | true => simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inl (hx'.mp rfl)))
    | false =>
      simp only [Bool.false_eq_true, ite_false, hy, Std.bind_ok]
      cases y with
      | true =>
        simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inr (Or.inl (hy'.mp rfl))))
      | false =>
        simp only [Bool.false_eq_true, ite_false, hz, Std.bind_ok]
        cases z with
        | true =>
          simpa only [ite_true, Std.bind_ok] using none (Or.inr (Or.inr (Or.inr (hz'.mp rfl))))
        | false =>
          simp only [Bool.false_eq_true, ite_false]
          apply WP.spec_bind (require_clear_spec _ _ _ _ _ _ ri ro o (ho hlt))
          intro r hr
          refine (WP.spec_ok _).mpr ⟨rfl, hr.weaken le_rfl (fun v ⟨p, q, _, hp, hq, _, _, _, _, _, hv, near⟩ => ?_)⟩
          cases hit.symm.trans hp
          cases hother.symm.trans hq
          exact ⟨hv, by rw [ink_gap_val]; exact near⟩

theorem edge_overlap_spec (s : scene.Scene) (w : WellFormed s) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_overlap s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, Overlapping s i j v) ⦄ := by
  unfold route.edge_overlap route.edge_overlap_loop
  refine WP.spec_mono (scan_spec (route.edge_overlap_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, Overlapping s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.edge_overlap_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    simp only [hb, Std.bind_ok]
    split
    · exact overlapped_after_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, x, _, _, hx, _, hp, _⟩ => ?_))
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hp) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G008 -/

theorem labels_met_spec (s : scene.Scene) (w : WellFormed s) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (painted : Painted item)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.labels_met s i item.rect out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, OverLabel s i.val j v) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  unfold route.labels_met route.labels_met_loop
  refine WP.spec_mono (scan_spec (route.labels_met_loop.body s i item.rect) out 0#usize
    s.items.val.length 1 (OverLabel s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.labels_met_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (role_eq_spec other.role .Label)
    simp only [hb, Std.bind_ok]
    split
    · apply WP.spec_bind (room_spec other)
      rintro _ rfl
      have item_ok := w.items _ _ hother
      refine WP.spec_mono (require_clear_spec _ _ _ _ _ _ ri
        (roomOf_inRange item_ok.rectInRange item_ok.slotInRange) o (ho hlt))
        (fun r hr => hr.weaken le_rfl (fun v ⟨x, y, hx, hy, _, _, hv, near⟩ => ?_))
      cases hit.symm.trans hx
      cases hother.symm.trans hy
      exact ⟨hv, by rw [ink_gap_val]; exact near⟩
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, y, _, hy, _, hl, _⟩ => ?_))
      cases hother.symm.trans hy
      exact absurd (hb'.mpr hl) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem edge_over_label_spec (s : scene.Scene) (w : WellFormed s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.edge_over_label s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => ∃ i j, OverLabel s i j v) ⦄ := by
  unfold route.edge_over_label route.edge_over_label_loop
  refine WP.spec_mono (scan_spec (route.edge_over_label_loop.body s) out 0#usize
    s.items.val.length s.items.val.length (fun i v => ∃ j, OverLabel s i j v) (by simp)
    (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.edge_over_label_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    obtain ⟨b, hb, hb'⟩ := returns (painted_spec it.role)
    simp only [hb, Std.bind_ok]
    split
    · exact labels_met_spec s w i it hit (hb'.mp (by assumption)) o (ho hlt)
    · refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨_, x, _, hx, _, hp, _⟩ => ?_))
      cases hit.symm.trans hx
      exact absurd (hb'.mpr hp) (by assumption)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨i, j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, hi, _⟩ := h'
    exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, j, h⟩

/-! ## G009: where a segment may join -/

theorem is_square_spec (r : geom.Rect) (h : InRange r) (side : I32) :
    route.is_square r side ⦃ b => (b = true ↔
      r.x1.val - r.x0.val = side.val ∧ r.y1.val - r.y0.val = side.val) ⦄ := by
  unfold route.is_square
  apply WP.spec_bind (width_exact r h)
  intro w hw
  split
  · apply WP.spec_bind (height_exact r h)
    intro ht hh
    simp only [WP.spec_ok, decide_eq_true_eq]
    constructor
    · intro t; exact ⟨by scalar_tac, by scalar_tac⟩
    · intro t; scalar_tac
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff, not_and]
    intro t
    exfalso
    scalar_tac

theorem either_same_spec (a b c d : I32) :
    route.either_same a b c d ⦃ r => (r = true ↔ a.val = b.val ∨ c.val = d.val) ⦄ := by
  unfold route.either_same
  have x : (a = b) ↔ a.val = b.val := by constructor <;> intro t <;> scalar_tac
  have y : (c = d) ↔ c.val = d.val := by constructor <;> intro t <;> scalar_tac
  split <;> simp_all [WP.spec_ok]

theorem corner_spec (a d : geom.Rect) (ha : InRange a) (hd : InRange d) :
    route.corner a d ⦃ r => (r = true ↔ Cornered a d) ⦄ := by
  unfold route.corner Cornered
  apply WP.spec_bind (height_exact a ha)
  intro w hw
  obtain ⟨o, ho, ho'⟩ := returns (axis_spec a ha)
  obtain ⟨p, hp, hp'⟩ := returns (axis_spec d hd)
  obtain ⟨wd, hwd, hwd'⟩ := returns (width_exact d hd)
  have same : (wd = w) ↔ d.x1.val - d.x0.val = a.y1.val - a.y0.val := by
    constructor <;> intro t <;> scalar_tac
  simp only [ho, hp, hwd, Std.bind_ok, ← ho'.1, ← hp'.2, ← same]
  have no : (ok false : Result Bool) ⦃ r => (r = true ↔ False) ⦄ := by simp [WP.spec_ok]
  rcases o with _ | ⟨_ | _⟩
  · simpa using no
  swap
  · simpa using no
  rcases p with _ | ⟨_ | _⟩
  · simpa using no
  · simpa using no
  simp only [Std.bind_ok, ite_true, true_and]
  split
  swap
  · have : ¬wd = w := by assumption
    simp [WP.spec_ok, this]
  rename_i e
  simp only [e, true_and]
  apply WP.spec_bind (intersection_value a d)
  rintro c ⟨hnone, hsome⟩
  cases c with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨h1, h2, _⟩
    exact (hnone.mp rfl) ⟨h1, h2⟩
  | some common =>
    have nonempty : max a.x0.val d.x0.val < min a.x1.val d.x1.val ∧
        max a.y0.val d.y0.val < min a.y1.val d.y1.val := by
      by_contra h
      have := hnone.mpr h
      cases this
    obtain ⟨c0, c1, c2, c3⟩ := hsome common rfl
    have inr : InRange common := by
      unfold InRange Admissible at ha hd ⊢
      unfold limit at ha hd ⊢
      omega
    obtain ⟨q, hq, hq'⟩ := returns (is_square_spec common inr w)
    obtain ⟨u, hu, hu'⟩ := returns (either_same_spec common.x0 a.x0 common.x1 a.x1)
    obtain ⟨v, hv, hv'⟩ := returns (either_same_spec common.y0 d.y0 common.y1 d.y1)
    rw [c0, c1, c2, c3, hw] at hq'
    rw [c0, c2] at hu'
    rw [c1, c3] at hv'
    simp only [hq, hu, hv, Std.bind_ok, nonempty.1, nonempty.2, true_and, ← hu', ← hv']
    rw [← and_assoc, ← hq']
    cases q <;> cases u <;> simp [WP.spec_ok]

theorem join_spec (a b : geom.Rect) (ha : InRange a) (hb : InRange b) :
    route.join a b ⦃ r => (r = true ↔ Joins a b) ⦄ := by
  unfold route.join Joins
  obtain ⟨x, hx, hx'⟩ := returns (corner_spec a b ha hb)
  obtain ⟨y, hy, hy'⟩ := returns (corner_spec b a hb ha)
  simp only [hx, hy, Std.bind_ok, ← hx', ← hy']
  cases x <;> simp [WP.spec_ok]

theorem across_end_on_spec (seg : geom.Rect) (e : route.End) (box : geom.Rect) (inside : Bool)
    (p : Prop) (hp : inside = true ↔ p) :
    route.across_end_on seg e box inside ⦃ r => (r = true ↔
      AcrossEndOn seg (match e with | .Low => true | .High => false) box p) ⦄ := by
  unfold route.across_end_on AcrossEndOn
  have eq : ∀ a b : I32, (a = b) ↔ a.val = b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  have le : ∀ a b : I32, (a ≤ b) ↔ a.val ≤ b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  have lt : ∀ a b : I32, (a < b) ↔ a.val < b.val := fun a b => by
    constructor <;> intro t <;> scalar_tac
  cases e <;> simp only [Std.bind_ok] <;>
  · apply WP.spec_bind (and_spec _ _ _ (fun _ => decide_spec _))
    intro beside hbeside
    apply WP.spec_bind (or_spec _ _ _ (fun _ => and_spec _ _ _ (fun _ => decide_spec _)))
    intro side hside
    refine WP.spec_mono (and_spec _ _ _ (fun _ => and_spec _ (ok side) (side = true)
      (fun _ => (WP.spec_ok _).mpr Iff.rfl))) (fun r hr => ?_)
    rw [hr, hbeside, hside]
    simp only [eq, le, lt, hp, and_assoc, Bool.false_eq_true, ite_true, ite_false]

theorem end_on_spec (seg : geom.Rect) (e : route.End) (box : geom.Rect) (inside : Bool)
    (p : Prop) (hp : inside = true ↔ p) (hs : InRange seg) :
    route.end_on seg e box inside ⦃ r => (r = true ↔
      EndOn seg (match e with | .Low => true | .High => false) box p) ⦄ := by
  unfold route.end_on EndOn
  apply WP.spec_bind (axis_spec seg hs)
  rintro o ⟨ha, hd⟩
  rcases o with _ | ⟨_ | _⟩
  · have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
    have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
    simp [WP.spec_ok, na, nd]
  · have a : Across seg := ha.mp rfl
    have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
    refine WP.spec_mono (across_end_on_spec seg e box inside p hp) (fun r hr => ?_)
    simp [hr, a, nd]
  · have d : Down seg := hd.mp rfl
    have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
    unfold route.transposed
    simp only [Std.bind_ok]
    refine WP.spec_mono (across_end_on_spec _ e _ inside p hp) (fun r hr => ?_)
    simp only [hr, d, na, false_and, false_or, true_and]
    rfl

theorem is_joined_at_spec (seg : geom.Rect) (e : route.End) (n : Option geom.Rect)
    (hs : InRange seg) (hn : ∀ o, n = some o → InRange o) :
    route.is_joined_at seg e n ⦃ r => (r = true ↔ ∃ other, n = some other ∧
      ContinuedAt seg (match e with | .Low => true | .High => false) other) ⦄ := by
  unfold route.is_joined_at ContinuedAt
  cases n with
  | none => simp [WP.spec_ok]
  | some other =>
    have eq : ∀ a b : I32, (a = b) ↔ a.val = b.val := fun a b => by
      constructor <;> intro t <;> scalar_tac
    apply WP.spec_bind (join_spec seg other hs (hn other rfl))
    intro j hj
    simp only [Option.some.injEq, exists_eq_left', ← hj]
    split
    swap
    · have : j = false := by simp_all
      simp [WP.spec_ok, this]
    have jt : j = true := by assumption
    apply WP.spec_bind (axis_spec seg hs)
    rintro o ⟨ha, hd⟩
    rcases o with _ | ⟨_ | _⟩
    · have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
      have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
      simp [WP.spec_ok, na, nd]
    · have a : Across seg := ha.mp rfl
      have nd : ¬Down seg := fun h => by have := hd.mpr h; cases this
      cases e <;> simp [WP.spec_ok, jt, a, nd, eq]
    · have d : Down seg := hd.mp rfl
      have na : ¬Across seg := fun h => by have := ha.mpr h; cases this
      cases e <;> simp [WP.spec_ok, jt, d, na, eq]

theorem free_end_on_spec (seg : geom.Rect) (n : Option geom.Rect) (box : geom.Rect)
    (inside : Bool) (p : Prop) (hp : inside = true ↔ p) (hs : InRange seg)
    (hn : ∀ o, n = some o → InRange o) :
    route.free_end_on seg n box inside ⦃ r => (r = true ↔ FreeEndOn seg n box p) ⦄ := by
  obtain ⟨a, ha, ha'⟩ := returns (end_on_spec seg .Low box inside p hp hs)
  obtain ⟨b, hb, hb'⟩ := returns (end_on_spec seg .High box inside p hp hs)
  obtain ⟨c, hc, hc'⟩ := returns (is_joined_at_spec seg .Low n hs hn)
  obtain ⟨d, hd, hd'⟩ := returns (is_joined_at_spec seg .High n hs hn)
  simp only at ha' hb' hc' hd'
  have free : ∀ low : Bool, (∀ other, n = some other → ¬ContinuedAt seg low other) ↔
      ¬∃ other, n = some other ∧ ContinuedAt seg low other := by simp
  unfold route.free_end_on FreeEndOn
  rw [Bool.exists_bool]
  simp only [free, ← ha', ← hb', ← hc', ← hd']
  simp only [ha, hb, hc, hd, Std.bind_ok]
  cases a <;> cases b <;> cases c <;> cases d <;> simp [WP.spec_ok, hc, hd]

theorem rect_of_spec (s : scene.Scene) (i : Usize) :
    route.rect_of s i ⦃ o => o = rectAt s i.val ⦄ := by
  unfold route.rect_of rectAt
  simp only [slice_get_eq, Std.bind_ok, vec_deref_val]
  cases s.items.val[i.val]? <;> simp [WP.spec_ok]

theorem rectAt_inRange {s : scene.Scene} (w : WellFormed s) {i : Nat} {r : geom.Rect}
    (h : rectAt s i = some r) : InRange r := by
  unfold rectAt at h
  obtain ⟨it, hit, rfl⟩ := Option.map_eq_some_iff.mp h
  exact (w.items _ _ hit).rectInRange

theorem starts_on_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (seg : geom.Rect) (hseg : InRange seg) (edge : scene.Edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.starts_on s seg edge ⦃ r => (r = true ↔ StartsAt s seg edge) ⦄ := by
  unfold route.starts_on StartsAt
  apply WP.spec_bind (rect_of_spec s edge.«from»)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some box =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.«from» edge.to)
    intro inside hinside
    have neighbour : (if edge.count > 1#usize then do
          let i ← lift (core.num.Usize.saturating_add edge.first 1#usize)
          route.rect_of s i
        else ok none) ⦃ n => n = if 1 < edge.count.val then rectAt s (edge.first.val + 1)
          else none ⦄ := by
      have one : (1#usize).val = 1 := by simp
      split
      · have : 1 < edge.count.val := by scalar_tac
        apply WP.spec_bind (sat_add_spec edge.first 1#usize)
        intro i hi
        have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
        have e : i.val = edge.first.val + 1 := by omega
        refine WP.spec_mono (rect_of_spec s i) (fun r hr => ?_)
        rw [hr, e, if_pos this]
      · have : ¬1 < edge.count.val := by scalar_tac
        simp [WP.spec_ok, this]
    apply WP.spec_bind neighbour
    intro n hn
    rw [← hn]
    refine free_end_on_spec seg n box inside _ hinside hseg (fun o ho' => ?_)
    rw [ho'] at hn
    split at hn
    · exact rectAt_inRange w hn.symm
    · cases hn

theorem opposite_ends_on_spec (s : scene.Scene) (hs : ParentsEarlier s) (seg : geom.Rect)
    (hseg : InRange seg) (edge : scene.Edge) (tgt : geom.Rect) (to_inside : Bool)
    (hto : to_inside = true ↔ Anc s edge.to.val edge.«from».val) :
    route.opposite_ends_on s seg edge tgt to_inside
      ⦃ r => (r = true ↔ SpansBoth s seg edge tgt) ⦄ := by
  unfold route.opposite_ends_on SpansBoth
  apply WP.spec_bind (rect_of_spec s edge.«from»)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some box =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.«from» edge.to)
    intro fi hfi
    obtain ⟨a, ha, ha'⟩ := returns (end_on_spec seg .Low box fi _ hfi hseg)
    obtain ⟨b, hb, hb'⟩ := returns (end_on_spec seg .High tgt to_inside _ hto hseg)
    obtain ⟨c, hc, hc'⟩ := returns (end_on_spec seg .High box fi _ hfi hseg)
    obtain ⟨d, hd, hd'⟩ := returns (end_on_spec seg .Low tgt to_inside _ hto hseg)
    simp only at ha' hb' hc' hd'
    rw [Bool.exists_bool]
    simp only [Bool.not_false, Bool.not_true, ← ha', ← hb', ← hc', ← hd']
    simp only [ha, hb, hc, hd, Std.bind_ok]
    cases a <;> cases b <;> cases c <;> cases d <;> simp [WP.spec_ok, hb, hd]

theorem ends_on_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (seg : geom.Rect) (hseg : InRange seg) (edge : scene.Edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length) :
    route.ends_on s seg edge ⦃ r => (r = true ↔ EndsAt s seg edge) ⦄ := by
  unfold route.ends_on EndsAt
  apply WP.spec_bind (rect_of_spec s edge.to)
  intro o ho
  cases o with
  | none =>
    simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨box, h, _⟩
    rw [h] at ho
    cases ho
  | some tgt =>
    simp only [← ho, Option.some.injEq, exists_eq_left']
    apply WP.spec_bind (is_ancestor_spec s hs edge.to edge.«from»)
    intro inside hinside
    split
    · have many : 1 < edge.count.val := by scalar_tac
      simp only [many, forall_const, not_true_eq_false, IsEmpty.forall_iff, and_true]
      obtain ⟨l, hl, hl'⟩ := returns (last_of_spec s edge run)
      simp only [hl, Std.bind_ok, lift]
      have e : (core.num.Usize.saturating_sub l 1#usize).val = lastOf edge - 1 := by
        rw [sat_sub_val, hl']; simp
      apply WP.spec_bind (rect_of_spec s _)
      intro n hn
      rw [e] at hn
      rw [← hn]
      exact free_end_on_spec seg n tgt inside _ hinside hseg
        (fun o ho' => rectAt_inRange w (hn.symm.trans ho'))
    · have single : ¬1 < edge.count.val := by scalar_tac
      simp only [single, IsEmpty.forall_iff, true_and, not_false_eq_true, forall_const]
      apply WP.spec_bind (starts_on_spec s w hs seg hseg edge run)
      intro st hst
      split
      · have starts := hst.mp (by assumption)
        refine WP.spec_mono (opposite_ends_on_spec s hs seg hseg edge tgt inside hinside)
          (fun r hr => ?_)
        simp [hr, starts]
      · have no : ¬StartsAt s seg edge := fun h => absurd (hst.mpr h) (by assumption)
        refine WP.spec_mono (free_end_on_spec seg none tgt inside _ hinside hseg (by simp))
          (fun r hr => ?_)
        simp [hr, no]

/-! ## G009: the passes -/

/-- Push the finding of a broken route. -/
theorem report_broken_spec (a : Usize) (b : Option Usize) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 1 ≤ Usize.max) (need : Subject → Prop)
    (sole : ∀ v, need v → v = (.RouteBroken, a.val, b.map (·.val))) :
    (do
      let f ← route.broken a b
      alloc.vec.Vec.push out f) ⦃ r => Appends out.val r.val 1 need ⦄ := by
  unfold route.broken
  simp only [Std.bind_ok]
  apply WP.spec_mono (alloc.vec.Vec.push_spec _ _ (by omega))
  intro r hr
  rw [hr]
  refine ⟨[_], rfl, by simp, fun v hv => ⟨_, List.mem_singleton_self _, ?_⟩⟩
  rw [sole v hv]; exact ⟨rfl, rfl, rfl⟩

theorem break_between_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (j : Usize) (other : scene.Item) (hother : s.items.val[j.val]? = some other)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.break_between s i item edge j other out
      ⦃ r => Appends out.val r.val 1 (BrokenAt s i.val j.val) ⦄ := by
  have ri := (w.items _ _ hit).rectInRange
  have ro := (w.items _ _ hother).rectInRange
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  have hi : i.val < s.items.val.length := (List.getElem?_eq_some_iff.mp hit).1
  have run : edge.first.val + edge.count.val ≤ s.items.val.length := by
    obtain ⟨e, _, h⟩ := Option.bind_eq_some_iff.mp hedge
    exact (w.edges _ _ h).inItems
  have open_ : ∀ v, BrokenAt s i.val j.val v → v = (.RouteBroken, i.val, some j.val) ∧
      ((other.role = .Segment ∧ other.edge = item.edge ∧
          ((j.val = i.val + 1 ∧ ¬Joins item.rect other.rect) ∨
            (i.val + 1 < j.val ∧ Meet item.rect other.rect))) ∨
        (other.role = .Box ∧
          ((i.val = edge.first.val ∧ j.val = edge.«from».val ∧ ¬StartsAt s item.rect edge) ∨
            (i.val = lastOf edge ∧ j.val = edge.to.val ∧ ¬EndsAt s item.rect edge)))) := by
    rintro v ⟨it', edge', other', h1, h2, _, h4, hv, h⟩
    cases hit.symm.trans h1
    cases hother.symm.trans h2
    cases hedge.symm.trans h4
    exact ⟨hv, h⟩
  have sole : ∀ v, BrokenAt s i.val j.val v → v = (.RouteBroken, i.val, (some j).map (·.val)) :=
    fun v h => (open_ v h).1
  have quiet : (∀ v, ¬BrokenAt s i.val j.val v) →
      (ok out : Result (alloc.vec.Vec scene.Finding))
        ⦃ r => Appends out.val r.val 1 (BrokenAt s i.val j.val) ⦄ :=
    fun h => (WP.spec_ok _).mpr (Appends.refl h)
  unfold route.break_between
  simp only [lift, Std.bind_ok]
  have next : (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
    rw [sat_add_val]; have : (1#usize).val = 1 := by simp
    omega
  cases hrole : other.role <;> dsimp only
  case Label =>
    refine quiet (fun v h => ?_)
    rcases (open_ v h).2 with ⟨h, _⟩ | ⟨h, _⟩ <;> rw [hrole] at h <;> cases h
  case Mark =>
    refine quiet (fun v h => ?_)
    rcases (open_ v h).2 with ⟨h, _⟩ | ⟨h, _⟩ <;> rw [hrole] at h <;> cases h
  case Box =>
    have box : ∀ v, BrokenAt s i.val j.val v →
        (i.val = edge.first.val ∧ j.val = edge.«from».val ∧ ¬StartsAt s item.rect edge) ∨
          (i.val = lastOf edge ∧ j.val = edge.to.val ∧ ¬EndsAt s item.rect edge) := by
      intro v h
      rcases (open_ v h).2 with ⟨h, _⟩ | ⟨_, h⟩
      · rw [hrole] at h; cases h
      · exact h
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
          let b ← route.starts_on s item.rect edge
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
          let b ← route.ends_on s item.rect edge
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
    split
    · exact report_broken_spec i (some j) out room _ sole
    split
    · exact report_broken_spec i (some j) out room _ sole
    refine quiet (fun v h => ?_)
    rcases box v h with ⟨a, b, c⟩ | ⟨a, b, c⟩
    · exact absurd (hloose.mpr ⟨haf.mpr ⟨a, b⟩, c⟩) (by assumption)
    · exact absurd (hend.mpr ⟨hat.mpr ⟨a, b⟩, c⟩) (by assumption)
  case Segment =>
    have seg : ∀ v, BrokenAt s i.val j.val v → other.edge = item.edge ∧
        ((j.val = i.val + 1 ∧ ¬Joins item.rect other.rect) ∨
          (i.val + 1 < j.val ∧ Meet item.rect other.rect)) := by
      intro v h
      rcases (open_ v h).2 with ⟨_, h⟩ | ⟨h, _⟩
      · exact h
      · rw [hrole] at h; cases h
    obtain ⟨b, hb, hb'⟩ := returns (same_index_iff other.edge item.edge)
    obtain ⟨c, hc, hc'⟩ := returns (join_spec item.rect other.rect ri ro)
    simp only [hb, hc, Std.bind_ok]
    cases b with
    | false =>
      simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
      refine quiet (fun v h => ?_)
      have := hb'.mpr (seg v h).1
      cases this
    | true =>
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
          refine quiet (fun v h => ?_)
          rcases (seg v h).2 with ⟨_, n⟩ | ⟨n, _⟩
          · exact n (hc'.mp rfl)
          · omega
        | false =>
          simp only [Bool.false_eq_true, ite_false, lt_irrefl]
          exact WP.spec_bind (report_broken_spec i (some j) out room _ sole)
            (fun r hr => (WP.spec_ok _).mpr hr)
      · simp only [if_neg h1, Std.bind_ok]
        by_cases h2 : i.val + 1 < j.val
        · simp only [if_pos h2]
          refine WP.spec_mono (require_disjoint_spec _ i j _ _ out room)
            (fun r hr => hr.weaken le_rfl (fun v h => ?_))
          rcases (seg v h).2 with ⟨n, _⟩ | ⟨_, m⟩
          · exact absurd n h1
          · exact ⟨(open_ v h).1, m⟩
        · simp only [if_neg h2]
          refine quiet (fun v h => ?_)
          rcases (seg v h).2 with ⟨n, _⟩ | ⟨n, _⟩
          · exact h1 n
          · exact h2 n

theorem breaks_of_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (i : Usize) (item : scene.Item) (hit : s.items.val[i.val]? = some item)
    (hseg : item.role = .Segment) (edge : scene.Edge) (hedge : edgeOf s item = some edge)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length ≤ Usize.max) :
    route.breaks_of s i item edge out
      ⦃ r => Appends out.val r.val s.items.val.length (fun v => ∃ j, BrokenAt s i.val j v) ⦄ := by
  unfold route.breaks_of route.breaks_of_loop
  refine WP.spec_mono (scan_spec (route.breaks_of_loop.body s i item edge) out 0#usize
    s.items.val.length 1 (BrokenAt s i.val) (by simp) (by simpa using room) ?_) ?_
  · intro o j hj ho
    unfold route.breaks_of_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨other, hother, hlt, hmax, hget⟩ := item_at s j (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    exact break_between_spec s w hs i item hit hseg edge hedge j other hother o (ho hlt)
  · intro r hr
    refine hr.weaken (by simp) (fun v ⟨j, h⟩ => ?_)
    have h' := h
    obtain ⟨_, _, _, _, hj, _⟩ := h'
    exact ⟨j, by simp, (List.getElem?_eq_some_iff.mp hj).1, h⟩

theorem loose_mark_spec (s : scene.Scene) (i : Usize) (item : scene.Item)
    (hit : s.items.val[i.val]? = some item) (hmark : item.role = .Mark) (edge : scene.Edge)
    (hedge : edgeOf s item = some edge)
    (run : edge.first.val + edge.count.val ≤ s.items.val.length)
    (out : alloc.vec.Vec scene.Finding) (room : out.val.length + 1 ≤ Usize.max) :
    route.loose_mark s i item.rect edge out
      ⦃ r => Appends out.val r.val 1 (Hanging s i.val) ⦄ := by
  have hmax : s.items.val.length ≤ Usize.max := by scalar_tac
  unfold route.loose_mark route.loose_mark_loop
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
    unfold route.loose_mark_loop.body
    have one : (1#usize).val = 1 := by simp
    split
    swap
    · have past : last.val ≤ k.val := by scalar_tac
      have push := report_broken_spec i none out room (Hanging s i.val)
        (fun v ⟨_, _, _, _, _, hv, _⟩ => hv)
      unfold route.broken at push ⊢
      simp only [Std.bind_ok] at push ⊢
      exact WP.spec_bind push (fun r hr => (WP.spec_ok _).mpr hr)
    have below : k.val < last.val := by scalar_tac
    have next : ∀ x, s.items.val[k.val]? = x →
        (∀ segment, x = some segment → ¬Meet item.rect segment.rect) →
        (do
          let s2 ← lift (core.num.Usize.saturating_add k 1#usize)
          ok (cont s2 : ControlFlow Usize (alloc.vec.Vec scene.Finding)))
          ⦃ r => match r with
            | .done y => Appends out.val y.val 1 (Hanging s i.val)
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
      · have met : Meet item.rect segment.rect := hb'.mp (by assumption)
        refine (WP.spec_ok _).mpr (Appends.refl (fun v ⟨it', e', h1, _, h3, _, free⟩ => ?_))
        cases hit.symm.trans h1
        cases hedge.symm.trans h3
        exact free k.val segment hk (by omega) hx met
      · refine WP.spec_mono (next _ hx (fun seg' e met => ?_)) (fun r hr => by cases r <;> exact hr)
        cases e
        exact absurd (hb'.mpr met) (by assumption)
  · exact ⟨le_rfl, fun n _ h1 h2 => by omega⟩

theorem route_broken_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + s.items.val.length * s.items.val.length ≤ Usize.max) :
    route.route_broken s out
      ⦃ r => Appends out.val r.val (s.items.val.length * s.items.val.length)
        (fun v => (∃ i j, BrokenAt s i j v) ∨ ∃ i, Hanging s i v) ⦄ := by
  unfold route.route_broken route.route_broken_loop
  refine WP.spec_mono (scan_spec (route.route_broken_loop.body s) out 0#usize
    s.items.val.length s.items.val.length
    (fun i v => (∃ j, BrokenAt s i j v) ∨ Hanging s i v) (by simp) (by simpa using room) ?_) ?_
  · intro o i hi ho
    unfold route.route_broken_loop.body
    dsimp only
    split
    case isFalse => simp only [WP.spec_ok, and_true]; scalar_tac
    obtain ⟨it, hit, hlt, hmax, hget⟩ := item_at s i (by assumption)
    simp only [hget, Std.bind_ok]
    apply turn_tail _ _ _ _ _ _ hlt hmax
    have one : 1 ≤ s.items.val.length := by omega
    have none : (edgeOf s it = none ∨ (it.role ≠ .Segment ∧ it.role ≠ .Mark)) →
        (ok o : Result (alloc.vec.Vec scene.Finding)) ⦃ r => Appends o.val r.val
          s.items.val.length (fun v => (∃ j, BrokenAt s i.val j v) ∨ Hanging s i.val v) ⦄ := by
      intro h
      refine (WP.spec_ok _).mpr (Appends.refl (fun v hv => ?_))
      rcases hv with ⟨_, x, e, _, hx, _, hr, he, _⟩ | ⟨x, e, hx, hr, he, _⟩ <;>
        cases hit.symm.trans hx <;> rcases h with h | h
      · rw [h] at he; cases he
      · exact h.1 hr
      · rw [h] at he; cases he
      · exact h.2 hr
    obtain ⟨e, he, he'⟩ := returns (edge_of_spec s it)
    simp only [he, Std.bind_ok]
    cases e with
    | none => exact none (Or.inl he'.symm)
    | some edge =>
      dsimp only
      have run : edge.first.val + edge.count.val ≤ s.items.val.length := by
        obtain ⟨n, _, h⟩ := Option.bind_eq_some_iff.mp he'.symm
        exact (w.edges _ _ h).inItems
      cases hrole : it.role <;> dsimp only
      case Box => exact none (Or.inr (by simp [hrole]))
      case Label => exact none (Or.inr (by simp [hrole]))
      case Segment =>
        refine WP.spec_mono (breaks_of_spec s w hs i it hit hrole edge he'.symm o (ho hlt))
          (fun r hr => hr.weaken le_rfl (fun v hv => ?_))
        rcases hv with h | ⟨x, _, hx, hm, _⟩
        · exact h
        · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
      case Mark =>
        refine WP.spec_mono (loose_mark_spec s i it hit hrole edge he'.symm run o
          (by have := ho hlt; omega)) (fun r hr => hr.weaken one (fun v hv => ?_))
        rcases hv with ⟨_, x, _, _, hx, _, hm, _⟩ | h
        · cases hit.symm.trans hx; rw [hrole] at hm; cases hm
        · exact h
  · intro r hr
    refine hr.weaken (by simp) (fun v hv => ?_)
    rcases hv with ⟨i, j, h⟩ | ⟨i, h⟩
    · have h' := h
      obtain ⟨_, _, _, hi, _⟩ := h'
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, Or.inl ⟨j, h⟩⟩
    · have h' := h
      obtain ⟨_, _, hi, _⟩ := h'
      exact ⟨i, by simp, (List.getElem?_eq_some_iff.mp hi).1, Or.inr h⟩

/-! ## All of them -/

theorem check_routes_spec (a : scene.Admitted) (w : WellFormed a.scene)
    (hs : ParentsEarlier a.scene) (out : alloc.vec.Vec scene.Finding)
    (room : out.val.length + 5 * (a.scene.items.val.length * a.scene.items.val.length)
      ≤ Usize.max) :
    route.check_routes a out ⦃ r =>
      Appends out.val r.val (5 * (a.scene.items.val.length * a.scene.items.val.length))
        (ViolatesRoute a.scene) ⦄ := by
  unfold route.check_routes scene.Admitted.impl.scene
  simp only [Std.bind_ok]
  apply WP.spec_bind (edge_through_box_spec a.scene w hs out (by omega))
  intro o1 a1
  have l1 := a1.length_le
  apply WP.spec_bind (edge_overlap_spec a.scene w o1 (by omega))
  intro o2 a2
  have l2 := a2.length_le
  apply WP.spec_bind (edge_over_label_spec a.scene w o2 (by omega))
  intro o3 a3
  have l3 := a3.length_le
  apply WP.spec_mono (route_broken_spec a.scene w hs o3 (by omega))
  intro r a4
  refine (((a1.trans a2).trans a3).trans a4).weaken (by omega) (fun v h => ?_)
  rcases h with h | h | h | h | h
  · exact Or.inl (Or.inl (Or.inl h))
  · exact Or.inl (Or.inl (Or.inr h))
  · exact Or.inl (Or.inr h)
  · exact Or.inr (Or.inl h)
  · exact Or.inr (Or.inr h)

end Tympan.Kernel
