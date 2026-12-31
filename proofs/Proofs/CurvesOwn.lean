import Proofs.CurvesEnds

/-!
# A curve and the boxes it belongs to: what each predicate decides

The fourth part of `Curves.lean`: what a curve may do at a box it ends at, and at one that holds
an end of it (G006). The piece at a contact is the first or the last of the curve; what comes
after it is beyond the contact.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## Beyond the contacts -/

/-- The first piece beyond the contacts of the curve with box `j`. -/
def beyondFirst (line : scene.Curve) (j : Nat) : Nat :=
  if j = line.«from».val then line.first.val + 1 else line.first.val

/-- The end of the pieces beyond the contacts of the curve with box `j`. -/
def beyondEnd (line : scene.Curve) (j : Nat) : Nat :=
  if j = line.to.val then line.first.val + line.count.val - 1 else line.first.val + line.count.val

theorem beyond_spec (s : scene.Scene) (line : scene.Curve) (j : Usize) (l : RunIn s line)
    (some : 0 < line.count.val) :
    curves.own.beyond line j
      ⦃ r => r.first.val = beyondFirst line j.val ∧ r.end.val = beyondEnd line j.val ⦄ := by
  unfold curves.own.beyond beyondFirst beyondEnd
  have max := run_max l
  obtain ⟨far, hf, hfar⟩ := returns (end_of_spec s line l)
  have more : (core.num.Usize.saturating_add line.first 1#usize).val = line.first.val + 1 := by
    rw [sat_add_val]; scalar_tac
  have less : (core.num.Usize.saturating_sub far 1#usize).val =
      line.first.val + line.count.val - 1 := by
    rw [sat_sub_val, hfar]; rfl
  have e1 : j = line.«from» ↔ j.val = line.«from».val := by scalar_tac
  have e2 : j = line.to ↔ j.val = line.to.val := by scalar_tac
  simp only [hf, lift, Std.bind_ok, e1, e2]
  split <;> split <;> simp_all [WP.spec_ok]

/-- Some piece of the run is such that `P`. -/
def SomePiece (s : scene.Scene) (first far : Nat) (P : curve.CurvePiece → Prop) : Prop :=
  ∃ n, first ≤ n ∧ n < far ∧ ∃ piece, s.curved.pieces.val[n]? = some piece ∧ P piece

/-! ## The outline that is drawn -/

/-- The two pieces come within a unit of one another, as `pieces_meet` decides. -/
abbrev Meets (a b : curve.CurvePiece) : Prop := curve.pieces_meet a b = ok true

/-- The piece comes near a piece of the outline; one it crosses well does not count when the
curve may cross. -/
def NearOutline (s : scene.Scene) (outline : scene.Shape) (mayCross : Bool)
    (piece : curve.CurvePiece) : Prop :=
  ∃ n, outline.envelope.first_boundary.val ≤ n ∧
    n < outline.envelope.first_boundary.val + outline.envelope.boundary_count.val ∧
    ∃ border, s.curved.boundaries.val[n]? = some border ∧ Meets piece border ∧
      ¬(mayCross = true ∧ Crosses piece border)

theorem own_crosses_spec (piece border : curve.CurvePiece) (mayCross : Bool) :
    curves.own.crosses piece border mayCross
      ⦃ r => (r = true ↔ mayCross = true ∧ Crosses piece border) ⦄ := by
  unfold curves.own.crosses Crosses
  cases mayCross
  · simp [WP.spec_ok]
  · simpa using answers (transverse_crossing_total piece border)

theorem piece_meets_outline_spec (s : scene.Scene) (piece : curve.CurvePiece)
    (outline : scene.Shape) (mayCross : Bool) (o : OutlineIn s outline) :
    curves.own.piece_meets_outline s piece outline mayCross
      ⦃ r => (r = true ↔ NearOutline s outline mayCross piece) ⦄ := by
  unfold curves.own.piece_meets_outline curves.own.piece_meets_outline_loop
  have h1 := o.boundaries
  have hmax : s.curved.boundaries.val.length ≤ Usize.max := by scalar_tac
  simp only [lift, Std.bind_ok]
  have hend : (core.num.Usize.saturating_add outline.envelope.first_boundary
      outline.envelope.boundary_count).val =
      outline.envelope.first_boundary.val + outline.envelope.boundary_count.val := by
    rw [sat_add_val]; omega
  generalize core.num.Usize.saturating_add outline.envelope.first_boundary
    outline.envelope.boundary_count = far at hend ⊢
  unfold NearOutline
  rw [← hend]
  refine search_from (curves.own.piece_meets_outline_loop.body s piece mayCross far)
    outline.envelope.first_boundary _ (fun n => s.curved.boundaries.val[n]?)
    (fun _ border => Meets piece border ∧ ¬(mayCross = true ∧ Crosses piece border))
    (fun i _ => ?_)
  unfold curves.own.piece_meets_outline_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  have hlt : i.val < far.val := by scalar_tac
  have hm : far.val ≤ Usize.max := by scalar_tac
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.boundaries.val[i.val]? with
  | none => exact turned_none _ _ _ hlt hm
  | some border =>
    dsimp only
    ask answers (pieces_meet_total piece border) with near
    · exact turned_miss _ _ _ _ hlt hm (fun t => near t.1)
    ask own_crosses_spec piece border mayCross with c
    · exact turned_hit _ _ _ _ hlt ⟨near, c⟩
    · exact turned_miss _ _ _ _ hlt hm (fun t => t.2 c)

theorem meets_outline_spec (s : scene.Scene) (run : curves.own.Beyond) (outline : scene.Shape)
    (mayCross : Bool) (o : OutlineIn s outline) :
    curves.own.meets_outline s run outline mayCross
      ⦃ r => (r = true ↔ SomePiece s run.first.val run.end.val
        (NearOutline s outline mayCross)) ⦄ := by
  unfold curves.own.meets_outline curves.own.meets_outline_loop
  refine search_from (curves.own.meets_outline_loop.body s run.end outline mayCross) run.first
    run.end.val (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => NearOutline s outline mayCross piece) (fun i _ => ?_)
  unfold curves.own.meets_outline_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ (by scalar_tac) (by scalar_tac)
  | some piece =>
    exact turned_some _ _ _ _ _ (by scalar_tac) (by scalar_tac)
      (piece_meets_outline_spec s piece outline mayCross o)

/-! ## In and out of a rectangle -/

/-- The point lies in the open rectangle. -/
def StrictlyOn (r : geom.Rect) (p : geom.Point) : Prop :=
  r.x0.val < p.x.val ∧ p.x.val < r.x1.val ∧ r.y0.val < p.y.val ∧ p.y.val < r.y1.val

theorem strictly_in_spec (r : geom.Rect) (p : geom.Point) :
    curves.own.strictly_in r p ⦃ b => (b = true ↔ StrictlyOn r p) ⦄ := by
  unfold curves.own.strictly_in StrictlyOn
  repeat' split
  all_goals simp only [WP.spec_ok, Bool.false_eq_true, false_iff, decide_eq_true_eq]
  all_goals scalar_tac

/-- An end of the piece is not in the open rectangle. -/
def EndsOutside (r : geom.Rect) (piece : curve.CurvePiece) : Prop :=
  ¬(StrictlyOn r piece.p0 ∧ StrictlyOn r piece.p3)

theorem ends_outside_spec (piece : curve.CurvePiece) (r : geom.Rect) :
    curves.own.ends_outside piece r ⦃ b => (b = true ↔ EndsOutside r piece) ⦄ := by
  unfold curves.own.ends_outside EndsOutside
  ask strictly_in_spec r piece.p0 with a
  · simp [WP.spec_ok, a]
  apply WP.spec_bind (strictly_in_spec r piece.p3); intro c hc
  simp only [WP.spec_ok, a, true_and, ← hc]
  cases c <;> simp

theorem leaves_rect_spec (s : scene.Scene) (run : curves.own.Beyond) (r : geom.Rect) :
    curves.own.leaves_rect s run r
      ⦃ b => (b = true ↔ SomePiece s run.first.val run.end.val (EndsOutside r)) ⦄ := by
  unfold curves.own.leaves_rect curves.own.leaves_rect_loop
  refine search_from (curves.own.leaves_rect_loop.body s run.end r) run.first
    run.end.val (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => EndsOutside r piece) (fun i _ => ?_)
  unfold curves.own.leaves_rect_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ (by scalar_tac) (by scalar_tac)
  | some piece =>
    exact turned_some _ _ _ _ _ (by scalar_tac) (by scalar_tac) (ends_outside_spec piece r)

/-- The middle of a piece: the same curve without its width. -/
def middleOf (piece : curve.CurvePiece) : curve.CurvePiece := { piece with half := 0#i32 }

/-- Ink of the piece may be out of the rectangle; `thin` asks that of its middle only. -/
def PieceOut (r : geom.Rect) (thin : Bool) (piece : curve.CurvePiece) : Prop :=
  ¬curve.curve_in_rect (if thin then middleOf piece else piece) r = ok true

theorem piece_out_spec (piece : curve.CurvePiece) (r : geom.Rect) (thin : Bool) :
    curves.own.piece_out piece r thin ⦃ b => (b = true ↔ PieceOut r thin piece) ⦄ := by
  unfold curves.own.piece_out PieceOut middleOf
  cases thin
  · simp only [Bool.false_eq_true, ite_false, Std.bind_ok]
    apply WP.spec_bind (answers (curve_in_rect_total piece r)); intro b hb
    simp only [WP.spec_ok, ← hb]; cases b <;> simp
  · simp only [ite_true, Std.bind_ok]
    apply WP.spec_bind (answers (curve_in_rect_total { piece with half := 0#i32 } r)); intro b hb
    simp only [WP.spec_ok, ← hb]; cases b <;> simp

theorem some_out_spec (s : scene.Scene) (run : curves.own.Beyond) (r : geom.Rect) (thin : Bool) :
    curves.own.some_out s run r thin
      ⦃ b => (b = true ↔ SomePiece s run.first.val run.end.val (PieceOut r thin)) ⦄ := by
  unfold curves.own.some_out curves.own.some_out_loop
  refine search_from (curves.own.some_out_loop.body s run.end r thin) run.first
    run.end.val (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => PieceOut r thin piece) (fun i _ => ?_)
  unfold curves.own.some_out_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ (by scalar_tac) (by scalar_tac)
  | some piece =>
    exact turned_some _ _ _ _ _ (by scalar_tac) (by scalar_tac) (piece_out_spec piece r thin)

/-! ## A box the curve ends at -/

/-- Box `e` has no outline of its own. -/
def Plain (s : scene.Scene) (e : Nat) : Prop :=
  ∀ outline : scene.Shape, outline ∈ s.curved.shapes.val → outline.item.val ≠ e

/-- The curve comes near the outline of box `j` beyond its contacts, or reaches the slot, or is
nowhere outside the rectangle. -/
def BackToOutline (s : scene.Scene) (line : scene.Curve) (j : Nat) (outline : scene.Shape)
    (box : scene.Item) : Prop :=
  PieceNear s box.slot 0#i32 line.first.val (line.first.val + line.count.val) ∨
  SomePiece s (beyondFirst line j) (beyondEnd line j) (NearOutline s outline false) ∨
  (beyondFirst line j < beyondEnd line j ∧
    ¬SomePiece s (beyondFirst line j) (beyondEnd line j) (EndsOutside box.rect))

/-- What asks the outline of box `j` if it has one, else its rectangle. -/
def ByOutline (s : scene.Scene) (j : Nat) (drawn : scene.Shape → Prop) (plain : Prop) : Prop :=
  (∃ outline, IsShapeOf s j outline ∧ drawn outline) ∨ (Plain s j ∧ plain)

theorem by_outline_spec (s : scene.Scene) (w : WellFormed s) (j : Usize)
    (a : Result Bool) (f : scene.Shape → Result Bool) (drawn : scene.Shape → Prop) (plain : Prop)
    (ha : a ⦃ r => (r = true ↔ plain) ⦄)
    (hf : ∀ outline, OutlineIn s outline → f outline ⦃ r => (r = true ↔ drawn outline) ⦄) :
    (do
      let o ← curves.ends.shape_of s j
      match o with
      | none => a
      | some outline => f outline) ⦃ r => (r = true ↔ ByOutline s j.val drawn plain) ⦄ := by
  unfold ByOutline
  apply WP.spec_bind (shape_of_spec s j)
  rintro r ⟨some_iff, none_iff⟩
  cases r with
  | none =>
    have no := none_iff.mp rfl
    refine WP.spec_mono ha (fun b hb => ?_)
    rw [hb]
    constructor
    · intro h; exact Or.inr ⟨no, h⟩
    · rintro (⟨outline, h, _⟩ | ⟨_, h⟩)
      · exact absurd ((some_iff outline).mpr h) (by simp)
      · exact h
  | some outline =>
    have is := (some_iff outline).mp rfl
    refine WP.spec_mono (hf outline (is.inTables w)) (fun b hb => ?_)
    rw [hb]
    constructor
    · intro h; exact Or.inl ⟨outline, is, h⟩
    · rintro (⟨o, h, d⟩ | ⟨h, _⟩)
      · rwa [h.unique is] at d
      · exact absurd (none_iff.mpr h) (by simp)

theorem back_to_outline_spec (s : scene.Scene) (line : scene.Curve) (j : Nat)
    (run : curves.own.Beyond) (outline : scene.Shape) (box : scene.Item) (l : RunIn s line)
    (o : OutlineIn s outline) (h1 : run.first.val = beyondFirst line j)
    (h2 : run.end.val = beyondEnd line j) :
    curves.own.back_to_outline s line run outline box
      ⦃ r => (r = true ↔ BackToOutline s line j outline box) ⦄ := by
  unfold curves.own.back_to_outline BackToOutline
  rw [← h1, ← h2]
  apply WP.spec_bind (end_of_spec s line l); intro far hfar
  rw [← hfar]
  ask pieces_near_spec s line.first far box.slot 0#i32 with a
  swap
  · simp [WP.spec_ok, a]
  ask meets_outline_spec s run outline false o with c
  swap
  · simp [WP.spec_ok, c]
  split
  · rename_i lt
    have lt' : run.first.val < run.end.val := by scalar_tac
    apply WP.spec_bind (leaves_rect_spec s run box.rect); intro b hb
    simp only [WP.spec_ok, a, c, false_or, lt', true_and, ← hb]
    cases b <;> simp
  · rename_i lt
    have lt' : ¬ run.first.val < run.end.val := by scalar_tac
    simp [WP.spec_ok, a, c, lt']

/-- The curve leaves box `j` outward and comes near it again: with the head at its other end, or
with a piece beyond its contacts. -/
def ComesBack (s : scene.Scene) (line : scene.Curve) (j : Nat) (box : scene.Item) : Prop :=
  (j ≠ line.to.val ∧ HeadNear line.head box.rect INK_GAP.val) ∨
  (j ≠ line.«from».val ∧ HeadNear line.tail box.rect INK_GAP.val) ∨
  ByOutline s j (fun outline => BackToOutline s line j outline box)
    (PieceNear s box.rect INK_GAP (beyondFirst line j) (beyondEnd line j))

theorem comes_back_spec (s : scene.Scene) (w : WellFormed s) (line : scene.Curve) (j : Usize)
    (box : scene.Item) (l : LineOk s line) (hr : InRange box.rect) :
    curves.own.comes_back s line j box ⦃ r => (r = true ↔ ComesBack s line j.val box) ⦄ := by
  unfold curves.own.comes_back ComesBack
  have rest : (do
      let run ← curves.own.beyond line j
      let o ← curves.ends.shape_of s j
      match o with
      | none => curves.pieces_near s run.first run.end box.rect INK_GAP
      | some outline => curves.own.back_to_outline s line run outline box)
      ⦃ r => (r = true ↔ ByOutline s j.val (fun outline => BackToOutline s line j.val outline box)
        (PieceNear s box.rect INK_GAP (beyondFirst line j.val) (beyondEnd line j.val))) ⦄ := by
    apply WP.spec_bind (beyond_spec s line j l.run l.nonempty); rintro run ⟨h1, h2⟩
    refine by_outline_spec s w j _ _ _ _ ?_
      (fun outline o => back_to_outline_spec s line j.val run outline box l.run o h1 h2)
    rw [← h1, ← h2]
    exact pieces_near_spec s run.first run.end box.rect INK_GAP
  have n1 : (j != line.to) = true ↔ j.val ≠ line.to.val := by simp
  have n2 : (j != line.«from») = true ↔ j.val ≠ line.«from».val := by simp
  have second : (if (j != line.«from») = true then do
        let b1 ← curves.head_near line.tail box.rect INK_GAP
        if b1 = true then ok true else do
          let run ← curves.own.beyond line j
          let o ← curves.ends.shape_of s j
          match o with
          | none => curves.pieces_near s run.first run.end box.rect INK_GAP
          | some outline => curves.own.back_to_outline s line run outline box
      else do
        let run ← curves.own.beyond line j
        let o ← curves.ends.shape_of s j
        match o with
        | none => curves.pieces_near s run.first run.end box.rect INK_GAP
        | some outline => curves.own.back_to_outline s line run outline box)
      ⦃ r => (r = true ↔ (j.val ≠ line.«from».val ∧ HeadNear line.tail box.rect INK_GAP.val) ∨
        ByOutline s j.val (fun outline => BackToOutline s line j.val outline box)
          (PieceNear s box.rect INK_GAP (beyondFirst line j.val) (beyondEnd line j.val))) ⦄ := by
    split
    · rename_i t; have t := n2.mp t
      ask head_near_spec line.tail box.rect INK_GAP l.tail hr with a
      · refine WP.spec_mono rest (fun r h => ?_); rw [h]; simp [a]
      · simp [WP.spec_ok, t, a]
    · rename_i t; rw [n2] at t
      refine WP.spec_mono rest (fun r h => ?_); rw [h]; simp only [t, false_and, false_or]
  split
  · rename_i t; have t := n1.mp t
    ask head_near_spec line.head box.rect INK_GAP l.head hr with a
    · refine WP.spec_mono second (fun r h => ?_); rw [h]; simp [a]
    · simp [WP.spec_ok, t, a]
  · rename_i t; rw [n1] at t
    refine WP.spec_mono second (fun r h => ?_); rw [h]; simp only [t, false_and, false_or]

/-- The curve goes into box `j` and gets out of it, or onto its border beyond the contact: with
the middle of any piece, or with the ink of a piece beyond the contact. -/
def GetsOut (s : scene.Scene) (line : scene.Curve) (j : Nat) (box : scene.Item) : Prop :=
  SomePiece s line.first.val (line.first.val + line.count.val) (PieceOut box.rect true) ∨
  ByOutline s j (fun outline => SomePiece s (beyondFirst line j) (beyondEnd line j)
      (NearOutline s outline false))
    (SomePiece s (beyondFirst line j) (beyondEnd line j) (PieceOut box.slot false))

theorem gets_out_spec (s : scene.Scene) (w : WellFormed s) (line : scene.Curve) (j : Usize)
    (box : scene.Item) (l : LineOk s line) :
    curves.own.gets_out s line j box ⦃ r => (r = true ↔ GetsOut s line j.val box) ⦄ := by
  unfold curves.own.gets_out GetsOut
  apply WP.spec_bind (end_of_spec s line l.run); intro far hfar
  rw [← hfar]
  ask some_out_spec s { first := line.first, «end» := far } box.rect true with a
  swap
  · simp only [WP.spec_ok, true_iff]; exact Or.inl a
  apply WP.spec_bind (beyond_spec s line j l.run l.nonempty); rintro run ⟨h1, h2⟩
  rw [← h1, ← h2]
  refine WP.spec_mono (by_outline_spec s w j _ _
    (fun outline => SomePiece s run.first.val run.end.val (NearOutline s outline false))
    (SomePiece s run.first.val run.end.val (PieceOut box.slot false))
    (some_out_spec s run box.slot false)
    (fun outline o => meets_outline_spec s run outline false o)) (fun r h => ?_)
  rw [h]
  constructor
  · exact Or.inr
  · rintro (t | t)
    · exact absurd t a
    · exact t

/-- Box `j` holds an end of the curve. -/
def HoldsCurveEnd (s : scene.Scene) (line : scene.Curve) (j : Nat) : Prop :=
  Anc s j line.«from».val ∨ Anc s j line.to.val

theorem goes_inward_spec (s : scene.Scene) (hs : ParentsEarlier s) (line : scene.Curve)
    (j : Usize) :
    curves.own.goes_inward s line j ⦃ r => (r = true ↔ HoldsCurveEnd s line j.val) ⦄ := by
  unfold curves.own.goes_inward HoldsCurveEnd
  ask is_ancestor_spec s hs j line.«from» with a
  · refine WP.spec_mono (is_ancestor_spec s hs j line.to) (fun r h => ?_); rw [h]; simp [a]
  · simp [WP.spec_ok, a]

/-- What a curve may not do at box `j` that it ends at. -/
def WrongAtEnd (s : scene.Scene) (line : scene.Curve) (j : Nat) (box : scene.Item) : Prop :=
  (HoldsCurveEnd s line j ∧ GetsOut s line j box) ∨ (¬HoldsCurveEnd s line j ∧ ComesBack s line j box)

theorem wrong_at_end_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (line : scene.Curve) (j : Usize) (box : scene.Item) (l : LineOk s line)
    (hr : InRange box.rect) :
    curves.own.wrong_at_end s line j box ⦃ r => (r = true ↔ WrongAtEnd s line j.val box) ⦄ := by
  unfold curves.own.wrong_at_end WrongAtEnd
  ask goes_inward_spec s hs line j with a
  · refine WP.spec_mono (comes_back_spec s w line j box l hr) (fun r h => ?_); rw [h]; simp [a]
  · refine WP.spec_mono (gets_out_spec s w line j box l) (fun r h => ?_); rw [h]; simp [a]

/-! ## A box round an end -/

/-- Some piece of the curve comes near a side of a border and does not cross it well. -/
def Along (s : scene.Scene) (line : scene.Curve) (side : geom.Rect) : Prop :=
  SomePiece s line.first.val (line.first.val + line.count.val) (fun piece =>
    curve.curve_meets_rect_gap piece side INK_GAP = ok true ∧ ¬Crosses piece (axisOf side))

theorem along_spec (s : scene.Scene) (line : scene.Curve) (side : geom.Rect) (l : RunIn s line)
    (h : InRange side) :
    curves.own.along s line side ⦃ r => (r = true ↔ Along s line side) ⦄ := by
  unfold curves.own.along curves.own.along_loop
  have hmax := run_max l
  refine search_from (curves.own.along_loop.body s line.item line.«from» line.to line.first
    line.count line.head line.tail side) line.first _ (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => curve.curve_meets_rect_gap piece side INK_GAP = ok true ∧
      ¬Crosses piece (axisOf side)) (fun i _ => ?_)
  unfold curves.own.along_loop.body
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
    ask gap_answer piece side INK_GAP with near
    · exact turned_miss _ _ _ _ hlt hmax (fun t => near t.1)
    apply WP.spec_bind (axis_of_spec side h); rintro _ rfl
    ask answers (transverse_crossing_total piece (axisOf side)) with c
    · exact turned_hit _ _ _ _ hlt ⟨near, c⟩
    · exact turned_miss _ _ _ _ hlt hmax (fun t => t.2 c)

/-- The four sides of the border of a box: what its rectangle has and its slot has not. -/
def borderOf (outer inner : geom.Rect) : List geom.Rect :=
  [{ outer with y1 := inner.y0 }, { outer with y0 := inner.y1 },
    { outer with x1 := inner.x0 }, { outer with x0 := inner.x1 }]

theorem border_inRange {outer inner : geom.Rect} (h1 : InRange outer) (h2 : InRange inner) :
    ∀ side ∈ borderOf outer inner, InRange side := by
  obtain ⟨a, b, c, d⟩ := h1
  obtain ⟨a', b', c', d'⟩ := h2
  intro side hs
  simp only [borderOf, List.mem_cons, List.not_mem_nil, or_false] at hs
  rcases hs with rfl | rfl | rfl | rfl
  · exact ⟨a, b, c, b'⟩
  · exact ⟨a, d', c, d⟩
  · exact ⟨a, b, a', d⟩
  · exact ⟨c', b, c, d⟩

theorem along_sides_spec (s : scene.Scene) (line : scene.Curve) (outer inner : geom.Rect)
    (l : RunIn s line) (h1 : InRange outer) (h2 : InRange inner) :
    curves.own.along_sides s line outer inner
      ⦃ r => (r = true ↔ ∃ side ∈ borderOf outer inner, Along s line side) ⦄ := by
  have wide := border_inRange h1 h2
  unfold curves.own.along_sides
  unfold borderOf at wide ⊢
  simp only [List.mem_cons, List.not_mem_nil, or_false, exists_eq_or_imp, exists_eq_left]
  ask along_spec s line _ l (wide _ (by simp)) with a
  swap
  · simp [WP.spec_ok, a]
  ask along_spec s line _ l (wide _ (by simp)) with b
  swap
  · simp [WP.spec_ok, b]
  ask along_spec s line _ l (wide _ (by simp)) with c
  swap
  · simp [WP.spec_ok, c]
  refine WP.spec_mono (along_spec s line _ l (wide _ (by simp))) (fun r h => ?_)
  rw [h]; simp [a, b, c]

/-- The curve runs along the border of box `j`: near its drawn outline, or near a side of its
border, without crossing it at 30 degrees or more. -/
def RunsAlongBorder (s : scene.Scene) (line : scene.Curve) (j : Nat) (box : scene.Item) : Prop :=
  ByOutline s j (fun outline => SomePiece s (beyondFirst line j) (beyondEnd line j)
      (NearOutline s outline true))
    (∃ side ∈ borderOf box.rect box.slot, Along s line side)

theorem runs_along_spec (s : scene.Scene) (w : WellFormed s) (line : scene.Curve) (j : Usize)
    (box : scene.Item) (l : LineOk s line) (h1 : InRange box.rect) (h2 : InRange box.slot) :
    curves.own.runs_along s line j box ⦃ r => (r = true ↔ RunsAlongBorder s line j.val box) ⦄ := by
  unfold curves.own.runs_along RunsAlongBorder
  refine by_outline_spec s w j _ _ _ _ (along_sides_spec s line box.rect box.slot l.run h1 h2)
    (fun outline o => ?_)
  apply WP.spec_bind (beyond_spec s line j l.run l.nonempty); rintro run ⟨e1, e2⟩
  rw [← e1, ← e2]
  exact meets_outline_spec s run outline true o

/-! ## Every box -/

/-- Box `j` is an end of the curve. -/
def IsCurveEnd (line : scene.Curve) (j : Nat) : Prop := j = line.«from».val ∨ j = line.to.val

/-- G006: the curve comes within a unit of a box that has nothing to do with it, or does at one
that it ends at, or that holds an end of it, what it may not. -/
def CurveOnBox (s : scene.Scene) (line : scene.Curve) (j : Nat) (box : scene.Item) : Prop :=
  OnForeignBox s line j box ∨
  (box.role = .Box ∧ IsCurveEnd line j ∧ WrongAtEnd s line j box) ∨
  (box.role = .Box ∧ ¬IsCurveEnd line j ∧ HoldsCurveEnd s line j ∧ RunsAlongBorder s line j box)

theorem hits_box_spec (s : scene.Scene) (w : WellFormed s) (hs : ParentsEarlier s)
    (line : scene.Curve) (j : Usize) (box : scene.Item) (l : LineOk s line)
    (h1 : InRange box.rect) (h2 : InRange box.slot) :
    curves.hits_box s line j box ⦃ r => (r = true ↔ CurveOnBox s line j.val box) ⦄ := by
  unfold curves.hits_box CurveOnBox OnForeignBox Around
  apply WP.spec_bind (role_ne_spec _ _); intro b hb
  split
  · rename_i t; have := hb.mp t; simp [WP.spec_ok, this]
  rename_i t; have role : box.role = .Box := by by_contra h; exact t (hb.mpr h)
  simp only [role, true_and]
  split
  · rename_i e
    have e : j.val = line.«from».val := by scalar_tac
    refine WP.spec_mono (wrong_at_end_spec s w hs line j box l h1) (fun r h => ?_)
    rw [h]; simp [IsCurveEnd, e]
  rename_i n1
  have n1 : j.val ≠ line.«from».val := by scalar_tac
  split
  · rename_i e
    have e : j.val = line.to.val := by scalar_tac
    refine WP.spec_mono (wrong_at_end_spec s w hs line j box l h1) (fun r h => ?_)
    rw [h]; simp [IsCurveEnd, e]
  rename_i n2
  have n2 : j.val ≠ line.to.val := by scalar_tac
  have no : ¬IsCurveEnd line j.val := by simp [IsCurveEnd, n1, n2]
  ask is_ancestor_spec s hs j line.«from» with a
  swap
  · refine WP.spec_mono (runs_along_spec s w line j box l h1 h2) (fun r h => ?_)
    rw [h]; simp [no, HoldsCurveEnd, a]
  ask is_ancestor_spec s hs j line.to with c
  swap
  · refine WP.spec_mono (runs_along_spec s w line j box l h1 h2) (fun r h => ?_)
    rw [h]; simp [no, HoldsCurveEnd, a, c]
  refine WP.spec_mono (ink_meets_spec s line box.rect INK_GAP l h1) (fun r h => ?_)
  rw [h]; simp [no, HoldsCurveEnd, a, c, n1, n2]

end Tympan.Kernel
