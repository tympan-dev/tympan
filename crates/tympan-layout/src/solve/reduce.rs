//! Contracting exact equalities and pins into rigid super-variables, and restating the
//! inequalities and objective over them.

use std::collections::BTreeMap;

use super::exact::{add_i128, mul_i128, neg_i128, sub_i128};
use super::{CenterSpringTerm, DesiredTerm, FRAC_SCALE, HardConstraint, Solver, SpringTerm};

#[derive(Clone, Copy, Debug)]
pub(super) struct ReducedIneq {
    pub(super) left: usize,
    pub(super) right: usize,
    pub(super) gap: i128,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ReducedDesired {
    pub(super) group: usize,
    pub(super) target: i128,
    pub(super) weight: i128,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ReducedSpring {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) constant: i128,
    pub(super) weight: i128,
}

#[derive(Clone, Debug)]
pub(super) struct ReducedCenter {
    pub(super) terms: Vec<(usize, i128)>,
    pub(super) constant: i128,
    pub(super) weight: i128,
}

pub(super) struct ReducedSystem {
    pub(super) num_groups: usize,
    pub(super) pin_group: Option<usize>,
    pub(super) var_group: Vec<usize>,
    pub(super) var_off: Vec<i128>,
    pub(super) init_feasible: Vec<i128>,
    pub(super) ineqs: Vec<ReducedIneq>,
    pub(super) desired: Vec<ReducedDesired>,
    pub(super) springs: Vec<ReducedSpring>,
    pub(super) centers: Vec<ReducedCenter>,
}

/// Which super-variable each variable belongs to, and where it sits in it.
struct Groups {
    var_group: Vec<usize>,
    var_off: Vec<i128>,
    count: usize,
    /// The group that the pins hold at zero.
    pin: Option<usize>,
}

impl Groups {
    fn group(&self, var: usize) -> usize {
        self.var_group.get(var).copied().unwrap_or(0)
    }

