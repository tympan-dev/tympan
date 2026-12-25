import Proofs.Geom
import Proofs.Std

/-!
# Track sizing (T4)

`size_tracks` places the tracks one after another: `tracks_fit` says what size each takes,
`tracks_tile` where each lies, `tracks_placed` that it does so whenever it can, and
`size_tracks_total` that it returns on every input.
-/

open Aeneas Aeneas.Std Result ControlFlow
open tympan_kernel

namespace Tympan.Kernel

/-- The size a track takes: the fixed one if it has one. -/
def trackSize (t : tracks.Track) : Int := (t.fixed.getD t.content).val

/-- A track that can be placed: no negative content, and a fixed size that holds it. -/
def TrackOk (t : tracks.Track) : Prop :=
  0 ≤ t.content.val ∧ ∀ f, t.fixed = some f → t.content.val ≤ f.val

theorem TrackOk.size {t : tracks.Track} (h : TrackOk t) : t.content.val ≤ trackSize t ∧ 0 ≤ trackSize t := by
  obtain ⟨h0, h1⟩ := h
  unfold trackSize
  cases e : t.fixed with
  | none => simp; omega
  | some f => have := h1 f e; simp; omega

def sizeAt (rows : List tracks.Track) (k : Nat) : Int := (rows[k]?.map trackSize).getD 0

def gapAt (gaps : List I32) (k : Nat) : Int := (gaps[k]?.map (·.val)).getD 0

/-- Where track `i` ends: the origin, every size up to its own and every gap before it. -/
def farOf (origin : Int) (rows : List tracks.Track) (gaps : List I32) (i : Nat) : Int :=
  origin + (∑ k ∈ Finset.range (i + 1), sizeAt rows k) + ∑ k ∈ Finset.range i, gapAt gaps k

/-- What holds of track `i` once placed at `p`. -/
structure Lies (origin : Int) (rows : List tracks.Track) (gaps : List I32) (i : Nat)
    (p : tracks.Placed) : Prop where
  track : ∃ t, rows[i]? = some t ∧ TrackOk t ∧ p.«end».val - p.start.val = trackSize t
  gap : 0 < i → ∃ g, gaps[i - 1]? = some g ∧ 0 ≤ g.val
  far : p.«end».val = farOf origin rows gaps i
  start : p.start.val = p.«end».val - sizeAt rows i
  low : -limit ≤ p.start.val
  high : p.«end».val ≤ limit

/-- The near offset the next track starts from. -/
def cursorAt (origin : Int) (rows : List tracks.Track) (gaps : List I32) : Nat → Int
  | 0 => origin
  | i + 1 => farOf origin rows gaps i

theorem far_from_cursor (origin : Int) (rows : List tracks.Track) (gaps : List I32) (i : Nat) :
    farOf origin rows gaps i =
      cursorAt origin rows gaps i + (if 0 < i then gapAt gaps (i - 1) else 0) + sizeAt rows i := by
  cases i with
  | zero => simp [farOf, cursorAt]
  | succ n =>
    simp only [farOf, cursorAt, Nat.zero_lt_succ, ite_true, Nat.add_sub_cancel]
    rw [Finset.sum_range_succ (sizeAt rows) (n + 1), Finset.sum_range_succ (gapAt gaps) n]
    omega

/-! ## The steps -/

