import Proofs.Curve
import Proofs.Geom

/-!
# Certified 0.10.0 connector incidence, curve clearance, and SoftBackdrop zones (`tympan_kernel::zone`)

Specifications and soundness theorems for every public function in
`crates/tympan-kernel/src/zone.rs`:

- `direct_incidence_cone_ok` (`|theta_n| <= 31.98 deg < 32 deg` exact integer cone)
- `curve_box_clear` (`G006` swept-curve vs foreign box clearance)
- `curve_label_clear` (`G007` swept-curve vs label clearance)
- `curve_pair_clear` (`G008` swept-curve separation or `>= 30 deg` transverse crossing)
- `soft_backdrop_member_contained` (`BoxKind::SoftBackdrop` member containment)
- `soft_backdrop_foreign_disjoint` (`BoxKind::SoftBackdrop` foreign separation)
- `adaptive_scallop_hull_ok` (nine-slice adaptive scallop envelope `margin ∈ [22u, 28u]`)
-/

open Aeneas Aeneas.Std Result
open tympan_kernel

namespace Tympan.Kernel

/-- `direct_incidence_cone_ok` is total on all `i32` inputs and holds iff
`0 < d_norm ≤ COORD_LIMIT`, `|d_tan| ≤ COORD_LIMIT`, and `100 * d_tan^2 ≤ 39 * d_norm^2`. -/
theorem direct_incidence_cone_ok_spec (d_tan d_norm : I32) :
    zone.direct_incidence_cone_ok d_tan d_norm ⦃ b =>
      b = true ↔
        0 < d_norm.val ∧ d_norm.val ≤ limit ∧
        -limit ≤ d_tan.val ∧ d_tan.val ≤ limit ∧
        100 * (d_tan.val * d_tan.val) ≤ 39 * (d_norm.val * d_norm.val) ⦄ := by
  unfold zone.direct_incidence_cone_ok
  split
  · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
    intro ⟨hpos, _⟩
    have : d_norm.val ≤ 0 := by scalar_tac
    omega
  · have hpos : 0 < d_norm.val := by scalar_tac
    apply WP.spec_bind coord_limit_val
    intro lim hlim
    split
    · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
      intro ⟨_, hle, _⟩
      have : lim.val < d_norm.val := by scalar_tac
      omega
    · have hn_le : d_norm.val ≤ limit := by
        have : d_norm.val ≤ lim.val := by scalar_tac
        omega
      have hneg_ok : -lim.val ≥ IScalar.min .I32 ∧ -lim.val ≤ IScalar.max .I32 := by
        unfold limit at hlim; scalar_tac
      step as ⟨neg_lim, hneg_lim⟩
      split
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro ⟨_, _, hlo, _⟩
        have : d_tan.val < neg_lim.val := by scalar_tac
        omega
      · have ht_lo : -limit ≤ d_tan.val := by
          have : neg_lim.val ≤ d_tan.val := by scalar_tac
          omega
        split
        · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro ⟨_, _, _, hhi, _⟩
          have : lim.val < d_tan.val := by scalar_tac
          omega
        · have ht_hi : d_tan.val ≤ limit := by
            have : d_tan.val ≤ lim.val := by scalar_tac
            omega
          simp only [lift, Std.bind_ok]
          set dt := core.convert.num.FromI64I32.from d_tan
          set dn := core.convert.num.FromI64I32.from d_norm
          have hdt : dt.val = d_tan.val := by simp [dt]
          have hdn : dn.val = d_norm.val := by simp [dn]
          have hlim_val : limit = 134217728 := rfl
          have hdt_sq_lo : 0 ≤ dt.val * dt.val := by nlinarith
          have hdt_sq_hi : dt.val * dt.val ≤ 18014398509481984 := by nlinarith
          have hdn_sq_lo : 0 ≤ dn.val * dn.val := by nlinarith
          have hdn_sq_hi : dn.val * dn.val ≤ 18014398509481984 := by nlinarith
          step as ⟨i2, hi2⟩
          have hi2_bnd : 0 ≤ i2.val ∧ i2.val ≤ 18014398509481984 := by omega
          step as ⟨lhs, hlhs⟩
          step as ⟨i3, hi3⟩
          have hi3_bnd : 0 ≤ i3.val ∧ i3.val ≤ 18014398509481984 := by omega
          step as ⟨rhs, hrhs⟩
          simp only [decide_eq_true_eq, IScalar.le_equiv]
          rw [hlhs, hi2, hrhs, hi3, hdt, hdn]
          constructor
          · intro hle
            exact ⟨hpos, hn_le, ht_lo, ht_hi, by simpa using hle⟩
          · intro ⟨_, _, _, _, hle⟩
            simpa using hle

