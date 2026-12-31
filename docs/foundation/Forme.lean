/-
  Forme: a small core of the proposed foundation, checked in Lean 4 (core only, no Mathlib).

  What is modelled
  ----------------
  A view is a tree built from leaves and three combinators:

    leaf id w h        a mark or a block of text of a known size
    beside gap a b     a to the left of b        (order on x  -> lineup)
    above  gap a b     a over b                  (order on y  -> lineup)
    frame  id pad v    a frame round v           (set / tree  -> containment)

  `size` measures bottom-up, `place` places top-down, at integer coordinates.
  Rectangles are half-open: [x, x+w) x [y, y+h).

  What is proved (all for every view, every origin; no axioms beyond Lean's own)
  ----------------------------------------------------------------------------
  T1  place_inside        every placed item is inside the rectangle its view was given
  T2  outsider_disjoint_* an item of one branch is disjoint from every item of the other
  T2' frame_holds         every item of a frame's body is inside the frame
  T3  laminar             any two placed items are disjoint, or one is a frame that holds the other
                          (the picture shows the stated nesting and no other overlap)
  T4  place_shift         placing is equivariant under translation
  T5  local_edit          replacing a subtree by one of the same size changes nothing outside it
  T6  beside_assoc        `beside` is associative for size and for placement (so a flat row is canonical)
  T7  patch_commute       patches on disjoint keys commute

  What is NOT modelled: text, breaking, links, scales, overlays, alignment other than top/left.
-/

namespace Forme

/-! ## Views, measuring, placing -/

inductive View where
  | leaf   (id : Nat) (w h : Nat)
  | beside (gap : Nat) (a b : View)
  | above  (gap : Nat) (a b : View)
  | frame  (id : Nat) (pad : Nat) (body : View)
deriving Repr

structure Item where
  id      : Nat
  isFrame : Bool
  x : Int
  y : Int
  w : Nat
  h : Nat
deriving Repr, DecidableEq

open View

def width : View → Nat
  | leaf _ w _     => w
  | beside g a b   => width a + g + width b
  | above _ a b    => max (width a) (width b)
  | frame _ p v    => width v + 2 * p

def height : View → Nat
  | leaf _ _ h     => h
  | beside _ a b   => max (height a) (height b)
  | above g a b    => height a + g + height b
  | frame _ p v    => height v + 2 * p

def place : View → Int → Int → List Item
  | leaf id w h,   x, y => [⟨id, false, x, y, w, h⟩]
  | beside g a b,  x, y => place a x y ++ place b (x + width a + g) y
  | above g a b,   x, y => place a x y ++ place b x (y + height a + g)
  | frame id p v,  x, y =>
      ⟨id, true, x, y, width v + 2 * p, height v + 2 * p⟩ :: place v (x + p) (y + p)

/-! ## Geometry -/

/-- `i` lies inside the rectangle at `(x, y)` of size `w` by `h`. -/
def InRect (i : Item) (x y : Int) (w h : Nat) : Prop :=
  x ≤ i.x ∧ i.x + i.w ≤ x + w ∧ y ≤ i.y ∧ i.y + i.h ≤ y + h

/-- Half-open rectangles that share no point (or one of them is empty on that axis). -/
def Disjoint (i j : Item) : Prop :=
  i.x + i.w ≤ j.x ∨ j.x + j.w ≤ i.x ∨ i.y + i.h ≤ j.y ∨ j.y + j.h ≤ i.y

/-- `f` is a frame and `i` lies inside it. -/
def Holds (f i : Item) : Prop :=
  f.isFrame = true ∧ InRect i f.x f.y f.w f.h

/-! ## T1: everything is placed inside the rectangle of its view -/

theorem place_inside (v : View) : ∀ (x y : Int) (i : Item),
    i ∈ place v x y → InRect i x y (width v) (height v) := by
  induction v with
  | leaf id w h =>
      intro x y i hi
      simp [place] at hi
      subst hi
      simp [InRect, width, height]
  | beside g a b iha ihb =>
      intro x y i hi
      simp only [place, List.mem_append] at hi
      have hmaxa := Nat.le_max_left (height a) (height b)
      have hmaxb := Nat.le_max_right (height a) (height b)
      cases hi with
      | inl h =>
          have := iha x y i h
          simp only [InRect, width, height] at *
          omega
      | inr h =>
          have := ihb _ _ i h
          simp only [InRect, width, height] at *
          omega
  | above g a b iha ihb =>
      intro x y i hi
      simp only [place, List.mem_append] at hi
      have hmaxa := Nat.le_max_left (width a) (width b)
      have hmaxb := Nat.le_max_right (width a) (width b)
      cases hi with
      | inl h =>
          have := iha x y i h
          simp only [InRect, width, height] at *
          omega
      | inr h =>
          have := ihb _ _ i h
          simp only [InRect, width, height] at *
          omega
  | frame id p v ih =>
      intro x y i hi
      simp only [place, List.mem_cons] at hi
      cases hi with
      | inl h =>
          subst h
          simp [InRect, width, height]
      | inr h =>
          have := ih _ _ i h
          simp only [InRect, width, height] at *
          omega

/-! ## T2: the two directions of containment fidelity -/

/-- Nothing of the right branch reaches into anything of the left branch. -/
theorem outsider_disjoint_beside (g : Nat) (a b : View) (x y : Int) (i j : Item)
    (hi : i ∈ place a x y) (hj : j ∈ place b (x + width a + g) y) : Disjoint i j := by
  have h1 := place_inside a x y i hi
  have h2 := place_inside b _ _ j hj
  simp only [InRect, Disjoint] at *
  omega

/-- Nothing of the lower branch reaches into anything of the upper branch. -/
theorem outsider_disjoint_above (g : Nat) (a b : View) (x y : Int) (i j : Item)
    (hi : i ∈ place a x y) (hj : j ∈ place b x (y + height a + g)) : Disjoint i j := by
  have h1 := place_inside a x y i hi
  have h2 := place_inside b _ _ j hj
  simp only [InRect, Disjoint] at *
  omega

/-- Every item of a frame's body is inside the frame, clear of its border by the padding. -/
theorem frame_holds (id p : Nat) (v : View) (x y : Int) (i : Item)
    (hi : i ∈ place v (x + p) (y + p)) :
    Holds ⟨id, true, x, y, width v + 2 * p, height v + 2 * p⟩ i := by
  have h := place_inside v _ _ i hi
  refine ⟨rfl, ?_⟩
  simp only [InRect] at *
  omega

/-! ## T3: the picture is laminar: no overlap that the source did not state -/

/-- Two items are apart, or one is a frame holding the other. -/
def Honest (i j : Item) : Prop := Disjoint i j ∨ Holds i j ∨ Holds j i

theorem laminar (v : View) : ∀ (x y : Int), List.Pairwise Honest (place v x y) := by
  induction v with
  | leaf id w h =>
      intro x y
      simp [place]
  | beside g a b iha ihb =>
      intro x y
      simp only [place]
      rw [List.pairwise_append]
      refine ⟨iha x y, ihb _ _, ?_⟩
      intro i hi j hj
      exact Or.inl (outsider_disjoint_beside g a b x y i j hi hj)
  | above g a b iha ihb =>
      intro x y
      simp only [place]
      rw [List.pairwise_append]
      refine ⟨iha x y, ihb _ _, ?_⟩
      intro i hi j hj
      exact Or.inl (outsider_disjoint_above g a b x y i j hi hj)
  | frame id p v ih =>
      intro x y
      simp only [place]
      rw [List.pairwise_cons]
      refine ⟨?_, ih _ _⟩
      intro j hj
      exact Or.inr (Or.inl (frame_holds id p v x y j hj))

/-! ## T4: translation -/

def shift (dx dy : Int) (i : Item) : Item := { i with x := i.x + dx, y := i.y + dy }

theorem place_shift (v : View) : ∀ (x y dx dy : Int),
    place v (x + dx) (y + dy) = (place v x y).map (shift dx dy) := by
  induction v with
  | leaf id w h =>
      intro x y dx dy
      simp [place, shift]
  | beside g a b iha ihb =>
      intro x y dx dy
      simp only [place, List.map_append]
      rw [iha x y dx dy]
      have : x + dx + (width a : Int) + (g : Int) = (x + width a + g) + dx := by omega
      rw [this, ihb _ y dx dy]
  | above g a b iha ihb =>
      intro x y dx dy
      simp only [place, List.map_append]
      rw [iha x y dx dy]
      have : y + dy + (height a : Int) + (g : Int) = (y + height a + g) + dy := by omega
      rw [this, ihb x _ dx dy]
  | frame id p v ih =>
      intro x y dx dy
      simp only [place, List.map_cons]
      have hx : x + dx + (p : Int) = (x + p) + dx := by omega
      have hy : y + dy + (p : Int) = (y + p) + dy := by omega
      rw [hx, hy, ih _ _ dx dy]
      simp [shift]

/-! ## T5: an edit that keeps a subtree's size changes nothing outside it -/

/-- A view with one hole. -/
inductive Ctx where
  | hole
  | besideL (g : Nat) (c : Ctx) (b : View)
  | besideR (g : Nat) (a : View) (c : Ctx)
  | aboveL  (g : Nat) (c : Ctx) (b : View)
  | aboveR  (g : Nat) (a : View) (c : Ctx)
  | frame   (id : Nat) (pad : Nat) (c : Ctx)

def plug : Ctx → View → View
  | .hole,          v => v
  | .besideL g c b, v => .beside g (plug c v) b
  | .besideR g a c, v => .beside g a (plug c v)
  | .aboveL g c b,  v => .above g (plug c v) b
  | .aboveR g a c,  v => .above g a (plug c v)
  | .frame id p c,  v => .frame id p (plug c v)

theorem plug_size (c : Ctx) (v v' : View)
    (hw : width v = width v') (hh : height v = height v') :
    width (plug c v) = width (plug c v') ∧ height (plug c v) = height (plug c v') := by
  induction c with
  | hole => exact ⟨hw, hh⟩
  | besideL g c b ih => simp [plug, width, height, ih.1, ih.2]
  | besideR g a c ih => simp [plug, width, height, ih.1, ih.2]
  | aboveL g c b ih => simp [plug, width, height, ih.1, ih.2]
  | aboveR g a c ih => simp [plug, width, height, ih.1, ih.2]
  | frame id p c ih => simp [plug, width, height, ih.1, ih.2]

/-- Edit locality. If `v` and `v'` have the same size, the two placements agree on everything
    before and after the hole, and the hole's content starts at the same point. -/
theorem local_edit (c : Ctx) (v v' : View)
    (hw : width v = width v') (hh : height v = height v') :
    ∀ (x y : Int), ∃ (pre post : List Item) (x0 y0 : Int),
      place (plug c v)  x y = pre ++ place v  x0 y0 ++ post ∧
      place (plug c v') x y = pre ++ place v' x0 y0 ++ post := by
  induction c with
  | hole =>
      intro x y
      exact ⟨[], [], x, y, by simp [plug], by simp [plug]⟩
  | besideL g c b ih =>
      intro x y
      obtain ⟨pre, post, x0, y0, h1, h2⟩ := ih x y
      have hs := plug_size c v v' hw hh
      refine ⟨pre, post ++ place b (x + width (plug c v) + g) y, x0, y0, ?_, ?_⟩
      · simp [plug, place, h1, List.append_assoc]
      · simp [plug, place, h2, List.append_assoc, hs.1]
  | besideR g a c ih =>
      intro x y
      obtain ⟨pre, post, x0, y0, h1, h2⟩ := ih (x + width a + g) y
      refine ⟨place a x y ++ pre, post, x0, y0, ?_, ?_⟩
      · simp [plug, place, h1, List.append_assoc]
      · simp [plug, place, h2, List.append_assoc]
  | aboveL g c b ih =>
      intro x y
      obtain ⟨pre, post, x0, y0, h1, h2⟩ := ih x y
      have hs := plug_size c v v' hw hh
      refine ⟨pre, post ++ place b x (y + height (plug c v) + g), x0, y0, ?_, ?_⟩
      · simp [plug, place, h1, List.append_assoc]
      · simp [plug, place, h2, List.append_assoc, hs.2]
  | aboveR g a c ih =>
      intro x y
      obtain ⟨pre, post, x0, y0, h1, h2⟩ := ih x (y + height a + g)
      refine ⟨place a x y ++ pre, post, x0, y0, ?_, ?_⟩
      · simp [plug, place, h1, List.append_assoc]
      · simp [plug, place, h2, List.append_assoc]
  | frame id p c ih =>
      intro x y
      obtain ⟨pre, post, x0, y0, h1, h2⟩ := ih (x + p) (y + p)
      have hs := plug_size c v v' hw hh
      refine ⟨⟨id, true, x, y, width (plug c v) + 2 * p, height (plug c v) + 2 * p⟩ :: pre,
              post, x0, y0, ?_, ?_⟩
      · simp [plug, place, h1]
      · simp [plug, place, h2, hs.1, hs.2]

/-! ## T6: `beside` is associative, so a flat row is a canonical form -/

theorem beside_assoc_size (g : Nat) (a b c : View) :
    width (beside g (beside g a b) c) = width (beside g a (beside g b c)) ∧
    height (beside g (beside g a b) c) = height (beside g a (beside g b c)) := by
  simp only [width, height]
  exact ⟨by omega, Nat.max_assoc _ _ _⟩

theorem beside_assoc_place (g : Nat) (a b c : View) (x y : Int) :
    place (beside g (beside g a b) c) x y = place (beside g a (beside g b c)) x y := by
  simp only [place, width, List.append_assoc]
  have : x + ((width a + g + width b : Nat) : Int) + (g : Int)
       = x + (width a : Int) + (g : Int) + (width b : Int) + (g : Int) := by omega
  rw [this]

/-! ## T7: patches on disjoint keys commute -/

/-- A source is a finite map from names to declarations; a patch sets, removes or leaves each name. -/
def Source (α : Type) := Nat → Option α

inductive Change (α : Type) where
  | keep
  | set (a : α)
  | remove

def Patch (α : Type) := Nat → Change α

def apply {α : Type} (p : Patch α) (s : Source α) : Source α := fun k =>
  match p k with
  | .keep   => s k
  | .set a  => some a
  | .remove => none

/-- Two patches touch disjoint names. -/
def Apart {α : Type} (p q : Patch α) : Prop :=
  ∀ k, p k = .keep ∨ q k = .keep

theorem patch_commute {α : Type} (p q : Patch α) (s : Source α) (h : Apart p q) :
    apply p (apply q s) = apply q (apply p s) := by
  funext k
  cases h k with
  | inl hp => simp [apply, hp]
  | inr hq => simp [apply, hq]

/-! ## A worked instance, evaluated by the kernel -/

def demo : View :=
  frame 100 8 (beside 12 (leaf 1 40 20) (above 6 (leaf 2 30 10) (leaf 3 50 10)))

example : width demo = 118 ∧ height demo = 42 := by decide

example : (place demo 0 0).length = 4 := by decide

end Forme

open Forme in
#print axioms place_inside
open Forme in
#print axioms laminar
open Forme in
#print axioms place_shift
open Forme in
#print axioms local_edit
open Forme in
#print axioms beside_assoc_place
open Forme in
#print axioms patch_commute
