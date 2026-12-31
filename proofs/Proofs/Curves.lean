import Proofs.Shape
import Proofs.Crossing

/-!
# The rules about curves: what each predicate decides

`curves.rs` asks of every curve and every item, and of every two curves, whether they meet in a
way that is not allowed. Here each of those questions is given its answer over the pieces and
the heads of the scene. The questions about one piece are the ones `Curve.lean` and `Shape.lean`
are about; a claim names them as the kernel does, and the soundness theorems in
`CurvesSound.lean` say what they mean for the ink.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-! ## Loops that look for something -/

/-- What a turn of such a loop over a table gives, entry `i` being `entry`. -/
def Turned {α : Type} (entry : Option α) (i : Usize) (n : Nat) (hit : α → Prop) :
    ControlFlow Usize Bool → Prop
  | .done b => (b = true ∧ i.val < n ∧ ∃ x, entry = some x ∧ hit x) ∨ (b = false ∧ n ≤ i.val)
  | .cont i' => i.val < n ∧ i'.val = i.val + 1 ∧ ¬∃ x, entry = some x ∧ hit x

theorem next_index {i : Usize} {n : Nat} (hlt : i.val < n) (hmax : n ≤ Usize.max) :
    (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
  rw [sat_add_val]; scalar_tac

/-- The turn at an index without an entry. -/
theorem turned_none {α : Type} (i : Usize) (n : Nat) (hit : α → Prop) (hlt : i.val < n)
    (hmax : n ≤ Usize.max) :
    (do
      let i' ← lift (core.num.Usize.saturating_add i 1#usize)
      ok (cont i') : Result (ControlFlow Usize Bool)) ⦃ r => Turned none i n hit r ⦄ := by
  simp [lift, WP.spec_ok, Turned, next_index hlt hmax, hlt]

/-- The turn at an entry `x` that `ask` answers for. -/
theorem turned_some {α : Type} (x : α) (ask : Result Bool) (i : Usize) (n : Nat)
    (hit : α → Prop) (hlt : i.val < n) (hmax : n ≤ Usize.max)
    (h : ask ⦃ b => (b = true ↔ hit x) ⦄) :
    (do
      let b ← ask
      if b = true then ok (done true)
      else do
        let i' ← lift (core.num.Usize.saturating_add i 1#usize)
        ok (cont i') : Result (ControlFlow Usize Bool)) ⦃ r => Turned (some x) i n hit r ⦄ := by
  apply WP.spec_bind h
  intro b hb
  split
  · rename_i t
    simp only [WP.spec_ok, Turned]
    exact Or.inl ⟨trivial, hlt, x, rfl, hb.mp t⟩
  · rename_i t
    simp only [lift, Std.bind_ok, WP.spec_ok, Turned]
    refine ⟨hlt, next_index hlt hmax, ?_⟩
    rintro ⟨y, e, hy⟩
    cases e
    exact t (hb.mpr hy)

theorem turned_end {α : Type} (entry : Option α) (i : Usize) (n : Nat) (hit : α → Prop)
    (h : n ≤ i.val) :
    (ok (done false) : Result (ControlFlow Usize Bool)) ⦃ r => Turned entry i n hit r ⦄ := by
  simp [WP.spec_ok, Turned, h]

/-- A loop over the table `entry` that stops with `true` at the first index below `n` whose entry
is a hit. A turn may rely on its index being at or after the first. -/
theorem search_from {α : Type} (body : Usize → Result (ControlFlow Usize Bool)) (k : Usize)
    (n : Nat) (entry : Nat → Option α) (hit : Nat → α → Prop)
    (turn : ∀ i : Usize, k.val ≤ i.val →
      body i ⦃ r => Turned (entry i.val) i n (hit i.val) r ⦄) :
    loop (fun i => body i) k
      ⦃ b => (b = true ↔ ∃ i, k.val ≤ i ∧ i < n ∧ ∃ x, entry i = some x ∧ hit i x) ⦄ := by
  apply loop.spec_decr_nat
    (measure := fun i : Usize => n - i.val)
    (inv := fun i : Usize => k.val ≤ i.val ∧
      ∀ m, k.val ≤ m → m < i.val → ¬∃ x, entry m = some x ∧ hit m x)
  · rintro i ⟨h1, h2⟩
    apply WP.spec_mono (turn i h1)
    intro r hr
    cases r with
    | done b =>
      dsimp only [Turned] at hr ⊢
      rcases hr with ⟨rfl, hlt, h⟩ | ⟨rfl, hge⟩
      · exact ⟨fun _ => ⟨i.val, h1, hlt, h⟩, fun _ => rfl⟩
      · refine ⟨fun h => absurd h (by simp), ?_⟩
        rintro ⟨m, hm1, hm2, hm⟩
        exact absurd hm (h2 m hm1 (by omega))
    | cont i' =>
      obtain ⟨hlt, hi', miss⟩ := hr
      dsimp only
      refine ⟨⟨by omega, fun m hm1 hm2 => ?_⟩, by omega⟩
      by_cases h : m = i.val
      · subst h; exact miss
      · exact h2 m hm1 (by omega)
  · exact ⟨le_rfl, fun m h1 h2 => by omega⟩

/-! ## The run of a curve -/

/-- The run of a curve lies in the pieces. -/
def RunIn (s : scene.Scene) (line : scene.Curve) : Prop :=
  line.first.val + line.count.val ≤ s.curved.pieces.val.length

/-- Piece `n` is one of the curve's. -/
def InLine (line : scene.Curve) (n : Nat) : Prop :=
  line.first.val ≤ n ∧ n < line.first.val + line.count.val

theorem end_of_spec (s : scene.Scene) (line : scene.Curve) (h : RunIn s line) :
    curves.end_of line ⦃ r => r.val = line.first.val + line.count.val ⦄ := by
  unfold curves.end_of
  unfold RunIn at h
  have : s.curved.pieces.val.length ≤ Usize.max := by scalar_tac
  simp only [WP.spec_ok, sat_add_val]
  omega

/-! ## Ink and rectangles -/

/-- Some piece from `first` up to `far` comes within `gap` of `target`. -/
def PieceNear (s : scene.Scene) (target : geom.Rect) (gap : I32) (first far : Nat) : Prop :=
  ∃ n, first ≤ n ∧ n < far ∧ ∃ piece, s.curved.pieces.val[n]? = some piece ∧
    curve.curve_meets_rect_gap piece target gap = ok true

theorem gap_answer (piece : curve.CurvePiece) (target : geom.Rect) (gap : I32) :
    curve.curve_meets_rect_gap piece target gap
      ⦃ b => (b = true ↔ curve.curve_meets_rect_gap piece target gap = ok true) ⦄ := by
  obtain ⟨b, hb, _⟩ := returns (curve_meets_rect_gap_total piece target gap)
  rw [hb]; simp [WP.spec_ok]

theorem pieces_near_spec (s : scene.Scene) (first «end» : Usize) (target : geom.Rect)
    (gap : I32) :
    curves.pieces_near s first «end» target gap
      ⦃ b => (b = true ↔ PieceNear s target gap first.val «end».val) ⦄ := by
  unfold curves.pieces_near curves.pieces_near_loop
  refine search_from (curves.pieces_near_loop.body s «end» target gap) first «end».val
    (fun n => s.curved.pieces.val[n]?)
    (fun _ piece => curve.curve_meets_rect_gap piece target gap = ok true) (fun i _ => ?_)
  unfold curves.pieces_near_loop.body
  split
  swap
  · exact turned_end _ _ _ _ (by scalar_tac)
  simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
  cases s.curved.pieces.val[i.val]? with
  | none => exact turned_none _ _ _ (by scalar_tac) (by scalar_tac)
  | some piece =>
    exact turned_some _ _ _ _ _ (by scalar_tac) (by scalar_tac) (gap_answer piece target gap)

/-- Both sides of `b` are longer than nothing and `a` is closer to it than `gap` on both axes. -/
def RectsNear (a b : geom.Rect) (gap : Int) : Prop := HasArea b ∧ Close gap a b

theorem rects_near_spec (a b : geom.Rect) (gap : I32) (ha : InRange a) (hb : InRange b) :
    curves.rects_near a b gap ⦃ r => (r = true ↔ RectsNear a b gap.val) ⦄ := by
  unfold curves.rects_near RectsNear HasArea Close
  apply WP.spec_bind (width_exact b hb)
  intro w hw
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨⟨h, _⟩, _⟩; scalar_tac
  apply WP.spec_bind (height_exact b hb)
  intro h hh
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨⟨_, h⟩, _⟩; scalar_tac
  apply WP.spec_bind (gap_x_exact a b ha hb)
  intro gx hgx
  split
  swap
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    rintro ⟨_, h, _⟩; scalar_tac
  apply WP.spec_bind (gap_y_exact a b ha hb)
  intro gy hgy
  simp only [WP.spec_ok, decide_eq_true_eq]
  constructor
  · intro t; exact ⟨⟨by scalar_tac, by scalar_tac⟩, by scalar_tac, by scalar_tac⟩
  · rintro ⟨_, _, t⟩; scalar_tac

/-- The head, if there is one, is near `target`. -/
def HeadNear (head : Option scene.Head) (target : geom.Rect) (gap : Int) : Prop :=
  ∃ h, head = some h ∧ RectsNear h.ink target gap

/-- Every head there is, is an admitted rectangle. -/
def HeadIn (head : Option scene.Head) : Prop := ∀ h, head = some h → InRange h.ink

theorem head_near_spec (head : Option scene.Head) (target : geom.Rect) (gap : I32)
    (hh : HeadIn head) (ht : InRange target) :
    curves.head_near head target gap ⦃ r => (r = true ↔ HeadNear head target gap.val) ⦄ := by
  unfold curves.head_near HeadNear
  cases head with
  | none => simp [WP.spec_ok]
  | some h =>
    refine WP.spec_mono (rects_near_spec h.ink target gap (hh h rfl) ht) (fun r hr => ?_)
    rw [hr]; simp

/-- What the pass over a curve relies on. -/
structure LineOk (s : scene.Scene) (line : scene.Curve) : Prop where
  run : RunIn s line
  nonempty : 0 < line.count.val
  head : HeadIn line.head
  tail : HeadIn line.tail

theorem line_ok {s : scene.Scene} (w : WellFormed s) {k : Nat} {line : scene.Curve}
    (h : s.curved.curves.val[k]? = some line) : LineOk s line := by
  have ok := w.curved.curves k line h
  obtain ⟨it, _, _, h1, h2, _⟩ := ok.item
  exact ⟨ok.inPieces, ok.nonempty, fun x hx => (h1 x hx).1, fun x hx => (h2 x hx).1⟩

/-- A head or a piece of the curve comes within `gap` of `target`. -/
def InkNear (s : scene.Scene) (line : scene.Curve) (target : geom.Rect) (gap : I32) : Prop :=
  HeadNear line.head target gap.val ∨ HeadNear line.tail target gap.val ∨
  PieceNear s target gap line.first.val (line.first.val + line.count.val)

theorem ink_meets_spec (s : scene.Scene) (line : scene.Curve) (target : geom.Rect) (gap : I32)
    (l : LineOk s line) (ht : InRange target) :
    curves.ink_meets s line target gap ⦃ r => (r = true ↔ InkNear s line target gap) ⦄ := by
  unfold curves.ink_meets InkNear
  apply WP.spec_bind (head_near_spec line.head target gap l.head ht)
  intro b hb
  split
  · simp only [WP.spec_ok, true_iff]; exact Or.inl (hb.mp (by assumption))
  rename_i nb
  apply WP.spec_bind (head_near_spec line.tail target gap l.tail ht)
  intro b1 hb1
  split
  · simp only [WP.spec_ok, true_iff]; exact Or.inr (Or.inl (hb1.mp (by assumption)))
  rename_i nb1
  apply WP.spec_bind (end_of_spec s line l.run)
  intro far hfar
  refine WP.spec_mono (pieces_near_spec s line.first far target gap) (fun r hr => ?_)
  rw [hr, hfar]
  constructor
  · intro h; exact Or.inr (Or.inr h)
  · rintro (h | h | h)
    · exact absurd (hb.mpr h) nb
    · exact absurd (hb1.mpr h) nb1
    · exact h

/-! ## Points and contacts -/

theorem same_point_spec (a b : geom.Point) :
    curves.clash.same_point a b ⦃ r => (r = true ↔ a = b) ⦄ := by
  unfold curves.clash.same_point
  obtain ⟨ax, ay⟩ := a
  obtain ⟨bx, bY⟩ := b
  split <;> simp_all [WP.spec_ok]

/-- The point lies on the closed rectangle. -/
def PointOn (r : geom.Rect) (p : geom.Point) : Prop :=
  r.x0.val ≤ p.x.val ∧ p.x.val ≤ r.x1.val ∧ r.y0.val ≤ p.y.val ∧ p.y.val ≤ r.y1.val

theorem point_in_spec (r : geom.Rect) (p : geom.Point) :
    curves.point_in r p ⦃ b => (b = true ↔ PointOn r p) ⦄ := by
  unfold curves.point_in PointOn
  repeat' split
  all_goals simp only [WP.spec_ok, Bool.false_eq_true, false_iff, decide_eq_true_eq]
  all_goals scalar_tac

/-- Where the curve joins what it starts at. -/
def startOf (s : scene.Scene) (line : scene.Curve) : geom.Point :=
  match line.tail with
  | some tail => tail.tip
  | none => match s.curved.pieces.val[line.first.val]? with
    | some piece => piece.p0
    | none => { x := 0#i32, y := 0#i32 }

/-- Where the curve joins what it ends at. -/
def endOf (s : scene.Scene) (line : scene.Curve) : geom.Point :=
  match line.head with
  | some head => head.tip
  | none => match s.curved.pieces.val[line.first.val + line.count.val - 1]? with
    | some piece => piece.p3
    | none => { x := 0#i32, y := 0#i32 }

theorem start_contact_spec (s : scene.Scene) (line : scene.Curve) :
    curves.start_contact s line ⦃ p => p = startOf s line ⦄ := by
  unfold curves.start_contact startOf
  cases line.tail with
  | some t => simp [WP.spec_ok]
  | none =>
    simp only [slice_get_eq, vec_deref_val, Std.bind_ok]
    cases s.curved.pieces.val[line.first.val]? <;> simp [WP.spec_ok]

theorem end_contact_spec (s : scene.Scene) (line : scene.Curve) (h : RunIn s line) :
    curves.end_contact s line ⦃ p => p = endOf s line ⦄ := by
  unfold curves.end_contact endOf
  cases line.head with
  | some t => simp [WP.spec_ok]
  | none =>
    dsimp only
    apply WP.spec_bind (end_of_spec s line h)
    intro far hfar
    have hi : (core.num.Usize.saturating_sub far 1#usize).val =
        line.first.val + line.count.val - 1 := by
      rw [sat_sub_val, hfar]; rfl
    simp only [lift, slice_get_eq, vec_deref_val, Std.bind_ok, hi]
    cases s.curved.pieces.val[line.first.val + line.count.val - 1]? <;> simp [WP.spec_ok]

/-- Four clearances, as the kernel adds them up. -/
def portReach (s : scene.Scene) : I32 :=
  core.num.I32.saturating_add (core.num.I32.saturating_add s.clearance s.clearance)
    (core.num.I32.saturating_add s.clearance s.clearance)

/-- The square of four clearances every way about the contact `p`. -/
def portRect (s : scene.Scene) (p : geom.Point) : geom.Rect :=
  geom.Rect.mk (core.num.I32.saturating_sub p.x (portReach s))
    (core.num.I32.saturating_sub p.y (portReach s))
    (core.num.I32.saturating_add p.x (portReach s))
    (core.num.I32.saturating_add p.y (portReach s))

/-- All ink of the piece is in that square, as `curve_in_rect` decides. -/
def AtContact (s : scene.Scene) (piece : curve.CurvePiece) (p : geom.Point) : Prop :=
  curve.curve_in_rect piece (portRect s p) = ok true

theorem at_contact_spec (s : scene.Scene) (piece : curve.CurvePiece) (p : geom.Point) :
    curves.at_contact s piece p ⦃ r => (r = true ↔ AtContact s piece p) ⦄ := by
  unfold curves.at_contact AtContact
  simp only [lift, Std.bind_ok]
  obtain ⟨b, hb, _⟩ := returns (curve_in_rect_total piece (portRect s p))
  show curve.curve_in_rect piece (portRect s p) ⦃ _ => _ ⦄
  rw [hb]; simp [WP.spec_ok]

/-- What is at a contact is within four clearances of it on both axes. -/
theorem at_contact_near {s : scene.Scene} {piece : curve.CurvePiece} {p : geom.Point}
    (hp : PieceAdmissible piece) (hc : 0 ≤ s.clearance.val) (h : AtContact s piece p) :
    ∀ x y : ℚ, BezierSweeps piece x y →
      |x - p.x.val| ≤ 4 * s.clearance.val ∧ |y - p.y.val| ≤ 4 * s.clearance.val := by
  intro x y swept
  obtain ⟨b, hb, sound⟩ := returns (curve_in_rect_sound piece (portRect s p) hp)
  have : b = true := by simpa using hb.symm.trans h
  obtain ⟨h1, h2, h3, h4⟩ := sound this x y swept
  have reach : (portReach s).val ≤ 4 * s.clearance.val := by
    unfold portReach
    simp only [i32_sat_add]
    unfold clamp; omega
  have r0 : 0 ≤ (portReach s).val := by
    unfold portReach
    simp only [i32_sat_add]
    unfold clamp; omega
  unfold portRect at h1 h2 h3 h4
  simp only [i32_sat_add, saturating_sub_val] at h1 h2 h3 h4
  have k1 : p.x.val - 4 * s.clearance.val ≤ clamp (p.x.val - (portReach s).val) := by
    unfold clamp; scalar_tac
  have k2 : p.y.val - 4 * s.clearance.val ≤ clamp (p.y.val - (portReach s).val) := by
    unfold clamp; scalar_tac
  have k3 : clamp (p.x.val + (portReach s).val) ≤ p.x.val + 4 * s.clearance.val := by
    unfold clamp; scalar_tac
  have k4 : clamp (p.y.val + (portReach s).val) ≤ p.y.val + 4 * s.clearance.val := by
    unfold clamp; scalar_tac
  have q1 : ((p.x.val : ℚ) - 4 * s.clearance.val) ≤ clamp (p.x.val - (portReach s).val) := by
    exact_mod_cast k1
  have q2 : ((p.y.val : ℚ) - 4 * s.clearance.val) ≤ clamp (p.y.val - (portReach s).val) := by
    exact_mod_cast k2
  have q3 : (clamp (p.x.val + (portReach s).val) : ℚ) ≤ p.x.val + 4 * s.clearance.val := by
    exact_mod_cast k3
  have q4 : (clamp (p.y.val + (portReach s).val) : ℚ) ≤ p.y.val + 4 * s.clearance.val := by
    exact_mod_cast k4
  constructor <;> rw [abs_le] <;> constructor <;> linarith

/-- A contact of the curve is on `target`, and the piece is still at that contact. -/
def JoinsThere (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece)
    (target : geom.Rect) : Prop :=
  (PointOn target (startOf s line) ∧ AtContact s piece (startOf s line)) ∨
  (PointOn target (endOf s line) ∧ AtContact s piece (endOf s line))

theorem joins_there_spec (s : scene.Scene) (line : scene.Curve) (piece : curve.CurvePiece)
    (target : geom.Rect) (l : RunIn s line) :
    curves.joins_there s line piece target
      ⦃ r => (r = true ↔ JoinsThere s line piece target) ⦄ := by
  have last : (do
      let e ← curves.end_contact s line
      let b ← curves.point_in target e
      if b = true then curves.at_contact s piece e else ok false)
      ⦃ r => (r = true ↔ PointOn target (endOf s line) ∧ AtContact s piece (endOf s line)) ⦄ := by
    apply WP.spec_bind (end_contact_spec s line l); rintro _ rfl
    apply WP.spec_bind (point_in_spec target (endOf s line)); intro b hb
    cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hb ⊢
    · simp [WP.spec_ok, hb]
    · refine WP.spec_mono (at_contact_spec s piece _) (fun r hr => ?_); rw [hr]; simp [hb]
  unfold curves.joins_there JoinsThere
  apply WP.spec_bind (start_contact_spec s line); rintro _ rfl
  apply WP.spec_bind (point_in_spec target (startOf s line)); intro b hb
  cases b <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hb ⊢
  · refine WP.spec_mono last (fun r hr => ?_); rw [hr]; simp [hb]
  apply WP.spec_bind (at_contact_spec s piece (startOf s line)); intro c hc
  cases c <;> simp only [Bool.false_eq_true, ite_false, ite_true, false_iff, true_iff] at hc ⊢
  · refine WP.spec_mono last (fun r hr => ?_); rw [hr]; simp [hc]
  · simp [WP.spec_ok, hb, hc]

/-! ## A curve and a box (G006) -/

/-- Box `j` is `e`, or around it. -/
def Around (s : scene.Scene) (j e : Nat) : Prop := j = e ∨ Anc s j e

theorem around_spec (s : scene.Scene) (hs : ParentsEarlier s) (j e : Usize) :
    curves.holds s j e ⦃ r => (r = true ↔ Around s j.val e.val) ⦄ := by
  unfold curves.holds Around
  split
  · rename_i h; subst h; simp [WP.spec_ok]
  · rename_i h
    refine WP.spec_mono (is_ancestor_spec s hs j e) (fun r hr => ?_)
    have : j.val ≠ e.val := by scalar_tac
    rw [hr]; simp [this]

theorem role_ne_spec (a b : scene.Role) :
    core.cmp.PartialEq.ne.trait_default scene.Role.Insts.CoreCmpPartialEqRole a b
      ⦃ r => (r = true ↔ a ≠ b) ⦄ := by
  unfold core.cmp.PartialEq.ne.trait_default
  apply WP.spec_bind (role_eq_spec a b)
  intro r hr
  simp only [WP.spec_ok]
  cases r <;> simp_all

/-- G006: the curve comes within a unit of a box that neither is nor holds an end of it. -/
def OnForeignBox (s : scene.Scene) (line : scene.Curve) (j : Nat) (other : scene.Item) : Prop :=
  other.role = .Box ∧ ¬Around s j line.«from».val ∧ ¬Around s j line.to.val ∧
    InkNear s line other.rect INK_GAP

theorem hits_box_spec (s : scene.Scene) (hs : ParentsEarlier s) (line : scene.Curve) (j : Usize)
    (other : scene.Item) (l : LineOk s line) (hr : InRange other.rect) :
    curves.hits_box s line j other ⦃ r => (r = true ↔ OnForeignBox s line j.val other) ⦄ := by
  unfold curves.hits_box OnForeignBox
  apply WP.spec_bind (role_ne_spec _ _); intro b hb
  split
  · rename_i t; have := hb.mp t; simp [WP.spec_ok, this]
  rename_i t; have role : other.role = .Box := by by_contra h; exact t (hb.mpr h)
  apply WP.spec_bind (around_spec s hs j line.«from»); intro b1 hb1
  split
  · rename_i t; have := hb1.mp t; simp [WP.spec_ok, this]
  rename_i t1; rw [hb1] at t1
  apply WP.spec_bind (around_spec s hs j line.to); intro b2 hb2
  split
  · rename_i t; have := hb2.mp t; simp [WP.spec_ok, this]
  rename_i t2; rw [hb2] at t2
  refine WP.spec_mono (ink_meets_spec s line other.rect INK_GAP l hr) (fun r h => ?_)
  rw [h]; simp [role, t1, t2]

/-! ## A curve and a label (G008) -/

/-- Label `j` is `e`, or stands in it while the other end does not. -/
def OwnWords (s : scene.Scene) (e other j : Nat) : Prop :=
  j = e ∨ (Anc s e j ∧ ¬Anc s e other)

theorem own_words_spec (s : scene.Scene) (hs : ParentsEarlier s) (e other j : Usize) :
    curves.own_words s e other j ⦃ r => (r = true ↔ OwnWords s e.val other.val j.val) ⦄ := by
  unfold curves.own_words OwnWords
  split
  · rename_i h; subst h; simp [WP.spec_ok]
  rename_i h
  have ne : j.val ≠ e.val := by scalar_tac
  apply WP.spec_bind (is_ancestor_spec s hs e j); intro b hb
  split
  · rename_i t; have a := hb.mp t
    apply WP.spec_bind (is_ancestor_spec s hs e other); intro b1 hb1
    simp only [WP.spec_ok, ne, a, true_and, false_or, ← hb1]
    cases b1 <;> simp
  · rename_i t; rw [hb] at t; simp [WP.spec_ok, ne, t]

/-- The distance a curve keeps from label `j`: none from the words at its own ends. -/
def LabelGap (s : scene.Scene) (line : scene.Curve) (j : Nat) (gap : I32) : Prop :=
  ((OwnWords s line.«from».val line.to.val j ∨ OwnWords s line.to.val line.«from».val j) →
    gap = 0#i32) ∧
  (¬(OwnWords s line.«from».val line.to.val j ∨ OwnWords s line.to.val line.«from».val j) →
    gap = INK_GAP)

theorem gap_to_label_spec (s : scene.Scene) (hs : ParentsEarlier s) (line : scene.Curve)
    (j : Usize) : curves.gap_to_label s line j ⦃ g => LabelGap s line j.val g ⦄ := by
  unfold curves.gap_to_label LabelGap
  apply WP.spec_bind (own_words_spec s hs line.«from» line.to j); intro b hb
  split
  · rename_i t; have := hb.mp t; simp [WP.spec_ok, this]
  rename_i t; rw [hb] at t
  apply WP.spec_bind (own_words_spec s hs line.to line.«from» j); intro b1 hb1
  split
  · rename_i t1; have := hb1.mp t1; simp [WP.spec_ok, this]
  · rename_i t1; rw [hb1] at t1; simp [WP.spec_ok, t, t1]

/-- G008: the curve comes too near the room of a label. -/
def OnRoom (s : scene.Scene) (line : scene.Curve) (j : Nat) (other : scene.Item) : Prop :=
  other.role = .Label ∧ ∃ gap, LabelGap s line j gap ∧ InkNear s line (roomOf other) gap

theorem LabelGap.unique {s : scene.Scene} {line : scene.Curve} {j : Nat} {a b : I32}
    (ha : LabelGap s line j a) (hb : LabelGap s line j b) : a = b := by
  by_cases h : OwnWords s line.«from».val line.to.val j ∨ OwnWords s line.to.val line.«from».val j
  · rw [ha.1 h, hb.1 h]
  · rw [ha.2 h, hb.2 h]

theorem hits_label_spec (s : scene.Scene) (hs : ParentsEarlier s) (line : scene.Curve)
    (j : Usize) (other : scene.Item) (l : LineOk s line) (h1 : InRange other.rect)
    (h2 : InRange other.slot) :
    curves.hits_label s line j other ⦃ r => (r = true ↔ OnRoom s line j.val other) ⦄ := by
  unfold curves.hits_label OnRoom
  apply WP.spec_bind (role_ne_spec _ _); intro b hb
  split
  · rename_i t; have := hb.mp t; simp [WP.spec_ok, this]
  rename_i t; have role : other.role = .Label := by by_contra h; exact t (hb.mpr h)
  apply WP.spec_bind (room_spec other); rintro _ rfl
  apply WP.spec_bind (gap_to_label_spec s hs line j); intro gap hgap
  refine WP.spec_mono (ink_meets_spec s line _ gap l (roomOf_inRange h1 h2)) (fun r h => ?_)
  rw [h]
  refine ⟨fun h => ⟨role, gap, hgap, h⟩, ?_⟩
  rintro ⟨_, gap', hg, h⟩
  rwa [hgap.unique hg]

end Tympan.Kernel