theorem advance_spec (a b : I32) :
    tracks.advance a b ⦃ r => match r with
      | .Ok far => far.val = a.val + b.val ∧ far.val ≤ limit
      | .Err _ => ¬(-limit ≤ a.val + b.val ∧ a.val + b.val ≤ limit) ⦄ := by
  unfold tracks.advance
  have h := I32.checked_add_bv_spec a b
  simp only [lift, Std.bind_ok]
  cases e : core.num.checked_add_IScalar a b with
  | none =>
    have e' : I32.checked_add a b = none := e
    rw [e] at h
    simp only [e', WP.spec_ok]
    unfold limit
    intro hc
    apply h
    constructor <;> scalar_tac
  | some z =>
    have e' : I32.checked_add a b = some z := e
    rw [e] at h
    simp only [e']
    apply WP.spec_bind coord_limit_val
    intro l hl
    have hz : z.val = a.val + b.val := h.2.2.1
    split
    · simp only [WP.spec_ok]
      exact ⟨hz, by scalar_tac⟩
    · simp only [WP.spec_ok]
      intro hc
      have : ¬z.val ≤ limit := by scalar_tac
      omega

theorem size_of_track_spec (i : Usize) (t : tracks.Track) :
    tracks.size_of_track i t ⦃ r => match r with
      | .Ok s => TrackOk t ∧ s.val = trackSize t
      | .Err _ => ¬TrackOk t ⦄ := by
  unfold tracks.size_of_track
  split
  · simp only [WP.spec_ok]
    intro h
    have := h.1
    scalar_tac
  have c : 0 ≤ t.content.val := by scalar_tac
  cases e : t.fixed with
  | none =>
    simp only [WP.spec_ok]
    refine ⟨⟨c, ?_⟩, by simp [trackSize, e]⟩
    intro f hf; rw [e] at hf; cases hf
  | some f =>
    dsimp only
    split
    · simp only [WP.spec_ok]
      intro h
      have := h.2 f e
      scalar_tac
    split
    · simp only [WP.spec_ok]
      intro h
      have := h.2 f e
      scalar_tac
    · simp only [WP.spec_ok]
      refine ⟨⟨c, ?_⟩, by simp [trackSize, e]⟩
      intro g hg
      rw [e] at hg
      cases hg
      scalar_tac

theorem start_of_spec (cursor : I32) (i : Usize) (gaps : Slice I32)
    (low : -limit ≤ cursor.val) (high : cursor.val ≤ limit) :
    tracks.start_of cursor i gaps ⦃ r => match r with
      | .Ok s => (i.val = 0 → s = cursor) ∧
          (0 < i.val → ∃ g, gaps.val[i.val - 1]? = some g ∧ 0 ≤ g.val ∧
            s.val = cursor.val + g.val ∧ s.val ≤ limit)
      | .Err _ => 0 < i.val ∧ ∀ g, gaps.val[i.val - 1]? = some g → 0 ≤ g.val →
          ¬cursor.val + g.val ≤ limit ⦄ := by
  unfold tracks.start_of
  simp only [lift, Std.bind_ok]
  have h := Usize.checked_sub_bv_spec i 1#usize
  cases e : Usize.checked_sub i 1#usize with
  | none =>
    rw [e] at h
    have : i.val = 0 := by
      have : (1#usize).val = 1 := by simp
      omega
    dsimp only at h
    simp only [WP.spec_ok]
    exact ⟨fun _ => trivial, fun h => by omega⟩
  | some before =>
    rw [e] at h
    dsimp only at h
    have hb : before.val = i.val - 1 ∧ 0 < i.val := by
      have : (1#usize).val = 1 := by simp
      obtain ⟨_, hv, _⟩ := h
      omega
    simp only [slice_get_eq, Std.bind_ok, hb.1]
    cases g : gaps.val[i.val - 1]? with
    | none =>
      simp only [WP.spec_ok]
      exact ⟨hb.2, fun x hx => by cases hx⟩
    | some gap =>
      dsimp only
      split
      · simp only [WP.spec_ok]
        refine ⟨hb.2, fun x hx h0 => ?_⟩
        cases hx
        have : gap.val < 0 := by scalar_tac
        omega
      have nonneg : 0 ≤ gap.val := by scalar_tac
      apply WP.spec_mono (advance_spec cursor gap)
      intro r hr
      cases r with
      | Ok s =>
        dsimp only at hr ⊢
        exact ⟨fun h => by omega, fun _ => ⟨gap, rfl, nonneg, hr.1, hr.2⟩⟩
      | Err _ =>
        dsimp only at hr ⊢
        refine ⟨hb.2, fun x hx _ => ?_⟩
        cases hx
        omega

/-- One track placed after `cursor`, and when it is refused. -/
theorem place_track_spec (cursor : I32) (i : Usize) (t : tracks.Track) (gaps : Slice I32)
    (low : -limit ≤ cursor.val) (high : cursor.val ≤ limit) :
    tracks.place cursor i t gaps ⦃ r => match r with
      | .Ok p => TrackOk t ∧ p.«end».val - p.start.val = trackSize t ∧ p.«end».val ≤ limit ∧
          (i.val = 0 → p.start = cursor) ∧
          (0 < i.val → ∃ g, gaps.val[i.val - 1]? = some g ∧ 0 ≤ g.val ∧
            p.start.val = cursor.val + g.val)
      | .Err _ => ¬(TrackOk t ∧ (i.val = 0 → cursor.val + trackSize t ≤ limit) ∧
          (0 < i.val → ∃ g, gaps.val[i.val - 1]? = some g ∧ 0 ≤ g.val ∧
            cursor.val + g.val + trackSize t ≤ limit)) ⦄ := by
  unfold tracks.place
  apply WP.spec_bind (start_of_spec cursor i gaps low high)
  intro r hr
  cases r with
  | Err e =>
    dsimp only at hr
    simp only [core.result.Result.Insts.CoreOpsTry.branch,
      core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
      core.convert.FromSame, core.convert.FromSame.«from», Std.bind_ok, bind_tc_ok, WP.spec_ok]
    rintro ⟨s, _, h⟩
    obtain ⟨pos, bad⟩ := hr
    obtain ⟨g, hg, h0, hl⟩ := h pos
    have := s.size.2
    exact bad g hg h0 (by omega)
  | Ok start =>
    dsimp only at hr
    obtain ⟨first, later⟩ := hr
    have at_ : -limit ≤ start.val ∧ start.val ≤ limit := by
      by_cases hi : i.val = 0
      · rw [first hi]; exact ⟨low, high⟩
      · obtain ⟨g, _, h0, hs, hl⟩ := later (by omega)
        omega
    simp only [core.result.Result.Insts.CoreOpsTry.branch, Std.bind_ok]
    apply WP.spec_bind (size_of_track_spec i t)
    intro r1 h1
    cases r1 with
    | Err e =>
      dsimp only at h1
      simp only [core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
        core.convert.FromSame, core.convert.FromSame.«from», Std.bind_ok, bind_tc_ok, WP.spec_ok]
      exact fun h => h1 h.1
    | Ok size =>
      dsimp only at h1
      simp only [Std.bind_ok]
      apply WP.spec_bind (advance_spec start size)
      intro r2 h2
      have nonneg := h1.1.size.2
      cases r2 with
      | Err e =>
        dsimp only at h2
        simp only [core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
          core.convert.FromSame, core.convert.FromSame.«from», Std.bind_ok, bind_tc_ok, WP.spec_ok]
        rintro ⟨_, a, b⟩
        apply h2
        by_cases hi : i.val = 0
        · have := a hi
          rw [first hi] at at_ ⊢
          omega
        · obtain ⟨g, hg, _, hl⟩ := b (by omega)
          obtain ⟨g', hg', _, hs, _⟩ := later (by omega)
          rw [hg] at hg'
          cases hg'
          omega
      | Ok far =>
        dsimp only at h2
        simp only [core.result.Result.Insts.CoreOpsTry.branch, Std.bind_ok, bind_tc_ok,
          WP.spec_ok]
        refine ⟨h1.1, by omega, h2.2, first, fun h => ?_⟩
        obtain ⟨g, hg, h0, hs, _⟩ := later h
        exact ⟨g, hg, h0, hs⟩

/-! ## The loop -/

/-- Everything that must be so for `size_tracks` to place the tracks. -/
structure Placeable (origin : Int) (rows : List tracks.Track) (gaps : List I32) : Prop where
  sound : ∀ (i : Nat) t, rows[i]? = some t → TrackOk t
  nonneg : ∀ (i : Nat) g, gaps[i]? = some g → 0 ≤ g.val
  count : gaps.length = rows.length - 1
  near : -limit ≤ origin ∧ origin ≤ limit
  far : ∀ i, i < rows.length → farOf origin rows gaps i ≤ limit

theorem place_all_spec (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32)
    (low : -limit ≤ origin.val) (high : origin.val ≤ limit) :
    tracks.place_all origin rows gaps ⦃ r => match r with
      | .Ok v => v.val.length = rows.val.length ∧
          ∀ i p, v.val[i]? = some p → Lies origin.val rows.val gaps.val i p
      | .Err _ => ¬Placeable origin.val rows.val gaps.val ⦄ := by
  unfold tracks.place_all tracks.place_all_loop
  apply loop.spec_decr_nat
    (measure := fun (p : alloc.vec.Vec tracks.Placed × I32 × Usize) =>
      rows.val.length - p.2.2.val)
    (inv := fun (p : alloc.vec.Vec tracks.Placed × I32 × Usize) =>
      p.2.2.val ≤ rows.val.length ∧ p.1.val.length = p.2.2.val ∧
      p.2.1.val = cursorAt origin.val rows.val gaps.val p.2.2.val ∧
      -limit ≤ p.2.1.val ∧ p.2.1.val ≤ limit ∧
      ∀ i q, p.1.val[i]? = some q → Lies origin.val rows.val gaps.val i q)
  · rintro ⟨placed, cursor, i⟩ ⟨hi, len, hc, cl, ch, all⟩
    dsimp only at hi len hc cl ch all ⊢
    unfold tracks.place_all_loop.body
    dsimp only
    split
    swap
    · have : ¬i.val < rows.val.length := by
        intro h
        have : i.val < (Slice.len rows).val := by simpa using h
        have : i < Slice.len rows := by scalar_tac
        contradiction
      simp only [WP.spec_ok]
      exact ⟨by omega, all⟩
    have lt : i.val < rows.val.length := by
      have h : i < Slice.len rows := by assumption
      have : i.val < (Slice.len rows).val := h
      simpa using this
    have hrow : rows.val[i.val]? = some rows.val[i.val] := List.getElem?_eq_getElem lt
    simp only [slice_get_eq, hrow, Std.bind_ok]
    set t := rows.val[i.val] with ht
    apply WP.spec_bind (place_track_spec cursor i t gaps cl ch)
    intro r hr
    cases r with
    | Err e =>
      dsimp only at hr
      simp only [core.result.Result.Insts.CoreOpsTry.branch,
        core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
        core.convert.FromSame, core.convert.FromSame.«from», Std.bind_ok, bind_tc_ok, WP.spec_ok]
      intro w
      apply hr
      have s := w.sound _ _ hrow
      have far := w.far i.val lt
      have size : sizeAt rows.val i.val = trackSize t := by simp [sizeAt, hrow]
      rw [far_from_cursor, ← hc, size] at far
      refine ⟨s, fun h0 => ?_, fun pos => ?_⟩
      · rw [ite_eq_right (by omega)] at far
        omega
      · have lt' : i.val - 1 < gaps.val.length := by rw [w.count]; omega
        have hg : gaps.val[i.val - 1]? = some gaps.val[i.val - 1] := List.getElem?_eq_getElem lt'
        refine ⟨_, hg, w.nonneg _ _ hg, ?_⟩
        have : gapAt gaps.val (i.val - 1) = (gaps.val[i.val - 1]).val := by simp [gapAt, hg]
        rw [ite_eq_left pos, this] at far
        omega
    | Ok p =>
      dsimp only at hr
      obtain ⟨s, size, top, first, later⟩ := hr
      have sz : sizeAt rows.val i.val = trackSize t := by simp [sizeAt, hrow]
      have near : cursor.val ≤ p.start.val := by
        by_cases h0 : i.val = 0
        · rw [first h0]
        · obtain ⟨g, _, hg, hs⟩ := later (by omega)
          omega
      have nonneg := s.size.2
      have far : p.«end».val = farOf origin.val rows.val gaps.val i.val := by
        rw [far_from_cursor, ← hc, sz]
        by_cases h0 : i.val = 0
        · rw [ite_eq_right (by omega)]
          have := first h0
          subst this
          omega
        · obtain ⟨g, hg, _, hs⟩ := later (by omega)
          have : gapAt gaps.val (i.val - 1) = g.val := by simp [gapAt, hg]
          rw [ite_eq_left (by omega), this]
          omega
      have lies : Lies origin.val rows.val gaps.val i.val p :=
        ⟨⟨t, hrow, s, size⟩, fun h => let ⟨g, hg, h0, _⟩ := later h; ⟨g, hg, h0⟩, far,
          by omega, by omega, top⟩
      simp only [core.result.Result.Insts.CoreOpsTry.branch, Std.bind_ok]
      have room : placed.val.length < Usize.max := by
        have : rows.val.length ≤ Usize.max := rows.property
        omega
      apply WP.spec_bind (alloc.vec.Vec.push_spec placed p room)
      intro placed' hp
      apply WP.spec_bind (sat_add_spec i 1#usize)
      intro i' hi'
      have : rows.val.length ≤ Usize.max := rows.property
      have : i'.val = i.val + 1 := by
        rw [hi']; exact Nat.min_eq_right (Nat.le_trans (Nat.succ_le_of_lt lt) rows.property)
      simp only [WP.spec_ok]
      refine ⟨⟨by omega, by simp [hp, len, this], ?_, by omega, top, ?_⟩, by omega⟩
      · rw [this]; exact far
      · intro j q hq
        rw [hp] at hq
        by_cases hj : j < placed.val.length
        · rw [List.getElem?_append_left hj] at hq
          exact all j q hq
        · rw [List.getElem?_append_right (by omega)] at hq
          have : j - placed.val.length = 0 := by
            have := (List.getElem?_eq_some_iff.mp hq).1
            simpa using this
          rw [this] at hq
          simp only [List.getElem?_cons_zero, Option.some.injEq] at hq
          subst hq
          have : j = i.val := by omega
          rw [this]
          exact lies
  · refine ⟨by simp, by simp, by simp [cursorAt], low, high, ?_⟩
    intro i q hq
    simp at hq

/-- What `size_tracks` answers, on every input. -/
theorem size_tracks_spec (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32) :
    tracks.size_tracks origin rows gaps ⦃ r => match r with
      | .Ok v => -limit ≤ origin.val ∧ origin.val ≤ limit ∧
          gaps.val.length = rows.val.length - 1 ∧ v.val.length = rows.val.length ∧
          ∀ i p, v.val[i]? = some p → Lies origin.val rows.val gaps.val i p
      | .Err _ => ¬Placeable origin.val rows.val gaps.val ⦄ := by
  unfold tracks.size_tracks
  apply WP.spec_bind coord_limit_val
  intro l hl
  have neg : (-. l) ⦃ m => m.val = -limit ⦄ := by
    have : l.val ≠ I32.min := by
      rw [hl]; simp [limit, I32.min_eq]
    apply WP.spec_mono (IScalar.neg_step l (show l.val ≠ IScalar.min IScalarTy.I32 by rw [hl]; unfold limit; scalar_tac))
    intro m hm
    omega
  apply WP.spec_bind neg
  intro m hm
  split
  swap
  · simp only [WP.spec_ok]
    intro w
    have := w.near.1
    have : origin ≥ m := by scalar_tac
    contradiction
  have low : -limit ≤ origin.val := by scalar_tac
  split
  swap
  · simp only [WP.spec_ok]
    intro w
    have := w.near.2
    have : origin ≤ l := by scalar_tac
    contradiction
  have high : origin.val ≤ limit := by scalar_tac
  simp only [lift, Std.bind_ok]
  split
  · simp only [WP.spec_ok]
    intro w
    refine absurd ?_ (bne_iff_ne.mp (by assumption : (Slice.len gaps !=
      core.num.Usize.saturating_sub (Slice.len rows) 1#usize) = true))
    apply UScalar.eq_of_val_eq
    rw [sat_sub_val]
    simpa using w.count
  have count : gaps.val.length = rows.val.length - 1 := by
    have h : ¬(Slice.len gaps !=
        core.num.Usize.saturating_sub (Slice.len rows) 1#usize) = true := by assumption
    simp [bne_iff_ne] at h
    rw [h, sat_sub_val]
    simp
  apply WP.spec_mono (place_all_spec origin rows gaps low high)
  intro r hr
  cases r with
  | Ok v => exact ⟨low, high, count, hr.1, hr.2⟩
  | Err _ => exact hr

/-! ## The theorems -/

/-- `size_tracks` returns on every input. -/
theorem size_tracks_total (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32) :
    tracks.size_tracks origin rows gaps ⦃ _ => True ⦄ :=
  WP.spec_mono (size_tracks_spec origin rows gaps) (fun _ _ => trivial)

/-- Each track is at least its content's size, and exactly its fixed size where it has one. So a
fixed size smaller than the content is never placed: it is an error. -/
theorem tracks_fit (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32) :
    tracks.size_tracks origin rows gaps ⦃ r => ∀ v, r = .Ok v →
      v.val.length = rows.val.length ∧
      ∀ (i : Nat) (t : tracks.Track), rows.val[i]? = some t → ∃ p, v.val[i]? = some p ∧
        0 ≤ t.content.val ∧ t.content.val ≤ p.«end».val - p.start.val ∧
        (t.fixed = none → p.«end».val - p.start.val = t.content.val) ∧
        (∀ f, t.fixed = some f → p.«end».val - p.start.val = f.val ∧ t.content.val ≤ f.val) ⦄ := by
  apply WP.spec_mono (size_tracks_spec origin rows gaps)
  intro r hr v e
  subst e
  obtain ⟨_, _, _, len, all⟩ := hr
  refine ⟨len, fun (i : Nat) (t : tracks.Track) ht => ?_⟩
  have lt : i < v.val.length := by
    rw [len]; exact (List.getElem?_eq_some_iff.mp ht).1
  have hp : v.val[i]? = some v.val[i] := List.getElem?_eq_getElem lt
  obtain ⟨t', ht', s, size⟩ := (all i _ hp).track
  rw [ht] at ht'
  cases ht'
  refine ⟨_, hp, s.1, by rw [size]; exact s.size.1, fun h => ?_, fun f h => ?_⟩
  · rw [size]; simp [trackSize, h]
  · exact ⟨by rw [size]; simp [trackSize, h], s.2 f h⟩

/-- The tracks lie one after another from the origin, consecutive ones apart by exactly their gap,
in order and disjoint, within the coordinate limit; and each ends at the origin and the sum of the
sizes up to its own and of the gaps before it. -/
theorem tracks_tile (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32) :
    tracks.size_tracks origin rows gaps ⦃ r => ∀ v, r = .Ok v →
      (∀ (p : tracks.Placed), v.val[0]? = some p → p.start.val = origin.val) ∧
      (∀ (i : Nat) (p q : tracks.Placed), v.val[i]? = some p → v.val[i + 1]? = some q →
        ∃ g, gaps.val[i]? = some g ∧ 0 ≤ g.val ∧ q.start.val = p.«end».val + g.val) ∧
      (∀ (i : Nat) (p : tracks.Placed), v.val[i]? = some p → p.start.val ≤ p.«end».val ∧
        -limit ≤ p.start.val ∧ p.«end».val ≤ limit ∧
        p.«end».val = farOf origin.val rows.val gaps.val i) ∧
      (∀ (i j : Nat) (p q : tracks.Placed), i < j → v.val[i]? = some p → v.val[j]? = some q →
        p.«end».val ≤ q.start.val) ⦄ := by
  apply WP.spec_mono (size_tracks_spec origin rows gaps)
  intro r hr v e
  subst e
  obtain ⟨_, _, _, _, all⟩ := hr
  have size : ∀ (i : Nat) (p : tracks.Placed), v.val[i]? = some p → 0 ≤ sizeAt rows.val i := by
    intro i p hp
    obtain ⟨t, ht, s, _⟩ := (all i p hp).track
    simpa [sizeAt, ht] using s.size.2
  have ordered : ∀ (i : Nat) (p : tracks.Placed), v.val[i]? = some p → p.start.val ≤ p.«end».val := by
    intro i p hp
    have := (all i p hp).start
    have := size i p hp
    omega
  have next : ∀ (i : Nat) (p q : tracks.Placed), v.val[i]? = some p → v.val[i + 1]? = some q →
      ∃ g, gaps.val[i]? = some g ∧ 0 ≤ g.val ∧ q.start.val = p.«end».val + g.val := by
    intro i p q hp hq
    have lq := all _ q hq
    obtain ⟨g, hg, h0⟩ := lq.gap (by omega)
    rw [Nat.add_sub_cancel] at hg
    refine ⟨g, hg, h0, ?_⟩
    have a := (all i p hp).far
    have b := lq.far
    have c := lq.start
    rw [far_from_cursor] at b
    simp only [cursorAt, Nat.zero_lt_succ, ite_true, Nat.add_sub_cancel] at b
    have : gapAt gaps.val i = g.val := by simp [gapAt, hg]
    omega
  refine ⟨fun p hp => ?_, next, fun i p hp => ?_, fun i j p q lt hp hq => ?_⟩
  · have l := all 0 p hp
    have a := l.far
    have b := l.start
    rw [far_from_cursor] at a
    simp only [cursorAt, Nat.lt_irrefl, ite_false] at a
    omega
  · have l := all i p hp
    exact ⟨ordered i p hp, l.low, l.high, l.far⟩
  · induction j generalizing q with
    | zero => omega
    | succ n ih =>
      have ln : n < v.val.length := by
        have := (List.getElem?_eq_some_iff.mp hq).1
        omega
      have hm : v.val[n]? = some v.val[n] := List.getElem?_eq_getElem ln
      obtain ⟨g, _, h0, step⟩ := next n _ q hm hq
      by_cases h : i = n
      · subst h
        rw [hp] at hm
        cases hm
        omega
      · have := ih _ (by omega) hm
        have := ordered n _ hm
        omega

/-- The tracks are placed whenever they can be, so the other theorems are not met by refusing. -/
theorem tracks_placed (origin : I32) (rows : Slice tracks.Track) (gaps : Slice I32)
    (h : Placeable origin.val rows.val gaps.val) :
    tracks.size_tracks origin rows gaps ⦃ r => ∃ v, r = .Ok v ⦄ := by
  apply WP.spec_mono (size_tracks_spec origin rows gaps)
  intro r hr
  cases r with
  | Ok v => exact ⟨v, rfl⟩
  | Err _ => exact absurd h hr

end Tympan.Kernel
