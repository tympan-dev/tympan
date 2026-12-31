import Proofs.Curves

/-!
# Curves against routes and against one another: what each predicate decides

The second part of `Curves.lean`: a curve and a segment or a mark (G007), and two curves (G007),
with what they may do near a contact they share.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- What a function that returns on every input answers. -/
theorem answers {f : Result Bool} (h : f ⦃ _ => True ⦄) : f ⦃ b => (b = true ↔ f = ok true) ⦄ := by
  obtain ⟨b, hb, _⟩ := returns h
  rw [hb]; simp [WP.spec_ok]

/-- Ask, and go on in the two cases of the answer. -/
macro "ask " t:term " with " h:ident : tactic => `(tactic| (
  apply WP.spec_bind $t; intro b $h:ident
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff,
    Bool.not_false, Bool.not_true] at $h:ident ⊢))

/-- The turn of a search that found entry `x`. -/
theorem turned_hit {α : Type} (x : α) (i : Usize) (n : Nat) (hit : α → Prop) (hlt : i.val < n)
    (h : hit x) :
    (ok (done true) : Result (ControlFlow Usize Bool)) ⦃ r => Turned (some x) i n hit r ⦄ := by
  simp [WP.spec_ok, Turned, hlt, h]

/-- The turn of a search that goes on from entry `x`. -/
theorem turned_miss {α : Type} (x : α) (i : Usize) (n : Nat) (hit : α → Prop) (hlt : i.val < n)
    (hmax : n ≤ Usize.max) (h : ¬hit x) :
    (do
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont i') : Result (ControlFlow Usize Bool)) ⦃ r => Turned (some x) i n hit r ⦄ := by
  simp [lift, WP.spec_ok, Turned, next_index hlt hmax, hlt, h]

theorem run_max {s : scene.Scene} {line : scene.Curve} (h : RunIn s line) :
    line.first.val + line.count.val ≤ Usize.max := by
  unfold RunIn at h
  have : s.curved.pieces.val.length ≤ Usize.max := by scalar_tac
  omega

/-- Whether `k` is the last piece of the run. -/
theorem last_piece {s : scene.Scene} {line : scene.Curve} (h : RunIn s line) (k far : Usize)
    (hk : InLine line k.val) (hfar : far.val = line.first.val + line.count.val) :
    core.num.Usize.saturating_add k 1#usize = far ↔
      k.val + 1 = line.first.val + line.count.val := by
  have := run_max h
  have e := sat_add_val k 1#usize
  unfold InLine at hk
  constructor
  · intro t; rw [t] at e; scalar_tac
  · intro t; scalar_tac

/-! ## A curve and a route (G007) -/

/-- The line down the middle of what a segment covers, the way the segment runs. -/
def axisOf (r : geom.Rect) : curve.CurvePiece :=
  { p0 := { x := r.x0, y := r.y0 }
    p3 := if r.x1.val - r.x0.val ≥ r.y1.val - r.y0.val then { x := r.x1, y := r.y0 }
      else { x := r.x0, y := r.y1 }
    kind := .Line
    half := 0#i32 }

theorem axis_of_spec (r : geom.Rect) (h : InRange r) : curves.axis_of r ⦃ p => p = axisOf r ⦄ := by
  unfold curves.axis_of axisOf
  apply WP.spec_bind (width_exact r h); intro w hw
  apply WP.spec_bind (height_exact r h); intro v hv
  split
  · have : r.x1.val - r.x0.val ≥ r.y1.val - r.y0.val := by scalar_tac
    simp only [WP.spec_ok, this, ite_true]
  · have : ¬ r.x1.val - r.x0.val ≥ r.y1.val - r.y0.val := by scalar_tac
    simp only [WP.spec_ok, this, ite_false]

/-- The pieces cross at 30 degrees or more, as `transverse_crossing` decides. -/
def Crosses (a b : curve.CurvePiece) : Prop := curve.transverse_crossing a b = ok true

/-- The piece comes within a unit of an item of a route and does not cross it well. -/
def ClashesItem (piece : curve.CurvePiece) (other : scene.Item) : Prop :=
  curve.curve_meets_rect_gap piece other.rect INK_GAP = ok true ∧
    (other.role = .Segment → ¬Crosses piece (axisOf other.rect))

theorem piece_clashes_spec (piece : curve.CurvePiece) (other : scene.Item)
    (h : InRange other.rect) :
    curves.piece_clashes piece other ⦃ r => (r = true ↔ ClashesItem piece other) ⦄ := by
  unfold curves.piece_clashes ClashesItem curve.curve_meets_rect
  ask gap_answer piece other.rect INK_GAP with near
  · simp [WP.spec_ok, near]
  ask role_ne_spec other.role .Segment with role
  · push_neg at role
    apply WP.spec_bind (axis_of_spec other.rect h); rintro _ rfl
    apply WP.spec_bind (answers (transverse_crossing_total piece (axisOf other.rect)))
    intro b hb
    simp only [WP.spec_ok, near, role, true_and, forall_const, Crosses, ← hb]
    cases b <;> simp
  · simp [WP.spec_ok, near, role]

/-- Some piece of the curve clashes with the item, other than at a contact that is on it. -/
def PieceOnItem (s : scene.Scene) (line : scene.Curve) (other : scene.Item) : Prop :=
  ∃ k, line.first.val ≤ k ∧ k < line.first.val + line.count.val ∧ ∃ piece,
    s.curved.pieces.val[k]? = some piece ∧ ClashesItem piece other ∧
      ¬JoinsThere s line piece other.rect

theorem pieces_clash_spec (s : scene.Scene) (line : scene.Curve) (other : scene.Item)
    (l : RunIn s line) (h : InRange other.rect) :
    curves.pieces_clash s line other ⦃ r => (r = true ↔ PieceOnItem s line other) ⦄ := by
  unfold curves.pieces_clash curves.pieces_clash_loop
  have hmax := run_max l
  let body := curves.pieces_clash_loop.body s line.item line.«from» line.to line.first line.count
    line.head line.tail other
  -- the loop starts at the first piece, so every index it reaches is at least that
  have key : ∀ i : Usize, line.first.val ≤ i.val →
      body i ⦃ r => Turned (s.curved.pieces.val[i.val]?) i (line.first.val + line.count.val)
        (fun piece => ClashesItem piece other ∧ ¬JoinsThere s line piece other.rect) r ⦄ := by
    intro i low
    simp only [body]
    unfold curves.pieces_clash_loop.body
    apply WP.spec_bind (end_of_spec s line l); intro far hfar
    split
    swap
    · exact turned_end _ _ _ _ (by scalar_tac)
    have hlt : i.val < line.first.val + line.count.val := by scalar_tac
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
    cases s.curved.pieces.val[i.val]? with
    | none => exact turned_none _ _ _ hlt hmax
    | some piece =>
      dsimp only
      ask piece_clashes_spec piece other h with c
      · exact turned_miss _ _ _ _ hlt hmax (fun t => c t.1)
      ask joins_there_spec s line piece other.rect l with j
      · exact turned_hit _ _ _ _ hlt ⟨c, j⟩
      · exact turned_miss _ _ _ _ hlt hmax (fun t => t.2 j)
  exact search_from body line.first _ (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => ClashesItem piece other ∧ ¬JoinsThere s line piece other.rect) key

/-- A head is near the item, and its tip is not on it. -/
def LooseHead (head : Option scene.Head) (target : geom.Rect) : Prop :=
  ∃ h, head = some h ∧ RectsNear h.ink target INK_GAP.val ∧ ¬PointOn target h.tip

theorem loose_head_near_spec (head : Option scene.Head) (target : geom.Rect) (hh : HeadIn head)
    (ht : InRange target) :
    curves.loose_head_near head target ⦃ r => (r = true ↔ LooseHead head target) ⦄ := by
  unfold curves.loose_head_near LooseHead
  cases head with
  | none => simp [WP.spec_ok]
  | some h =>
    dsimp only
    ask rects_near_spec h.ink target INK_GAP (hh h rfl) ht with near
    · simp [WP.spec_ok, near]
    apply WP.spec_bind (point_in_spec target h.tip); intro b hb
    simp only [WP.spec_ok, Option.some.injEq, exists_eq_left', near, true_and, ← hb]
    cases b <;> simp

/-- G007: the curve comes within a unit of a segment or a mark of a route that it does not go on
from, and does not cross it well. -/
def OnRoute (s : scene.Scene) (line : scene.Curve) (j : Nat) (other : scene.Item) : Prop :=
  (other.role = .Segment ∨ other.role = .Mark) ∧ j ≠ line.«from».val ∧ j ≠ line.to.val ∧
  (LooseHead line.head other.rect ∨ LooseHead line.tail other.rect ∨
    PieceOnItem s line other)

theorem hits_route_spec (s : scene.Scene) (line : scene.Curve) (j : Usize) (other : scene.Item)
    (l : LineOk s line) (h : InRange other.rect) :
    curves.hits_route s line j other ⦃ r => (r = true ↔ OnRoute s line j.val other) ⦄ := by
  have rest : ∀ (role : other.role = .Segment ∨ other.role = .Mark),
      (if j = line.«from» then ok false
      else if j = line.to then ok false
      else do
        let b2 ← curves.loose_head_near line.head other.rect
        if b2 = true then ok true
        else do
          let b3 ← curves.loose_head_near line.tail other.rect
          if b3 = true then ok true else curves.pieces_clash s line other)
        ⦃ r => (r = true ↔ OnRoute s line j.val other) ⦄ := by
    intro role
    unfold OnRoute
    split
    · rename_i t; simp [WP.spec_ok, t]
    rename_i t
    have t1 : j.val ≠ line.«from».val := by scalar_tac
    split
    · rename_i t; simp [WP.spec_ok, t]
    rename_i t
    have t2 : j.val ≠ line.to.val := by scalar_tac
    ask loose_head_near_spec line.head other.rect l.head h with a
    swap
    · simp [WP.spec_ok, role, t1, t2, a]
    ask loose_head_near_spec line.tail other.rect l.tail h with c
    swap
    · simp [WP.spec_ok, role, t1, t2, c]
    refine WP.spec_mono (pieces_clash_spec s line other l.run h) (fun r hr => ?_)
    rw [hr]; simp [role, t1, t2, a, c]
  unfold curves.hits_route
  ask role_ne_spec other.role .Segment with r1
  · push_neg at r1; exact rest (Or.inl r1)
  ask role_ne_spec other.role .Mark with r2
  · push_neg at r2; exact rest (Or.inr r2)
  · simp [WP.spec_ok, OnRoute, r1, r2]

/-! ## Two curves (G007) -/

/-- A head is near `head` and points at another place. -/
def ForeignHead (second : Option scene.Head) (head : scene.Head) : Prop :=
  ∃ h, second = some h ∧ RectsNear h.ink head.ink INK_GAP.val ∧ h.tip ≠ head.tip

theorem foreign_head_spec (second : Option scene.Head) (head : scene.Head) (hs : HeadIn second)
    (hh : InRange head.ink) :
    curves.clash.foreign_head second head ⦃ r => (r = true ↔ ForeignHead second head) ⦄ := by
  unfold curves.clash.foreign_head ForeignHead
  cases second with
  | none => simp [WP.spec_ok]
  | some h =>
    dsimp only
    ask rects_near_spec h.ink head.ink INK_GAP (hs h rfl) hh with near
    · simp [WP.spec_ok, near]
    apply WP.spec_bind (same_point_spec h.tip head.tip); intro b hb
    simp only [WP.spec_ok, Option.some.injEq, exists_eq_left', near, true_and, ne_eq, ← hb]
    cases b <;> simp

/-- The rectangle that is the one point `p`. -/
def spot (p : geom.Point) : geom.Rect := { x0 := p.x, y0 := p.y, x1 := p.x, y1 := p.y }

theorem on_spot (p q : geom.Point) : PointOn (spot p) q ↔ q = p := by
  obtain ⟨a, b⟩ := p
  obtain ⟨c, d⟩ := q
  unfold PointOn spot
  rw [geom.Point.mk.injEq]
  dsimp only
  constructor
  · rintro ⟨h1, h2, h3, h4⟩
    exact ⟨IScalar.eq_of_val_eq (by omega), IScalar.eq_of_val_eq (by omega)⟩
  · rintro ⟨rfl, rfl⟩; simp

/-- A piece of the curve is near `head`, other than at a contact of the curve at the tip. -/
def PassesHead (s : scene.Scene) (line : scene.Curve) (head : scene.Head) : Prop :=
  ∃ k, line.first.val ≤ k ∧ k < line.first.val + line.count.val ∧ ∃ piece,
    s.curved.pieces.val[k]? = some piece ∧
      curve.curve_meets_rect_gap piece head.ink INK_GAP = ok true ∧
      ¬JoinsThere s line piece (spot head.tip)

theorem passes_head_spec (s : scene.Scene) (line : scene.Curve) (head : scene.Head)
    (l : RunIn s line) :
    curves.clash.passes_head s line head.ink (spot head.tip)
      ⦃ r => (r = true ↔ PassesHead s line head) ⦄ := by
  unfold curves.clash.passes_head curves.clash.passes_head_loop
  have hmax := run_max l
  refine search_from (curves.clash.passes_head_loop.body s line.item line.«from» line.to line.first
    line.count line.head line.tail head.ink (spot head.tip)) line.first _
    (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => curve.curve_meets_rect_gap piece head.ink INK_GAP = ok true ∧
      ¬JoinsThere s line piece (spot head.tip)) (fun i low => ?_)
  unfold curves.clash.passes_head_loop.body
  apply WP.spec_bind (end_of_spec s line l); intro far hfar
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < line.first.val + line.count.val := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hmax
  | some piece =>
    dsimp only
    ask gap_answer piece head.ink INK_GAP with a
    · exact turned_miss _ _ _ _ hlt hmax (fun t => a t.1)
    ask joins_there_spec s line piece (spot head.tip) l with j
    · exact turned_hit _ _ _ _ hlt ⟨a, j⟩
    · exact turned_miss _ _ _ _ hlt hmax (fun t => t.2 j)

/-- The ink of `other` is near the head, other than where `other` has a contact at its tip. -/
def MeetsHead (s : scene.Scene) (other : scene.Curve) (head : scene.Head) : Prop :=
  ForeignHead other.head head ∨ ForeignHead other.tail head ∨ PassesHead s other head

/-- A head of one curve is near the other curve, other than where that has a contact at its
tip. -/
def HeadOnLine (s : scene.Scene) (line other : scene.Curve) : Prop :=
  ∃ head, (line.head = some head ∨ line.tail = some head) ∧ MeetsHead s other head

theorem head_meets_spec (s : scene.Scene) (head : Option scene.Head) (other : scene.Curve)
    (hh : HeadIn head) (l : LineOk s other) :
    curves.clash.head_meets s head other
      ⦃ r => (r = true ↔ ∃ h, head = some h ∧ MeetsHead s other h) ⦄ := by
  unfold curves.clash.head_meets
  cases head with
  | none => simp [WP.spec_ok]
  | some h =>
    dsimp only
    simp only [Option.some.injEq, exists_eq_left', MeetsHead]
    ask foreign_head_spec other.head h l.head (hh h rfl) with a
    swap
    · simp [WP.spec_ok, a]
    ask foreign_head_spec other.tail h l.tail (hh h rfl) with c
    swap
    · simp [WP.spec_ok, c]
    refine WP.spec_mono (passes_head_spec s other h l.run) (fun r hr => ?_)
    rw [hr]; simp [a, c]

theorem heads_clash_spec (s : scene.Scene) (line other : scene.Curve) (l : LineOk s line)
    (o : LineOk s other) :
    curves.clash.heads_clash s line other ⦃ r => (r = true ↔ HeadOnLine s line other) ⦄ := by
  unfold curves.clash.heads_clash HeadOnLine
  ask head_meets_spec s line.head other l.head o with a
  swap
  · obtain ⟨h, e, near⟩ := a
    simp only [WP.spec_ok, true_iff]
    exact ⟨h, Or.inl e, near⟩
  refine WP.spec_mono (head_meets_spec s line.tail other l.tail o) (fun r hr => ?_)
  rw [hr]
  constructor
  · rintro ⟨h, e, near⟩; exact ⟨h, Or.inr e, near⟩
  · rintro ⟨h, e | e, near⟩
    · exact absurd ⟨h, e, near⟩ a
    · exact ⟨h, e, near⟩

/-- Two pieces come within a unit of one another, as `pieces_meet` decides. -/
def PiecesNear (a b : curve.CurvePiece) : Prop := curve.pieces_meet a b = ok true

/-- Both pieces are at `p`. -/
def BothAt (s : scene.Scene) (piece second : curve.CurvePiece) (p : geom.Point) : Prop :=
  AtContact s piece p ∧ AtContact s second p

theorem both_at_spec (s : scene.Scene) (piece second : curve.CurvePiece) (p : geom.Point) :
    curves.clash.both_at s piece second p ⦃ r => (r = true ↔ BothAt s piece second p) ⦄ := by
  unfold curves.clash.both_at BothAt
  ask at_contact_spec s piece p with a
  · simp [WP.spec_ok, a]
  · refine WP.spec_mono (at_contact_spec s second p) (fun r hr => ?_); rw [hr]; simp [a]

/-- The two pieces are at a contact that their curves share, and the curves do not share the
other one too. -/
def SharePort (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece)
    (other : scene.Curve) (second : curve.CurvePiece) : Prop :=
  (startOf s line = startOf s other ∧ endOf s line ≠ endOf s other ∧
    BothAt s piece second (startOf s line)) ∨
  (startOf s line ≠ startOf s other ∧ endOf s line = endOf s other ∧
    BothAt s piece second (endOf s line)) ∨
  (startOf s line ≠ startOf s other ∧ endOf s line ≠ endOf s other ∧
    ((startOf s line = endOf s other ∧ endOf s line ≠ startOf s other ∧
        BothAt s piece second (startOf s line)) ∨
      (startOf s line ≠ endOf s other ∧ endOf s line = startOf s other ∧
        BothAt s piece second (endOf s line))))

/-- The cases of [`SharePort`], over any six propositions. -/
theorem port_cases (P Q R S X Y : Prop) :
    let shared := (P ∧ ¬Q ∧ X) ∨ (¬P ∧ Q ∧ Y) ∨ (¬P ∧ ¬Q ∧ ((R ∧ ¬S ∧ X) ∨ (¬R ∧ S ∧ Y)))
    (P → Q → ¬shared) ∧ (P → ¬Q → (X ↔ shared)) ∧ (¬P → Q → (Y ↔ shared)) ∧
      (¬P → ¬Q → R → S → ¬shared) ∧ (¬P → ¬Q → R → ¬S → (X ↔ shared)) ∧
      (¬P → ¬Q → ¬R → S → (Y ↔ shared)) ∧ (¬P → ¬Q → ¬R → ¬S → ¬shared) := by
  by_cases P <;> by_cases Q <;> by_cases R <;> by_cases S <;> simp [*]

theorem share_port_spec (s : scene.Scene) (line other : scene.Curve)
    (piece second : curve.CurvePiece) (l : RunIn s line) (o : RunIn s other) :
    curves.clash.share_port s (line, piece) (other, second)
      ⦃ r => (r = true ↔ SharePort s line piece other second) ⦄ := by
  obtain ⟨h1, h2, h3, h4, h5, h6, h7⟩ := port_cases (startOf s line = startOf s other)
    (endOf s line = endOf s other) (startOf s line = endOf s other)
    (endOf s line = startOf s other) (BothAt s piece second (startOf s line))
    (BothAt s piece second (endOf s line))
  have no : ¬SharePort s line piece other second →
      (ok false : Result Bool) ⦃ r => (r = true ↔ SharePort s line piece other second) ⦄ := by
    intro h; simp [WP.spec_ok, h]
  have at_start := both_at_spec s piece second (startOf s line)
  have at_end := both_at_spec s piece second (endOf s line)
  unfold curves.clash.share_port
  apply WP.spec_bind (start_contact_spec s line); rintro _ rfl
  apply WP.spec_bind (end_contact_spec s line l); rintro _ rfl
  apply WP.spec_bind (start_contact_spec s other); rintro _ rfl
  apply WP.spec_bind (end_contact_spec s other o); rintro _ rfl
  ask same_point_spec (startOf s line) (startOf s other) with a
  · ask same_point_spec (endOf s line) (endOf s other) with c
    · ask same_point_spec (startOf s line) (endOf s other) with d
      · ask same_point_spec (endOf s line) (startOf s other) with e
        · exact no (h7 a c d e)
        · exact WP.spec_mono at_end (fun _ hr => hr.trans (h6 a c d e))
      · ask same_point_spec (endOf s line) (startOf s other) with e
        · exact WP.spec_mono at_start (fun _ hr => hr.trans (h5 a c d e))
        · exact no (h4 a c d e)
    · exact WP.spec_mono at_end (fun _ hr => hr.trans (h3 a c))
  · ask same_point_spec (endOf s line) (endOf s other) with c
    · exact WP.spec_mono at_start (fun _ hr => hr.trans (h2 a c))
    · exact no (h1 a c)

/-- A piece of one curve and a piece of the other are nearer than a unit, do not cross at 30
degrees or more, and are not at a port that the two curves share. -/
def PiecesClash (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece)
    (other : scene.Curve) (second : curve.CurvePiece) : Prop :=
  PiecesNear piece second ∧ ¬Crosses piece second ∧ ¬SharePort s line piece other second

theorem piece_clashes_line_spec (s : scene.Scene) (line other : scene.Curve)
    (piece : curve.CurvePiece) (l : RunIn s line) (o : RunIn s other) :
    curves.clash.piece_clashes_line s line piece other
      ⦃ r => (r = true ↔ ∃ n, other.first.val ≤ n ∧ n < other.first.val + other.count.val ∧
        ∃ second, s.curved.pieces.val[n]? = some second ∧
          PiecesClash s line piece other second) ⦄ := by
  unfold curves.clash.piece_clashes_line curves.clash.piece_clashes_line_loop
  have hmax := run_max o
  refine search_from (curves.clash.piece_clashes_line_loop.body s line piece other.item other.«from»
    other.to other.first other.count other.head other.tail) other.first _
    (fun n => s.curved.pieces.val[n]?)
    (fun _ second => PiecesClash s line piece other second) (fun i low => ?_)
  unfold curves.clash.piece_clashes_line_loop.body
  apply WP.spec_bind (end_of_spec s other o); intro far hfar
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < other.first.val + other.count.val := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hmax
  | some second =>
    dsimp only
    ask answers (pieces_meet_total piece second) with a
    · exact turned_miss _ _ _ _ hlt hmax (fun t => a t.1)
    ask answers (transverse_crossing_total piece second) with c
    swap
    · exact turned_miss _ _ _ _ hlt hmax (fun t => t.2.1 c)
    ask share_port_spec s line other piece second l o with d
    swap
    · exact turned_miss _ _ _ _ hlt hmax (fun t => t.2.2 d)
    exact turned_hit _ _ _ _ hlt ⟨a, c, d⟩

/-- G007 between two curves. -/
def LinesClash (s : scene.Scene) (line other : scene.Curve) : Prop :=
  HeadOnLine s line other ∨ HeadOnLine s other line ∨
  ∃ k, line.first.val ≤ k ∧ k < line.first.val + line.count.val ∧
    ∃ piece, s.curved.pieces.val[k]? = some piece ∧
    ∃ n, other.first.val ≤ n ∧ n < other.first.val + other.count.val ∧
      ∃ second, s.curved.pieces.val[n]? = some second ∧ PiecesClash s line piece other second

theorem lines_clash_spec (s : scene.Scene) (line other : scene.Curve) (l : LineOk s line)
    (o : LineOk s other) :
    curves.clash.lines_clash s line other ⦃ r => (r = true ↔ LinesClash s line other) ⦄ := by
  unfold curves.clash.lines_clash LinesClash
  ask heads_clash_spec s line other l o with a
  swap
  · simp [WP.spec_ok, a]
  ask heads_clash_spec s other line o l with c
  swap
  · simp [WP.spec_ok, c]
  simp only [a, c, false_or]
  unfold curves.clash.lines_clash_loop
  have hmax := run_max l.run
  refine search_from (curves.clash.lines_clash_loop.body s line.item line.«from» line.to line.first
    line.count line.head line.tail other) line.first _ (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => ∃ n, other.first.val ≤ n ∧ n < other.first.val + other.count.val ∧
      ∃ second, s.curved.pieces.val[n]? = some second ∧
        PiecesClash s line piece other second) (fun i low => ?_)
  unfold curves.clash.lines_clash_loop.body
  apply WP.spec_bind (end_of_spec s line l.run); intro far hfar
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < line.first.val + line.count.val := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hmax
  | some piece =>
    exact turned_some _ _ _ _ _ hlt hmax
      (piece_clashes_line_spec s line other piece l.run o.run)

end Tympan.Kernel
