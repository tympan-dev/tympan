/*
 * AlignmentAlgebra.als — Relational model of nested container grid partial orders
 * combined with symmetric cross-container align_with equivalence classes.
 *
 * Proves that a global 1D placement satisfying all hard grid separation constraints
 * (strictLeft) and symmetric align_with equalities (alignX) exists if and only if
 * the quotient graph of strictLeft modulo the equivalence closure of alignX is acyclic.
 *
 * Calibrated with:
 *   - Positive check:    QuotientAcyclicIffFeasible (UNSAT)
 *   - Non-vacuity probe: NonVacuousNestedAlign      (SAT)
 *   - Negative controls: MutantSameRowOnlyCheck     (SAT)
 *                        MutantDirectedAlignOnly    (SAT)
 */
module AlignmentAlgebra

sig Box {
  parent: lone Box,
  strictLeft: set Box,
  alignX: set Box
}

/* Arbitrary candidate 1D placement used to universally quantify over placements. */
one sig CandidateLayout {
  pos: Box -> one Int
}

/* Equivalence closure of symmetric align_with on the horizontal axis. */
fun alignEq: Box -> Box {
  *(alignX + ~alignX)
}

/* Directed edge on the quotient graph of align_with equivalence classes. */
fun quotientEdge: Box -> Box {
  alignEq . strictLeft . alignEq
}

/* Structural well-formedness of nested containers and grid order. */
pred WellFormedAlignment {
  // Containment is acyclic.
  no b: Box | b in b.^parent

  // strictLeft is irreflexive and acyclic within the grid hierarchy.
  no (iden & ^strictLeft)

  // Grid ordering is only declared between siblings in the same container
  // (or inherited from strictly-left ancestor containers).
  all a, b: Box | b in a.strictLeft => (
    a.parent = b.parent or
    (some pa: a.^parent, pb: b.^parent | pb in pa.strictLeft)
  )

  // A box cannot align with its own ancestor or descendant along a strict container order.
  all a, b: Box | b in a.alignX => (a not in b.^parent and b not in a.^parent)
}

/* Exact feasibility criterion: quotient graph modulo alignEq is acyclic. */
pred QuotientAcyclic {
  no (iden & ^quotientEdge)
}

/* Constructive topological rank: number of strict quotient predecessors. */
fun topoPos[b: Box]: Int {
  #( (^quotientEdge) . b )
}

/* Whether the constructive topological rank satisfies all hard constraints. */
pred ValidTopoPlacement {
  all a, b: Box | b in a.alignX => topoPos[a] = topoPos[b]
  all a, b: Box | b in a.strictLeft => topoPos[a] < topoPos[b]
}

/* Whether the arbitrary CandidateLayout satisfies all hard constraints. */
pred ValidCandidatePlacement {
  all a, b: Box | b in a.alignX => CandidateLayout.pos[a] = CandidateLayout.pos[b]
  all a, b: Box | b in a.strictLeft => CandidateLayout.pos[a] < CandidateLayout.pos[b]
}

/* Positive theorem: quotient acyclicity is both necessary (for any placement)
 * and sufficient (via constructive topological rank) for 1D feasibility. */
assert QuotientAcyclicIffFeasible {
  WellFormedAlignment => (
    (QuotientAcyclic => ValidTopoPlacement) and
    (ValidCandidatePlacement => QuotientAcyclic)
  )
}
check QuotientAcyclicIffFeasible for 5 but 4 Int

/* Non-vacuity probe: two stacked sibling containers with cross-container symmetric
 * align_with and local grid ordering admit a valid global placement. */
pred NonVacuousNestedAlign {
  WellFormedAlignment
  QuotientAcyclic
  ValidTopoPlacement
  ValidCandidatePlacement
  some disj c1, c2: Box {
    no c1.parent and no c2.parent
    some disj a, b: Box | a.parent = c1 and b.parent = c1 and b in a.strictLeft
    some disj d, e: Box | d.parent = c2 and e.parent = c2 and e in d.strictLeft
    some x: parent.c1, y: parent.c2 | y in x.alignX
  }
}
run NonVacuousNestedAlign for 6 but 4 Int

/* Flawed local check 1: checks only that no aligned pair is directly/transitively
 * ordered by strictLeft within a single container, missing cross-container 2-cycles. */
pred SameRowOnlyCheck {
  no a, b: Box | b in a.^strictLeft and b in a.alignEq
}

assert MutantSameRowOnlyCheck {
  (WellFormedAlignment and SameRowOnlyCheck) => QuotientAcyclic
}
check MutantSameRowOnlyCheck for 6 but 4 Int

/* Flawed local check 2: treats alignX as one-way (directed) instead of symmetric. */
pred DirectedAlignOnlyCheck {
  let qDir = (*alignX) . strictLeft . (*alignX) |
    no (iden & ^qDir)
}

assert MutantDirectedAlignOnly {
  (WellFormedAlignment and DirectedAlignOnlyCheck) => QuotientAcyclic
}
check MutantDirectedAlignOnly for 6 but 4 Int
