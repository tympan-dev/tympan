use std::time::{Duration, Instant};

use super::exact::mul_div_i128;
use super::*;

const U: i64 = WHOLE_UNIT;

/// Evaluates the exact quadratic objective `F(x)` for a candidate position vector.
fn objective(solver: &Solver, pos: &[i64]) -> i128 {
    let mut total = 0i128;
    for t in &solver.objective.desired {
        let d = i128::from(pos[t.var.0]) - i128::from(t.desired);
        total += i128::from(t.weight) * d * d;
    }
    for s in &solver.objective.springs {
        let d = i128::from(pos[s.a.0]) + i128::from(s.offset) - i128::from(pos[s.b.0]);
        total += i128::from(s.weight) * d * d;
    }
    for c in &solver.objective.centers {
        let k = c.children.len() as i128;
        let mut d = k * i128::from(pos[c.parent.0]);
        for &ch in &c.children {
            d -= i128::from(pos[ch.0]);
        }
        total += i128::from(c.weight) * d * d;
    }
    total
}

#[test]
fn empty_and_single_var() {
    let empty = Solver::new();
    let sol = empty.solve().unwrap();
    assert!(sol.positions().is_empty());

    let mut single = Solver::new();
    let v = single.add_var();
    single.objective.add_desired(v, 42 * U, 5);
    let sol = single.solve().unwrap();
    assert_eq!(sol.get(v), 42 * U);
    assert!(single.verify(sol.positions()));
}

#[test]
fn single_chain_separation() {
    let mut s = Solver::new();
    let [a, b, c, d] = s.add_vars(4).try_into().unwrap();
    s.pin(a, 0);
    s.add_separation(a, b, 100 * U);
    s.add_separation(b, c, 80 * U);
    s.add_separation(c, d, 120 * U);
    // Compactness pull toward 0 packs the chain tightly against the origin pin.
    for v in [a, b, c, d] {
        s.objective.add_desired(v, 0, 1);
    }
    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(a), 0);
    assert_eq!(sol.get(b), 100 * U);
    assert_eq!(sol.get(c), 180 * U);
    assert_eq!(sol.get(d), 300 * U);
}

#[test]
fn spanning_boxes() {
    // Three columns c0..c3 with intrinsic widths 40, 40, 40 and gaps 20 between them,
    // plus a spanning box covering c0..c3 needing width 260 (extra 100 above 40+20+40+20+40=160).
    let mut s = Solver::new();
    let c0_l = s.add_var();
    let c0_r = s.add_var();
    let c1_l = s.add_var();
    let c1_r = s.add_var();
    let c2_l = s.add_var();
    let c2_r = s.add_var();

    s.pin(c0_l, 0);
    s.add_separation(c0_l, c0_r, 40 * U);
    s.add_equality(c0_r, c1_l, 20 * U);
    s.add_separation(c1_l, c1_r, 40 * U);
    s.add_equality(c1_r, c2_l, 20 * U);
    s.add_separation(c2_l, c2_r, 40 * U);
    // Spanning box requires total span >= 260.
    s.add_separation(c0_l, c2_r, 260 * U);

    // Equal spring compactness across each column shares extra width evenly!
    s.objective.add_spring(c0_l, c0_r, 40 * U, 10);
    s.objective.add_spring(c1_l, c1_r, 40 * U, 10);
    s.objective.add_spring(c2_l, c2_r, 40 * U, 10);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(c0_l), 0);
    assert_eq!(sol.get(c2_r), 260 * U);
    let w0 = sol.get(c0_r) - sol.get(c0_l);
    let w1 = sol.get(c1_r) - sol.get(c1_l);
    let w2 = sol.get(c2_r) - sol.get(c2_l);
    // 100 extra divided equally across 3 columns -> each column gets ~73.33 units (within 1 sub-unit).
    assert!((w0 - w1).abs() <= 2);
    assert!((w1 - w2).abs() <= 2);
    assert_eq!(w0 + w1 + w2 + 40 * U, 260 * U);
}