    fn off(&self, var: usize) -> i128 {
        self.var_off.get(var).copied().unwrap_or(0)
    }
}

impl ReducedSystem {
    /// Contracts exact equalities and pins into rigid super-variables `z[0..num_groups]`.
    pub(super) fn new(solver: &Solver, bf_potentials: &[i128]) -> ReducedSystem {
        let groups = contract(&solver.hard, solver.var_count);
        let init_feasible = initial_point(&groups, bf_potentials);
        let ineqs = inequalities(&solver.hard, &groups);
        // Reduce objective terms into super-variable linear residuals: `w * (sum a_k z_k + c)^2`.
        let objective = &solver.objective;
        let desired = desired_terms(&objective.desired, &groups);
        let springs = spring_terms(&objective.springs, &groups);
        let centers = center_terms(&objective.centers, &groups);
        ReducedSystem {
            num_groups: groups.count,
            pin_group: groups.pin,
            var_group: groups.var_group,
            var_off: groups.var_off,
            init_feasible,
            ineqs,
            desired,
            springs,
            centers,
        }
    }
}

/// Each variable's super-variable: the variables that exact equalities and pins join.
fn contract(hard: &[HardConstraint], var_count: usize) -> Groups {
    let anchor = var_count;
    let nodes = anchor.saturating_add(1);
    let eq_adj = equalities(hard, anchor, nodes);

    let mut node_group: Vec<Option<usize>> = vec![None; nodes];
    let mut node_off: Vec<i128> = vec![0; nodes];
    let mut num_groups: usize = 0;

    // First BFS from `anchor` so any pinned variables land in `pin_group = 0`.
    let mut queue = Vec::with_capacity(nodes);
    let pin_group = if !eq_adj.get(anchor).is_none_or(Vec::is_empty) {
        let gid = num_groups;
        num_groups = num_groups.saturating_add(1);
        assign_eq_component(
            anchor,
            gid,
            &eq_adj,
            &mut node_group,
            &mut node_off,
            &mut queue,
        );
        Some(gid)
    } else {
        None
    };

    // Remaining variables in deterministic index order.
    for v in 0..var_count {
        if node_group.get(v).copied().flatten().is_none() {
            let gid = num_groups;
            num_groups = num_groups.saturating_add(1);
            assign_eq_component(v, gid, &eq_adj, &mut node_group, &mut node_off, &mut queue);
        }
    }

    let mut var_group = Vec::with_capacity(var_count);
    let mut var_off = Vec::with_capacity(var_count);
    for v in 0..var_count {
        var_group.push(node_group.get(v).copied().flatten().unwrap_or(0));
        var_off.push(node_off.get(v).copied().unwrap_or(0));
    }

    Groups {
        var_group,
        var_off,
        count: num_groups,
        pin: pin_group,
    }
}

/// The exact equalities and pins as an undirected graph.
fn equalities(hard: &[HardConstraint], anchor: usize, nodes: usize) -> Vec<Vec<(usize, i128)>> {
    // Undirected adjacency list of exact equalities and pins: `(neighbor, delta)` meaning
    // `x[neighbor] = x[node] + delta`.
    let mut eq_adj: Vec<Vec<(usize, i128)>> = vec![Vec::new(); nodes];
    for hc in hard {
        match *hc {
            HardConstraint::Sep(c) if c.exact => {
                let w = i128::from(c.min_gap);
                if let Some(adj) = eq_adj.get_mut(c.left.0) {
                    adj.push((c.right.0, w));
                }
                if let Some(adj) = eq_adj.get_mut(c.right.0) {
                    adj.push((c.left.0, neg_i128(w)));
                }
            }
            HardConstraint::Pin { var, value } => {
                let w = i128::from(value);
                if let Some(adj) = eq_adj.get_mut(anchor) {
                    adj.push((var.0, w));
                }
                if let Some(adj) = eq_adj.get_mut(var.0) {
                    adj.push((anchor, neg_i128(w)));
                }
            }
            HardConstraint::Sep(_) => {}
        }
    }
    eq_adj
}

fn assign_eq_component(
    root: usize,
    gid: usize,
    eq_adj: &[Vec<(usize, i128)>],
    node_group: &mut [Option<usize>],
    node_off: &mut [i128],
    queue: &mut Vec<usize>,
) {
    queue.clear();
    if let Some(slot) = node_group.get_mut(root) {
        *slot = Some(gid);
    }
    if let Some(slot) = node_off.get_mut(root) {
        *slot = 0;
    }
    queue.push(root);
    let mut head = 0;
    while head < queue.len() {
        let u = queue.get(head).copied().unwrap_or(0);
        head = head.saturating_add(1);
        let u_off = node_off.get(u).copied().unwrap_or(0);
        let Some(neighbors) = eq_adj.get(u) else {
            continue;
        };
        for &(v, delta) in neighbors {
            if node_group.get(v).copied().flatten().is_some() {
                continue;
            }
            if let Some(slot) = node_group.get_mut(v) {
                *slot = Some(gid);
            }
            if let Some(slot) = node_off.get_mut(v) {
                *slot = add_i128(u_off, delta);
            }
            queue.push(v);
        }
    }
}

/// A feasible point to fall back on.
fn initial_point(groups: &Groups, bf_potentials: &[i128]) -> Vec<i128> {
    let (num_groups, pin_group) = (groups.count, groups.pin);
    // Initial feasible super-variable potentials from Bellman-Ford (guaranteed feasible!).
    let mut init_feasible = vec![0i128; num_groups];
    let mut seen_group = vec![false; num_groups];
    if let Some(pg) = pin_group {
        if let Some(slot) = init_feasible.get_mut(pg) {
            *slot = 0;
        }
        if let Some(slot) = seen_group.get_mut(pg) {
            *slot = true;
        }
    }
    for v in 0..groups.var_group.len() {
        let g = groups.group(v);
        if !seen_group.get(g).copied().unwrap_or(true) {
            let pot = bf_potentials.get(v).copied().unwrap_or(0);
            let off = groups.off(v);
            if let Some(slot) = init_feasible.get_mut(g) {
                *slot = mul_i128(sub_i128(pot, off), FRAC_SCALE);
            }
            if let Some(slot) = seen_group.get_mut(g) {
                *slot = true;
            }
        }
    }
    init_feasible
}

fn inequalities(hard: &[HardConstraint], groups: &Groups) -> Vec<ReducedIneq> {
    // Reduce separation inequalities and deduplicate parallel edges keeping the tightest gap.
    let mut best_ineqs: BTreeMap<(usize, usize), i128> = BTreeMap::new();
    for hc in hard {
        if let HardConstraint::Sep(c) = *hc
            && !c.exact
        {
            let gl = groups.group(c.left.0);
            let gr = groups.group(c.right.0);
            if gl == gr {
                continue;
            }
            let ol = groups.off(c.left.0);
            let or = groups.off(c.right.0);
            // x[l] + min_gap <= x[r]  <=>  z[gl] + (min_gap + ol - or) <= z[gr]
            let eff_gap = sub_i128(add_i128(i128::from(c.min_gap), ol), or);
            best_ineqs
                .entry((gl, gr))
                .and_modify(|g| {
                    if eff_gap > *g {
                        *g = eff_gap;
                    }
                })
                .or_insert(eff_gap);
        }
    }
    best_ineqs
        .into_iter()
        .map(|((left, right), gap)| ReducedIneq { left, right, gap })
        .collect()
}

fn desired_terms(terms: &[DesiredTerm], groups: &Groups) -> Vec<ReducedDesired> {
    let mut desired_terms = Vec::with_capacity(terms.len());
    for t in terms {
        let g = groups.group(t.var.0);
        if Some(g) == groups.pin {
            continue;
        }
        let off = groups.off(t.var.0);
        // x[v] - desired = z[g] + (off - desired)
        desired_terms.push(ReducedDesired {
            group: g,
            target: sub_i128(i128::from(t.desired), off),
            weight: i128::from(t.weight),
        });
    }
    desired_terms
}

fn spring_terms(terms: &[SpringTerm], groups: &Groups) -> Vec<ReducedSpring> {
    let mut spring_terms = Vec::with_capacity(terms.len());
    for s in terms {
        let ga = groups.group(s.a.0);
        let gb = groups.group(s.b.0);
        if ga == gb {
            continue;
        }
        let oa = groups.off(s.a.0);
        let ob = groups.off(s.b.0);
        // x[a] + offset - x[b] = z[ga] - z[gb] + (oa + offset - ob)
        let constant = sub_i128(add_i128(oa, i128::from(s.offset)), ob);
        spring_terms.push(ReducedSpring {
            a: ga,
            b: gb,
            constant,
            weight: i128::from(s.weight),
        });
    }
    spring_terms
}

fn center_terms(terms: &[CenterSpringTerm], groups: &Groups) -> Vec<ReducedCenter> {
    let pin_group = groups.pin;
    let mut center_terms = Vec::with_capacity(terms.len());
    for c in terms {
        let k = i128::try_from(c.children.len()).unwrap_or(0);
        if k <= 0 {
            continue;
        }
        let mut coeffs: BTreeMap<usize, i128> = BTreeMap::new();
        let mut constant: i128 = 0;

        let gp = groups.group(c.parent.0);
        let op = groups.off(c.parent.0);
        constant = add_i128(constant, mul_i128(k, op));
        if Some(gp) != pin_group {
            let entry = coeffs.entry(gp).or_insert(0);
            *entry = add_i128(*entry, k);
        }

        for &ch in &c.children {
            let gc = groups.group(ch.0);
            let oc = groups.off(ch.0);
            constant = sub_i128(constant, oc);
            if Some(gc) != pin_group {
                let entry = coeffs.entry(gc).or_insert(0);
                *entry = sub_i128(*entry, 1);
            }
        }

        let reduced: Vec<(usize, i128)> = coeffs
            .into_iter()
            .filter(|&(_, coeff)| coeff != 0)
            .collect();
        if !reduced.is_empty() {
            center_terms.push(ReducedCenter {
                terms: reduced,
                constant,
                weight: i128::from(c.weight),
            });
        }
    }
    center_terms
}