theorem curve_box_clear_total (piece : curve.CurvePiece) (box_rect : geom.Rect) :
    zone.curve_box_clear piece box_rect ⦃ _ => True ⦄ := by
  unfold zone.curve_box_clear
  apply WP.spec_bind (curve_meets_rect_total piece box_rect)
  intro _ _
  simp [WP.spec_ok]

theorem curve_box_clear_sound (piece : curve.CurvePiece) (box_rect : geom.Rect)
    (hp : PieceAdmissible piece) (hb : InRange box_rect) :
    zone.curve_box_clear piece box_rect ⦃ clear =>
      clear = true → box_rect.x0.val < box_rect.x1.val → box_rect.y0.val < box_rect.y1.val →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap box_rect inkGap x y ⦄ := by
  unfold zone.curve_box_clear
  apply WP.spec_bind (curve_meets_rect_sound piece box_rect hp hb)
  intro m hm
  simp only [WP.spec_ok, decide_eq_true_eq, Bool.not_eq_true]
  intro hfalse hx hy x y hs
  exact hm hfalse hx hy x y hs

theorem curve_label_clear_total (piece : curve.CurvePiece) (label_rect : geom.Rect) :
    zone.curve_label_clear piece label_rect ⦃ _ => True ⦄ := by
  unfold zone.curve_label_clear
  apply WP.spec_bind (curve_meets_rect_total piece label_rect)
  intro _ _
  simp [WP.spec_ok]

theorem curve_label_clear_sound (piece : curve.CurvePiece) (label_rect : geom.Rect)
    (hp : PieceAdmissible piece) (hl : InRange label_rect) :
    zone.curve_label_clear piece label_rect ⦃ clear =>
      clear = true → label_rect.x0.val < label_rect.x1.val → label_rect.y0.val < label_rect.y1.val →
        ∀ x y : ℚ, BezierSweeps piece x y → ¬NearbyGap label_rect inkGap x y ⦄ := by
  unfold zone.curve_label_clear
  apply WP.spec_bind (curve_meets_rect_sound piece label_rect hp hl)
  intro m hm
  simp only [WP.spec_ok, decide_eq_true_eq, Bool.not_eq_true]
  intro hfalse hx hy x y hs
  exact hm hfalse hx hy x y hs

theorem curve_pair_clear_total (first second : curve.CurvePiece) :
    zone.curve_pair_clear first second ⦃ _ => True ⦄ := by
  unfold zone.curve_pair_clear
  apply WP.spec_bind (pieces_meet_total first second)
  intro b _
  cases b
  · simp [WP.spec_ok]
  · exact transverse_crossing_total first second

theorem curve_pair_clear_sound (first second : curve.CurvePiece)
    (h1 : PieceAdmissible first) (h2 : PieceAdmissible second) :
    zone.curve_pair_clear first second ⦃ clear =>
      clear = true →
        (∀ x1 y1 x2 y2 : ℚ,
          BezierSweeps first x1 y1 → BezierSweeps second x2 y2 →
          ¬(|x1 - x2| < inkGap ∧ |y1 - y2| < inkGap)) ∨
        (let dx1 := first.p3.x.val - first.p0.x.val
         let dy1 := first.p3.y.val - first.p0.y.val
         let dx2 := second.p3.x.val - second.p0.x.val
         let dy2 := second.p3.y.val - second.p0.y.val
         let cross := dx1 * dy2 - dy1 * dx2
         let n1 := dx1 * dx1 + dy1 * dy1
         let n2 := dx2 * dx2 + dy2 * dy2
         ¬(dx1 = 0 ∧ dy1 = 0) ∧ ¬(dx2 = 0 ∧ dy2 = 0) ∧
           4 * (cross * cross) ≥ n1 * n2) ⦄ := by
  unfold zone.curve_pair_clear
  apply WP.spec_bind (pieces_meet_sound first second h1 h2)
  intro b hb
  cases b
  · simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    intro _
    exact Or.inl (hb rfl)
  · simp only [↓reduceIte]
    have hp1 : PointInRange first.p0 := h1.1
    have hp2 : PointInRange first.p3 := h1.2.1
    have hp3 : PointInRange second.p0 := h2.1
    have hp4 : PointInRange second.p3 := h2.2.1
    apply WP.spec_mono (transverse_crossing_spec first second hp1 hp2 hp3 hp4)
    intro t ht htrue
    exact Or.inr (ht.mp htrue)