#[test]
fn nested_containers() {
    // Outer container holds inner container (with padding + heading band) holding two stacked boxes.
    let mut s = Solver::new();
    let outer_t = s.add_var();
    let outer_b = s.add_var();
    let inner_t = s.add_var();
    let inner_b = s.add_var();
    let box1_t = s.add_var();
    let box1_b = s.add_var();
    let box2_t = s.add_var();
    let box2_b = s.add_var();

    s.pin(outer_t, 0);
    // Outer heading + top padding = 36, bottom padding = 16.
    s.add_separation(outer_t, inner_t, 36 * U);
    s.add_separation(inner_b, outer_b, 16 * U);
    // Inner heading + top padding = 28, bottom padding = 12.
    s.add_separation(inner_t, box1_t, 28 * U);
    s.add_equality(box1_t, box1_b, 50 * U);
    s.add_separation(box1_b, box2_t, 20 * U);
    s.add_equality(box2_t, box2_b, 60 * U);
    s.add_separation(box2_b, inner_b, 12 * U);
    // Pull containers tight.
    s.objective.add_spring(outer_t, outer_b, 0, 1);
    s.objective.add_spring(inner_t, inner_b, 0, 1);
    s.objective.add_desired(box1_t, 0, 1);
    s.objective.add_desired(box2_t, 0, 1);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(outer_t), 0);
    assert_eq!(sol.get(inner_t), 36 * U);
    assert_eq!(sol.get(box1_t), 64 * U);
    assert_eq!(sol.get(box1_b), 114 * U);
    assert_eq!(sol.get(box2_t), 134 * U);
    assert_eq!(sol.get(box2_b), 194 * U);
    assert_eq!(sol.get(inner_b), 206 * U);
    assert_eq!(sol.get(outer_b), 222 * U);
}

#[test]
fn symmetric_align_with_moves_cheaper_side() {
    // Side A has 3 boxes strongly wanting x = 100 (total weight 30).
    // Side B has 1 box wanting x = 220 (weight 10).
    // Symmetric hard equality `a_center == b_center` moves B 3x as far as A:
    // equilibrium = (30 * 100 + 10 * 220) / 40 = 130!
    let mut s = Solver::new();
    let a = s.add_var();
    let b = s.add_var();
    s.objective.add_desired(a, 100 * U, 30);
    s.objective.add_desired(b, 220 * U, 10);
    s.add_equality(a, b, 0);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(a), 130 * U);
    assert_eq!(sol.get(b), 130 * U);

    // Now reverse the weights: B is heavier (weight 30) and A is lighter (weight 10).
    // Because `align_with` is symmetric, A now moves 3x as far as B -> equilibrium = 190!
    let mut s2 = Solver::new();
    let a2 = s2.add_var();
    let b2 = s2.add_var();
    s2.objective.add_desired(a2, 100 * U, 10);
    s2.objective.add_desired(b2, 220 * U, 30);
    s2.add_equality(a2, b2, 0);

    let sol2 = s2.solve().unwrap();
    assert!(s2.verify(sol2.positions()));
    assert_eq!(sol2.get(a2), 190 * U);
    assert_eq!(sol2.get(b2), 190 * U);
}

