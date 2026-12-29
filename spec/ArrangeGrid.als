/*
 * ArrangeGrid.als — Relational model of `tympan arrange` (#42) discrete CSS-grid
 * assignment and `--keep` order preservation.
 *
 * Models discrete grid coordinates (Row x Col), multi-cell spans, pairwise disjoint
 * sibling spans, and `--keep` insertion of new rows/columns around previously placed
 * boxes without permuting their relative row/column order.
 *
 * Calibrated with:
 *   - Positive check:    ArrangeGridSound     (UNSAT)
 *   - Non-vacuity probe: NonVacuousKeepGrid   (SAT)
 *   - Negative controls: MutantLShapedSpan    (SAT)
 *                        MutantKeepDropsOrder (SAT)
 */
module ArrangeGrid

open util/ordering[OldRow] as OR
open util/ordering[OldCol] as OC
open util/ordering[Row] as R
open util/ordering[Col] as C

sig OldRow {}
sig OldCol {}
sig Row {}
sig Col {}

sig Box {
  rMin: one Row,
  rMax: one Row,
  cMin: one Col,
  cMax: one Col,
  cells: Row -> Col
}

sig KeptBox extends Box {
  oldRMin: one OldRow,
  oldRMax: one OldRow,
  oldCMin: one OldCol,
  oldCMax: one OldCol
}

/* Mapping of previous grid tracks into the arranged grid under `--keep`. */
one sig TrackMap {
  rowMap: OldRow -> one Row,
  colMap: OldCol -> one Col
}

/* Base structural constraints for box bounds and old kept grid validity. */
pred BaseGrid {
  // Every box's bounding rectangle is non-empty and properly ordered.
  all b: Box {
    R/lte[b.rMin, b.rMax]
    C/lte[b.cMin, b.cMax]
  }

  // Pairwise non-overlapping bounding rectangles for distinct sibling boxes.
  all disj b1, b2: Box |
    R/lt[b1.rMax, b2.rMin] or R/lt[b2.rMax, b1.rMin] or
    C/lt[b1.cMax, b2.cMin] or C/lt[b2.cMax, b1.cMin]

  // Previously placed boxes formed a valid old grid.
  all k: KeptBox {
    OR/lte[k.oldRMin, k.oldRMax]
    OC/lte[k.oldCMin, k.oldCMax]
    k.rMin = TrackMap.rowMap[k.oldRMin]
    k.rMax = TrackMap.rowMap[k.oldRMax]
    k.cMin = TrackMap.colMap[k.oldCMin]
    k.cMax = TrackMap.colMap[k.oldCMax]
  }
  all disj k1, k2: KeptBox |
    OR/lt[k1.oldRMax, k2.oldRMin] or OR/lt[k2.oldRMax, k1.oldRMin] or
    OC/lt[k1.oldCMax, k2.oldCMin] or OC/lt[k2.oldCMax, k1.oldCMin]
}

/* Exact rectangular cell expansion: cells[b] is the full interval product [rMin..rMax] x [cMin..cMax]. */
pred FullRectCells {
  all b: Box |
    b.cells = { r: Row, c: Col |
      R/lte[b.rMin, r] and R/lte[r, b.rMax] and
      C/lte[b.cMin, c] and C/lte[c, b.cMax]
    }
}

/* Mutant cell expansion: cells lie within the bounding box and touch all four sides,
 * but may omit an interior/corner cell (allowing L-shaped spans). */
pred LooseBoundedCells {
  all b: Box {
    all r: Row, c: Col | (r -> c) in b.cells => (
      R/lte[b.rMin, r] and R/lte[r, b.rMax] and
      C/lte[b.cMin, c] and C/lte[c, b.cMax]
    )
    b.rMin in b.cells.Col
    b.rMax in b.cells.Col
    b.cMin in Row.(b.cells)
    b.cMax in Row.(b.cells)
  }
}

/* Strictly order-preserving injection of old tracks into new tracks. */
pred OrderPreservingTrackMap {
  all r1, r2: OldRow | OR/lt[r1, r2] => R/lt[TrackMap.rowMap[r1], TrackMap.rowMap[r2]]
  all c1, c2: OldCol | OC/lt[c1, c2] => C/lt[TrackMap.colMap[c1], TrackMap.colMap[c2]]
}

/* Mutant track map: merely injective (may permute existing rows/columns). */
pred InjectiveOnlyTrackMap {
  all disj r1, r2: OldRow | TrackMap.rowMap[r1] != TrackMap.rowMap[r2]
  all disj c1, c2: OldCol | TrackMap.colMap[c1] != TrackMap.colMap[c2]
}

/* Target property 1: every box occupies a non-empty contiguous rectangle of cells. */
pred SpanIsContiguousRect {
  all b: Box {
    some b.cells
    let rs = b.cells.Col, cs = Row.(b.cells) {
      b.cells = rs -> cs
      all r1, r2, rm: Row |
        (r1 in rs and r2 in rs and R/lte[r1, rm] and R/lte[rm, r2]) => rm in rs
      all c1, c2, cm: Col |
        (c1 in cs and c2 in cs and C/lte[c1, cm] and C/lte[cm, c2]) => cm in cs
    }
  }
}

/* Target property 2: distinct sibling boxes occupy pairwise disjoint cell sets. */
pred DisjointSiblingSpans {
  all disj b1, b2: Box | no (b1.cells & b2.cells)
}

/* Target property 3: `--keep` preserves strict relative row/column order of kept boxes. */
pred KeepPreservesRelativeOrder {
  all disj k1, k2: KeptBox {
    OR/lt[k1.oldRMax, k2.oldRMin] =>
      (all r1: k1.cells.Col, r2: k2.cells.Col | R/lt[r1, r2])
    OC/lt[k1.oldCMax, k2.oldCMin] =>
      (all c1: Row.(k1.cells), c2: Row.(k2.cells) | C/lt[c1, c2])
  }
}

/* Positive safety assertion: valid discrete grid assignment satisfies all three invariants. */
assert ArrangeGridSound {
  (BaseGrid and FullRectCells and OrderPreservingTrackMap) =>
    (SpanIsContiguousRect and DisjointSiblingSpans and KeepPreservesRelativeOrder)
}
check ArrangeGridSound for 4 but 3 OldRow, 3 OldCol, 4 Row, 4 Col

/* Non-vacuity probe: kept boxes + newly placed spanning box + inserted grid track. */
pred NonVacuousKeepGrid {
  BaseGrid
  FullRectCells
  OrderPreservingTrackMap
  SpanIsContiguousRect
  DisjointSiblingSpans
  KeepPreservesRelativeOrder
  #KeptBox >= 2
  some (Box - KeptBox)
  some b: Box | b.rMin != b.rMax or b.cMin != b.cMax
  #Row > #OldRow
}
run NonVacuousKeepGrid for 4 but 2 OldRow, 2 OldCol, 4 Row, 4 Col

/* Negative control 1: loose bounded cells permit L-shaped spans, violating SpanIsContiguousRect. */
assert MutantLShapedSpan {
  (BaseGrid and LooseBoundedCells and OrderPreservingTrackMap) =>
    SpanIsContiguousRect
}
check MutantLShapedSpan for 3

/* Negative control 2: injective-only track map permits permuting kept boxes, violating relative order. */
assert MutantKeepDropsOrder {
  (BaseGrid and FullRectCells and InjectiveOnlyTrackMap) =>
    KeepPreservesRelativeOrder
}
check MutantKeepDropsOrder for 3