theorem soft_backdrop_member_contained_spec (member inner : geom.Rect) :
    zone.soft_backdrop_member_contained member inner ⦃ b =>
      b = true ↔ Ordered member ∧ Ordered inner ∧ Within inner member ⦄ := by
  unfold zone.soft_backdrop_member_contained
  apply WP.spec_bind (ordered_spec member)
  intro bm hbm
  cases bm
  · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
    intro ⟨hm, _⟩
    exact Bool.false_ne_true (hbm.mpr hm)
  · simp only [ite_true]
    apply WP.spec_bind (ordered_spec inner)
    intro bi hbi
    cases bi
    · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
      intro ⟨_, hi, _⟩
      exact Bool.false_ne_true (hbi.mpr hi)
    · simp only [ite_true]
      apply WP.spec_mono (contains_spec inner member)
      intro bc hbc
      rw [hbc]
      constructor
      · intro hw; exact ⟨hbm.mp rfl, hbi.mp rfl, hw⟩
      · intro ⟨_, _, hw⟩; exact hw

theorem soft_backdrop_foreign_disjoint_spec (foreign outer : geom.Rect) (gap : I32) :
    zone.soft_backdrop_foreign_disjoint foreign outer gap ⦃ b =>
      b = true ↔
        Ordered foreign ∧ Ordered outer ∧ 0 ≤ gap.val ∧ gap.val ≤ limit ∧
        (max (clamp (outer.x0.val - foreign.x1.val)) (clamp (foreign.x0.val - outer.x1.val)) ≥ gap.val ∨
         max (clamp (outer.y0.val - foreign.y1.val)) (clamp (foreign.y0.val - outer.y1.val)) ≥ gap.val) ⦄ := by
  unfold zone.soft_backdrop_foreign_disjoint
  apply WP.spec_bind (ordered_spec foreign)
  intro bf hbf
  cases bf
  · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
    intro ⟨hf, _⟩
    exact Bool.false_ne_true (hbf.mpr hf)
  · simp only [ite_true]
    apply WP.spec_bind (ordered_spec outer)
    intro bo hbo
    cases bo
    · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
      intro ⟨_, ho, _⟩
      exact Bool.false_ne_true (hbo.mpr ho)
    · simp only [ite_true]
      split
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro ⟨_, _, hge, _⟩
        have : gap.val < 0 := by scalar_tac
        omega
      · have hg0 : 0 ≤ gap.val := by scalar_tac
        apply WP.spec_bind coord_limit_val
        intro lim hlim
        split
        · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro ⟨_, _, _, hle, _⟩
          have : lim.val < gap.val := by scalar_tac
          omega
        · have hgle : gap.val ≤ limit := by
            have : gap.val ≤ lim.val := by scalar_tac
            omega
          apply WP.spec_bind (gap_x_spec foreign outer)
          intro gx hgx
          split
          · simp only [WP.spec_ok, true_iff]
            have hgx_ge : gx.val ≥ gap.val := by scalar_tac
            exact ⟨hbf.mp rfl, hbo.mp rfl, hg0, hgle, Or.inl (by omega)⟩
          · have hgx_lt : gx.val < gap.val := by scalar_tac
            apply WP.spec_bind (gap_y_spec foreign outer)
            intro gy hgy
            simp only [WP.spec_ok, decide_eq_true_eq, ge_iff_le, IScalar.le_equiv]
            constructor
            · intro hgy_ge
              exact ⟨hbf.mp rfl, hbo.mp rfl, hg0, hgle, Or.inr (by omega)⟩
            · intro ⟨_, _, _, _, hdisj⟩
              rcases hdisj with hx | hy
              · omega
              · omega