#[test]
fn cross_container_bakery_columns_zero_jog() {
    // Models the Y-axis of `gallery/showcase/bakery.toml`'s 5 sibling containers:
    // `stores`, `night`, `dawn`, `morning`, `town`.
    // All 5 sibling containers share equal top and bottom.
    // In `morning`: `crumbs` (height 64, has note), `shelf` (44), `bicycle` (44).
    // In `town`: `neighbours` (44, no note!), `school` (44), `cafe` (44).
    // Cross-container edges: `oven -> shelf`, `oven -> bicycle`, `shelf -> neighbours`,
    // `bicycle -> school`, `bicycle -> cafe`.
    // Without global springs, `bicycle` and `cafe` jog by ~8-10px because `crumbs` is taller
    // than `neighbours`. With soft cross-container alignment springs, `shelf` aligns with
    // `neighbours` and `bicycle` aligns cleanly with `cafe` (or splits symmetrically) with
    // zero hard constraint violations!
    let mut s = Solver::new();
    let row_top = s.add_var();
    let row_bot = s.add_var();
    s.pin(row_top, 0);

    let heading_pad = 36 * U;
    let bot_pad = 16 * U;
    let gap = 20 * U;

    // Helper creating 3 stacked boxes inside `[row_top, row_bot]`, returning `(top, center)`s.
    let mut add_col = |heights: [i64; 3]| -> [(Var, Var); 3] {
        let mut out = [(Var(0), Var(0)); 3];
        let mut prev_bot: Option<Var> = None;
        for (i, &h) in heights.iter().enumerate() {
            let t = s.add_var();
            let b = s.add_var();
            let c = s.add_var();
            s.add_equality(t, b, h);
            s.add_equality(t, c, h / 2);
            if let Some(pb) = prev_bot {
                s.add_separation(pb, t, gap);
            } else {
                s.add_separation(row_top, t, heading_pad);
            }
            s.objective.add_desired(t, 0, 1); // gentle compactness
            prev_bot = Some(b);
            out[i] = (t, c);
        }
        if let Some(last_b) = prev_bot {
            s.add_separation(last_b, row_bot, bot_pad);
        }
        out
    };

    let _stores = add_col([48 * U, 48 * U, 48 * U]);
    let _night = add_col([44 * U, 64 * U, 64 * U]);
    let dawn = add_col([44 * U, 64 * U, 64 * U]);
    let morning = add_col([64 * U, 44 * U, 44 * U]); // crumbs (tall), shelf, bicycle
    let town = add_col([44 * U, 44 * U, 44 * U]); // neighbours (short!), school, cafe

    // Keep total container height compact.
    s.objective.add_spring(row_top, row_bot, 0, 2);

    // Cross-container straight-edge springs (strong relative to unit compactness pull).
    let spring_w = 10_000;
    let shelf_c = morning[1].1;
    let bicycle_c = morning[2].1;
    let oven_c = dawn[2].1;
    let neighbours_c = town[0].1;
    let cafe_c = town[2].1;

    // `shelf -> neighbours` and `bicycle -> cafe` (the exact bakery.toml stair-step edge!)
    s.objective.add_spring(shelf_c, neighbours_c, 0, spring_w);
    s.objective.add_spring(bicycle_c, cafe_c, 0, spring_w);
    // `oven -> bicycle`
    s.objective.add_spring(oven_c, bicycle_c, 0, spring_w);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));

    // `bicycle` and `cafe` align within 1 scene unit (zero stair-step!), and `shelf` aligns
    // with `neighbours`!
    let jog_bicycle_cafe = (sol.get(bicycle_c) - sol.get(cafe_c)).abs();
    let jog_shelf_neighbours = (sol.get(shelf_c) - sol.get(neighbours_c)).abs();
    assert!(
        jog_bicycle_cafe <= U,
        "expected bicycle->cafe jog <= 1 unit, got {jog_bicycle_cafe} sub-units"
    );
    assert!(
        jog_shelf_neighbours <= U,
        "expected shelf->neighbours jog <= 1 unit, got {jog_shelf_neighbours} sub-units"
    );

    let whole = sol.round_whole(&s).unwrap();
    assert!(s.verify(&whole));
}

#[test]
fn cross_container_observatory_loop_and_long_label_stability() {
    // Models the X-axis of `gallery/showcase/observatory.toml` with ZERO hand offsets:
    // Row 0: `people` | `desk(requests, scheduler)` | `dome(mast, scope, camera)`
    // Row 1: `archive(catalogue, reducer, frames)` spanning all 3 outer columns!
    // Cross-container vertical edges requiring X-centre alignment:
    //   - `catalogue <-> people`
    //   - `reducer <-> scheduler`
    //   - `frames <-> camera`
    // Run twice: first with normal "Scheduler" width (120), then with long
    // "Night-sky target scheduler" width (220), proving zero bends in BOTH cases!
    let solve_observatory_x = |scheduler_width: i64| -> (Solver, Solution, [Var; 6]) {
        let mut s = Solver::new();
        let col_gap = 48 * U;
        let pad = 16 * U;
        let inner_gap = 28 * U;

        // Helper for a fixed-width box returning (left, right, center).
        let mut make_box = |w: i64| -> (Var, Var, Var) {
            let l = s.add_var();
            let r = s.add_var();
            let c = s.add_var();
            s.add_equality(l, r, w);
            s.add_equality(l, c, w / 2);
            s.objective.add_desired(l, 0, 1);
            (l, r, c)
        };

        let people = make_box(110 * U);
        let requests = make_box(100 * U);
        let scheduler = make_box(scheduler_width);
        let camera = make_box(100 * U);
        let catalogue = make_box(120 * U);
        let reducer = make_box(110 * U);
        let frames = make_box(100 * U);

        // Container bounds: `desk`, `dome`, `archive`.
        let desk_l = s.add_var();
        let desk_r = s.add_var();
        let dome_l = s.add_var();
        let dome_r = s.add_var();
        let arch_l = s.add_var();
        let arch_r = s.add_var();

        let origin = s.add_var();
        s.pin(origin, 0);
        s.add_separation(origin, people.0, 0);
        s.add_separation(origin, arch_l, 0);

        // Row 0 order: people | desk | dome
        s.add_separation(people.1, desk_l, col_gap);
        s.add_separation(desk_r, dome_l, col_gap);

        // `desk` holds `requests`, `scheduler`
        s.add_separation(desk_l, requests.0, pad);
        s.add_separation(requests.1, scheduler.0, inner_gap);
        s.add_separation(scheduler.1, desk_r, pad);

        // `dome` holds `camera`
        s.add_separation(dome_l, camera.0, pad);
        s.add_separation(camera.1, dome_r, pad);

        // `archive` spans from origin to at least `dome_r`, holding `catalogue`, `reducer`, `frames`.
        s.add_separation(arch_l, catalogue.0, pad);
        s.add_separation(catalogue.1, reducer.0, inner_gap);
        s.add_separation(reducer.1, frames.0, inner_gap);
        s.add_separation(frames.1, arch_r, pad);
        s.add_separation(dome_r, arch_r, 0);

        // Compactness springs on containers.
        s.objective.add_spring(desk_l, desk_r, 0, 2);
        s.objective.add_spring(dome_l, dome_r, 0, 2);
        s.objective.add_spring(arch_l, arch_r, 0, 2);

        // Cross-container vertical straight-edge alignment springs!
        let w_align = 20_000;
        s.objective.add_spring(people.2, catalogue.2, 0, w_align);
        s.objective.add_spring(scheduler.2, reducer.2, 0, w_align);
        s.objective.add_spring(camera.2, frames.2, 0, w_align);

        let sol = s.solve().unwrap();
        (
            s,
            sol,
            [
                people.2,
                catalogue.2,
                scheduler.2,
                reducer.2,
                camera.2,
                frames.2,
            ],
        )
    };

    for sched_w in [120 * U, 220 * U] {
        let (s, sol, [people_c, cat_c, sched_c, red_c, cam_c, frames_c]) =
            solve_observatory_x(sched_w);
        assert!(s.verify(sol.positions()));
        assert!(
            (sol.get(people_c) - sol.get(cat_c)).abs() <= U,
            "people/catalogue misaligned at sched_w={sched_w}: {} vs {}",
            sol.get(people_c),
            sol.get(cat_c)
        );
        assert!(
            (sol.get(sched_c) - sol.get(red_c)).abs() <= U,
            "scheduler/reducer misaligned at sched_w={sched_w}: {} vs {}",
            sol.get(sched_c),
            sol.get(red_c)
        );
        assert!(
            (sol.get(cam_c) - sol.get(frames_c)).abs() <= U,
            "camera/frames misaligned at sched_w={sched_w}: {} vs {}",
            sol.get(cam_c),
            sol.get(frames_c)
        );
    }
}