theorem soft_backdrop_foreign_disjoint_exact (foreign outer : geom.Rect) (gap : I32)
    (hf : InRange foreign) (ho : InRange outer) :
    zone.soft_backdrop_foreign_disjoint foreign outer gap ⦃ b =>
      b = true ↔
        Ordered foreign ∧ Ordered outer ∧ 0 ≤ gap.val ∧ gap.val ≤ limit ∧
        (max (outer.x0.val - foreign.x1.val) (foreign.x0.val - outer.x1.val) ≥ gap.val ∨
         max (outer.y0.val - foreign.y1.val) (foreign.y0.val - outer.y1.val) ≥ gap.val) ⦄ := by
  apply WP.spec_mono (soft_backdrop_foreign_disjoint_spec foreign outer gap)
  intro b hb
  unfold InRange Admissible limit at hf ho
  unfold clamp at hb
  rw [hb]
  constructor <;> (intro ⟨h1, h2, h3, h4, h5⟩; exact ⟨h1, h2, h3, h4, by omega⟩)

theorem adaptive_scallop_hull_ok_spec (inner outer : geom.Rect) (margin : I32)
    (hi : InRange inner) :
    zone.adaptive_scallop_hull_ok inner outer margin ⦃ b =>
      b = true ↔
        Ordered inner ∧ Ordered outer ∧
        22528 ≤ margin.val ∧ margin.val ≤ 28672 ∧
        outer.x0.val ≤ inner.x0.val - margin.val ∧
        outer.y0.val ≤ inner.y0.val - margin.val ∧
        inner.x1.val + margin.val ≤ outer.x1.val ∧
        inner.y1.val + margin.val ≤ outer.y1.val ⦄ := by
  unfold InRange Admissible limit at hi
  unfold zone.adaptive_scallop_hull_ok
  have hmin : zone.SCALLOP_MIN_MARGIN.val = 22528 := by
    simp [global_simps, zone.SCALLOP_MIN_MARGIN]
  have hmax : zone.SCALLOP_MAX_MARGIN.val = 28672 := by
    simp [global_simps, zone.SCALLOP_MAX_MARGIN]
  apply WP.spec_bind (ordered_spec inner)
  intro bi hbi
  cases bi
  · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
    intro ⟨hord, _⟩
    exact Bool.false_ne_true (hbi.mpr hord)
  · simp only [ite_true]
    apply WP.spec_bind (ordered_spec outer)
    intro bo hbo
    cases bo
    · simp only [WP.spec_ok, ite_false, Bool.false_eq_true, false_iff]
      intro ⟨_, hord, _⟩
      exact Bool.false_ne_true (hbo.mpr hord)
    · simp only [ite_true]
      split
      · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
        intro ⟨_, _, hlo, _⟩
        have : margin.val < zone.SCALLOP_MIN_MARGIN.val := by scalar_tac
        omega
      · have hmlo : 22528 ≤ margin.val := by
          have : zone.SCALLOP_MIN_MARGIN.val ≤ margin.val := by scalar_tac
          omega
        split
        · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
          intro ⟨_, _, _, hhi, _⟩
          have : zone.SCALLOP_MAX_MARGIN.val < margin.val := by scalar_tac
          omega
        · have hmhi : margin.val ≤ 28672 := by
            have : margin.val ≤ zone.SCALLOP_MAX_MARGIN.val := by scalar_tac
            omega
          step as ⟨lx, hlx⟩
          split
          · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
            intro ⟨_, _, _, _, h1, _⟩
            have : lx.val < outer.x0.val := by scalar_tac
            omega
          · have h1 : outer.x0.val ≤ inner.x0.val - margin.val := by
              have : outer.x0.val ≤ lx.val := by scalar_tac
              omega
            step as ⟨ty, hty⟩
            split
            · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
              intro ⟨_, _, _, _, _, h2, _⟩
              have : ty.val < outer.y0.val := by scalar_tac
              omega
            · have h2 : outer.y0.val ≤ inner.y0.val - margin.val := by
                have : outer.y0.val ≤ ty.val := by scalar_tac
                omega
              step as ⟨rx, hrx⟩
              split
              · simp only [WP.spec_ok, Bool.false_eq_true, false_iff]
                intro ⟨_, _, _, _, _, _, h3, _⟩
                have : outer.x1.val < rx.val := by scalar_tac
                omega
              · have h3 : inner.x1.val + margin.val ≤ outer.x1.val := by
                  have : rx.val ≤ outer.x1.val := by scalar_tac
                  omega
                step as ⟨by_, hby⟩
                simp only [decide_eq_true_eq, IScalar.le_equiv]
                constructor
                · intro h4
                  exact ⟨hbi.mp rfl, hbo.mp rfl, hmlo, hmhi, h1, h2, h3, by omega⟩
                · intro ⟨_, _, _, _, _, _, _, h4⟩
                  omega

end Tympan.Kernel