#[test]
fn asymmetric_tree_parent_centering() {
    // Three children with asymmetric widths: 40, 120, 60 (gaps 20):
    // Child 0: [0, 40], center = 20
    // Child 1: [60, 180], center = 120
    // Child 2: [200, 260], center = 230
    // Mean of child centres = (20 + 120 + 230) / 3 = 370 / 3 = 123.333... units.
    let mut s = Solver::new();
    let c0 = s.add_var();
    let c1 = s.add_var();
    let c2 = s.add_var();
    let parent = s.add_var();

    s.pin(c0, 20 * U);
    s.pin(c1, 120 * U);
    s.pin(c2, 230 * U);
    s.objective.add_center_spring(parent, vec![c0, c1, c2], 100);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    let expected = (20 * U + 120 * U + 230 * U) / 3;
    assert!(
        (sol.get(parent) - expected).abs() <= 1,
        "parent={}, expected={expected}",
        sol.get(parent)
    );
}

#[test]
fn table_row_to_row_hard_equalities() {
    // Two tables in one row: Table A has row 2 at offset +56 from top(A);
    // Table B has row 0 at offset +24 from top(B).
    // Hard equality `top(A) + 56 == top(B) + 24`, i.e., `top(A) + 32 == top(B)`.
    let mut s = Solver::new();
    let row_top = s.add_var();
    let row_bot = s.add_var();
    let top_a = s.add_var();
    let top_b = s.add_var();

    s.pin(row_top, 0);
    s.add_separation(row_top, top_a, 0);
    s.add_separation(row_top, top_b, 0);
    // Table A height = 100, Table B height = 80.
    s.add_separation(top_a, row_bot, 100 * U);
    s.add_separation(top_b, row_bot, 80 * U);
    // Hard row-to-row equality!
    s.add_equality(top_a, top_b, 32 * U);
    // Compactness
    s.objective.add_desired(top_a, 0, 1);
    s.objective.add_desired(top_b, 0, 1);
    s.objective.add_desired(row_bot, 0, 1);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(top_a), 0);
    assert_eq!(sol.get(top_b), 32 * U);
    assert_eq!(sol.get(top_a) + 56 * U, sol.get(top_b) + 24 * U);
    // Row bottom accommodates `top_b + 80 = 112` > `top_a + 100 = 100`.
    assert_eq!(sol.get(row_bot), 112 * U);
}

#[test]
fn infeasible_contradictory_cycles() {
    // 1. Positive 3-cycle of separations.
    let mut s = Solver::new();
    let [a, b, c] = s.add_vars(3).try_into().unwrap();
    let c0 = s.add_separation(a, b, 50 * U);
    let c1 = s.add_separation(b, c, 50 * U);
    let c2 = s.add_separation(c, a, 50 * U);
    assert_eq!(s.solve(), Err(SolveError::Infeasible(vec![c0, c1, c2])));

    // 2. Contradictory pins + separation.
    let mut s2 = Solver::new();
    let [x, y] = s2.add_vars(2).try_into().unwrap();
    let p0 = s2.pin(x, 0);
    let p1 = s2.pin(y, 100 * U);
    let sep = s2.add_separation(x, y, 150 * U);
    let err = s2.solve().unwrap_err();
    let SolveError::Infeasible(cycle) = err else {
        panic!("expected Infeasible, got {err:?}");
    };
    assert_eq!(cycle.len(), 3);
    assert!(cycle.contains(&p0));
    assert!(cycle.contains(&p1));
    assert!(cycle.contains(&sep));

    // 3. Contradictory equality + separation.
    let mut s3 = Solver::new();
    let [u, v] = s3.add_vars(2).try_into().unwrap();
    let e0 = s3.add_equality(u, v, 10 * U);
    let e1 = s3.add_separation(v, u, 20 * U);
    assert_eq!(s3.solve(), Err(SolveError::Infeasible(vec![e0, e1])));

    // 4. Positive self-loop.
    let mut s4 = Solver::new();
    let z = s4.add_var();
    let self_c = s4.add_separation(z, z, 1);
    assert_eq!(s4.solve(), Err(SolveError::Infeasible(vec![self_c])));

    // 5. Invalid variable index.
    let mut s5 = Solver::new();
    let _ = s5.add_var();
    s5.add_separation(Var(0), Var(99), 10);
    assert_eq!(s5.solve(), Err(SolveError::InvalidVar(99)));
}

#[test]
fn rounding_preserves_all_hard_constraints() {
    // Non-multiple separation gaps (1500, 2500 sub-units) projected to whole (1024) and even
    // (2048) scene units must preserve EVERY hard separation inequality!
    let mut s = Solver::new();
    let [a, b, c, d] = s.add_vars(4).try_into().unwrap();
    s.pin(a, 0);
    s.add_separation(a, b, 1500); // not a multiple of 1024 or 2048
    s.add_separation(b, c, 2500);
    s.add_equality(c, d, EVEN_UNIT); // aligned with both 1024 and 2048
    s.objective.add_desired(b, 1500, 1);
    s.objective.add_desired(c, 4000, 1);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));

    let whole = sol.round_whole(&s).unwrap();
    assert!(s.verify(&whole));
    assert!(whole.iter().all(|&p| p.rem_euclid(WHOLE_UNIT) == 0));

    let even = sol.round_even(&s).unwrap();
    assert!(s.verify(&even));
    assert!(even.iter().all(|&p| p.rem_euclid(EVEN_UNIT) == 0));

    // Unaligned equality cannot be projected to `EVEN_UNIT`.
    let mut bad = Solver::new();
    let [p, q] = bad.add_vars(2).try_into().unwrap();
    let eq_idx = bad.add_equality(p, q, 500);
    let bad_sol = bad.solve().unwrap();
    assert_eq!(
        bad_sol.round_even(&bad),
        Err(SolveError::UnalignedConstraint {
            index: eq_idx,
            quantum: EVEN_UNIT
        })
    );

    // Quantized cycle: continuously feasible (500 + 500 <= 1024), but rounding each separation
    // outward to 1024 requires 1024 + 1024 <= 1024, which is infeasible!
    let mut qcyc = Solver::new();
    let [x, y, z] = qcyc.add_vars(3).try_into().unwrap();
    qcyc.add_separation(x, y, 500);
    qcyc.add_separation(y, z, 500);
    qcyc.add_equality(x, z, WHOLE_UNIT);
    let qcyc_sol = qcyc.solve().unwrap();
    assert!(qcyc.verify(qcyc_sol.positions()));
    assert!(matches!(
        qcyc_sol.round_whole(&qcyc),
        Err(SolveError::Infeasible(_))
    ));

    // Non-positive quantum rejected.
    assert_eq!(sol.round_to(&s, 0), Err(SolveError::InvalidQuantum(0)));
    assert_eq!(sol.round_to(&s, -10), Err(SolveError::InvalidQuantum(-10)));
}

#[test]
fn floating_unpinned_component_gauge_fixed_deterministically() {
    // Two variables with a pairwise spring and a separation, NO pins and NO desired terms.
    let mut s = Solver::new();
    let [a, b] = s.add_vars(2).try_into().unwrap();
    s.add_separation(a, b, 50 * U);
    s.objective.add_spring(a, b, 0, 100);
    // Zero-weight terms are cleanly ignored.
    s.objective.add_desired(a, 999 * U, 0);
    s.objective.add_spring(a, b, 999 * U, 0);
    s.objective.add_center_spring(a, vec![b], 0);
    s.objective.add_center_spring(a, Vec::new(), 100);

    let sol = s.solve().unwrap();
    assert!(s.verify(sol.positions()));
    assert_eq!(sol.get(b) - sol.get(a), 50 * U);
}

#[test]
fn determinism_identical_across_runs() {
    let build = || {
        let mut s = Solver::new();
        let vars = s.add_vars(12);
        s.pin(vars[0], 0);
        for i in 0..11 {
            s.add_separation(vars[i], vars[i + 1], ((i as i64) * 7 + 15) * U);
        }
        s.add_equality(vars[2], vars[5], 180 * U);
        s.objective.add_spring(vars[1], vars[7], 300 * U, 50);
        s.objective.add_spring(vars[3], vars[9], 200 * U, 80);
        s.objective
            .add_center_spring(vars[4], vec![vars[1], vars[6], vars[10]], 30);
        for (i, &v) in vars.iter().enumerate() {
            s.objective.add_desired(v, (i as i64) * 40 * U, 3);
        }
        s
    };
    let s1 = build();
    let s2 = build();
    let sol1 = s1.solve().unwrap();
    let sol2 = s2.solve().unwrap();
    assert_eq!(sol1, sol2);
    assert_eq!(sol1.round_whole(&s1), sol2.round_whole(&s2));
    assert_eq!(sol1.round_even(&s1), sol2.round_even(&s2));
}

#[test]
fn property_random_systems_feasible_and_locally_optimal() {
    // Deterministic xorshift64 generator (zero external dependencies).
    let mut seed = 0x5EED_CAFE_BABE_1234u64;
    let mut next_u64 = || -> u64 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    for trial in 0..60 {
        let n = 4 + (next_u64() % 12) as usize;
        let mut s = Solver::new();
        let vars = s.add_vars(n);

        // Construct a guaranteed-feasible ground truth `truth[0..n]` in multiples of EVEN_UNIT.
        let mut truth = Vec::with_capacity(n);
        let mut cur = 0i64;
        for _ in 0..n {
            cur += ((next_u64() % 20) as i64) * EVEN_UNIT;
            truth.push(cur);
        }
        s.pin(vars[0], truth[0]);

        // Add DAG separations consistent with `truth`.
        for i in 0..n {
            for j in (i + 1)..n {
                if next_u64() % 3 == 0 {
                    let max_gap = truth[j] - truth[i];
                    let slack = ((next_u64() % 8) as i64) * EVEN_UNIT;
                    let gap = (max_gap - slack).max(0);
                    if next_u64() % 11 == 0 && gap == max_gap {
                        s.add_equality(vars[i], vars[j], gap);
                    } else {
                        s.add_separation(vars[i], vars[j], gap);
                    }
                }
            }
        }

        // Desired positions with varying weights.
        for &v in &vars {
            let d = ((next_u64() % 200) as i64) * U;
            let w = 1 + (next_u64() % 20);
            s.objective.add_desired(v, d, w);
        }

        // Pairwise alignment springs.
        for _ in 0..(n / 2) {
            let a = (next_u64() as usize) % n;
            let b = (next_u64() as usize) % n;
            if a != b {
                let off = (((next_u64() % 40) as i64) - 20) * U;
                let w = 1 + (next_u64() % 40);
                s.objective.add_spring(vars[a], vars[b], off, w);
            }
        }

        // One multi-variable centering spring.
        if n >= 4 {
            let p = (next_u64() as usize) % n;
            let c1 = (next_u64() as usize) % n;
            let c2 = (next_u64() as usize) % n;
            s.objective
                .add_center_spring(vars[p], vec![vars[c1], vars[c2]], 1 + (next_u64() % 15));
        }

        let sol = s.solve().expect("guaranteed-feasible system must solve");
        assert!(
            s.verify(sol.positions()),
            "trial {trial}: hard constraint violated"
        );

        // Quantized whole & even projections must also satisfy all hard constraints.
        let whole = sol.round_whole(&s).expect("whole rounding must succeed");
        assert!(s.verify(&whole), "trial {trial}: whole rounding violated");
        let even = sol.round_even(&s).expect("even rounding must succeed");
        assert!(s.verify(&even), "trial {trial}: even rounding violated");

        // Check that no single-variable feasible step of ±100 sub-units lowers `F(x)`.
        let base_obj = objective(&s, sol.positions());
        for i in 0..n {
            for delta in [-100i64, 100] {
                let mut cand = sol.positions().to_vec();
                cand[i] += delta;
                if s.verify(&cand) {
                    let cand_obj = objective(&s, &cand);
                    assert!(
                        cand_obj >= base_obj,
                        "trial {trial}: var {i} step {delta} improved objective {base_obj} -> {cand_obj}"
                    );
                }
            }
        }
    }
}

#[test]
fn stress_50_boxes_under_5ms() {
    // 50 boxes across 5 containers (10 boxes each = 100 edge vars + 10 container vars = 110 vars)
    // with cross-container straight-edge springs, centering springs, spanning constraints, and
    // container bounds.
    let mut s = Solver::new();
    let origin = s.add_var();
    s.pin(origin, 0);

    let mut containers = Vec::new();
    let mut boxes: Vec<Vec<(Var, Var, Var)>> = Vec::new();

    for c in 0..5 {
        let cl = s.add_var();
        let cr = s.add_var();
        containers.push((cl, cr));
        if c == 0 {
            s.add_separation(origin, cl, 0);
        } else {
            s.add_separation(containers[c - 1].1, cl, 48 * U);
        }
        s.objective.add_spring(cl, cr, 0, 2);

        let mut col_boxes: Vec<(Var, Var, Var)> = Vec::new();
        for b in 0..10 {
            let l = s.add_var();
            let r = s.add_var();
            let mid = s.add_var();
            let w = (60 + ((c * 13 + b * 17) % 60) as i64) * EVEN_UNIT;
            s.add_equality(l, r, w);
            s.add_equality(l, mid, w / 2);
            s.add_separation(cl, l, 16 * U);
            s.add_separation(r, cr, 16 * U);
            s.objective.add_desired(l, 0, 1);
            if b > 0 && b % 2 == 1 {
                // Pair up boxes side-by-side inside each container row.
                s.add_separation(col_boxes[b - 1].1, l, 24 * U);
            }
            col_boxes.push((l, r, mid));
        }
        boxes.push(col_boxes);
    }

    // Cross-container alignment springs & parent centering springs.
    for pair in boxes.windows(2) {
        for (left_box, right_box) in pair[0].iter().zip(pair[1].iter()) {
            s.objective
                .add_spring(left_box.2, right_box.2, 220 * U, 200);
        }
    }
    for col in &boxes {
        s.objective
            .add_center_spring(col[0].2, vec![col[2].2, col[4].2, col[6].2], 80);
    }

    // Warm one call, then measure solve + whole-unit rounding.
    let first = s.solve().unwrap();
    // The quickest of some runs is what the work costs; one run alone also measures what else the
    // machine does.
    let mut elapsed = Duration::MAX;
    let mut last = None;
    for _ in 0..10 {
        let t0 = Instant::now();
        let sol = s.solve().unwrap();
        let whole = sol.round_whole(&s).unwrap();
        elapsed = elapsed.min(t0.elapsed());
        last = Some((sol, whole));
    }
    let (sol, whole) = last.unwrap();

    assert_eq!(first, sol);
    assert!(s.verify(sol.positions()));
    assert!(s.verify(&whole));
    eprintln!(
        "50-box stress test ({} vars, {} hard constraints): {:?}",
        s.var_count(),
        s.hard.len(),
        elapsed
    );
    assert!(
        elapsed.as_millis() < 5,
        "50-box solve took {elapsed:?}, exceeding 5ms budget"
    );
}

#[test]
fn wide_mul_div_exactness() {
    // Test products far larger than `i128::MAX` (~1.7e38).
    let big = 1i128 << 90;
    let d = 1i128 << 60;
    assert_eq!(mul_div_i128(big, big, d), 1i128 << 120);
    assert_eq!(mul_div_i128(-big, big, d), -(1i128 << 120));
    assert_eq!(mul_div_i128(-big, -big, d), 1i128 << 120);

    // Rounding half-up on exact rational.
    assert_eq!(mul_div_i128(3, 5, 2), 8); // 15 / 2 = 7.5 -> 8
    assert_eq!(mul_div_i128(-3, 5, 2), -8);
    assert_eq!(mul_div_i128(100, 7, 3), 233); // 700 / 3 = 233.33 -> 233
}
