/*
 * SceneAlgebra.als — Relational model of Tympan's cross-stage Scene & Reveal algebra.
 *
 * Models orthogonal box chrome (Solid | BorderlessGroup | SoftBackdrop),
 * hierarchical containment (parent), non-hierarchical soft backdrop zones (Zone.over),
 * exterior box-anchored captions (Caption.anchor), edges with shared trunks,
 * reveal frames, AllowDecl frame projection, and KeyDecl / KeyEntry frame projection.
 *
 * Calibrated with:
 *   - Positive check:    EveryProjectedFrameAdmissible (UNSAT)
 *   - Non-vacuity probe: NonVacuousMultiFrame          (SAT)
 *   - Negative controls: MutantAnchorForgetsReveal     (SAT)
 *                        MutantKeyShownAtFrameOne      (SAT)
 */
module SceneAlgebra

open util/ordering[Frame] as F

sig Frame {}

abstract sig Chrome {}
one sig Solid, BorderlessGroup, SoftBackdrop extends Chrome {}

sig Box {
  chrome: one Chrome,
  parent: lone Box,
  boxReveal: one Frame
}

sig Zone {
  zoneChrome: one SoftBackdrop,
  over: some Box,
  zoneReveal: one Frame
}

sig Caption {
  anchor: one Box,
  capParent: lone Box,
  capReveal: one Frame
}

sig Trunk {
  trunkReveal: one Frame
}

sig Edge {
  src: one Box,
  dst: one Box,
  trunk: lone Trunk,
  edgeReveal: one Frame
}

sig AllowDecl {
  allowBoxes: set Box,
  allowEdges: set Edge
}

sig KeyEntry {
  refBoxes: set Box,
  refEdges: set Edge,
  refZones: set Zone,
  entryReveal: one Frame
}

sig KeyDecl {
  keyBox: lone Box,
  entries: some KeyEntry,
  keyReveal: one Frame
}

/* Earliest frame in a non-empty set of frames. */
fun earliest[fs: set Frame]: lone Frame {
  { f: fs | all g: fs | F/lte[f, g] }
}

/* Structural well-formedness shared by the positive model and mutants. */
pred WellFormedScene {
  // Containment tree is acyclic; non-solid chrome cannot be a Solid key card.
  no b: Box | b in b.^parent
  all b: Box | some b.parent => b.parent.chrome in Solid + BorderlessGroup

  // Zones only cover non-backdrop boxes, and their reveal is the earliest covered box.
  all z: Zone {
    all b: z.over | b.chrome != SoftBackdrop
    z.zoneReveal = earliest[z.over.boxReveal]
  }

  // Captions anchor to a visible solid box (not a borderless group or backdrop),
  // and their spatial parent is distinct from their anchor.
  all c: Caption {
    c.anchor.chrome = Solid
    c.capParent != c.anchor
    some c.capParent => c.capParent.chrome in Solid + BorderlessGroup
  }

  // Edges connect distinct non-backdrop, non-borderless boxes.
  all e: Edge {
    e.src != e.dst
    e.src.chrome = Solid
    e.dst.chrome = Solid
  }

  // Every trunk is used by at least one edge and reveals with its earliest edge.
  all t: Trunk {
    some trunk.t
    t.trunkReveal = earliest[(trunk.t).edgeReveal]
  }

  // Every allow names at least one subject.
  all a: AllowDecl | some a.allowBoxes or some a.allowEdges

  // Key entries are owned by a key and reference at least one figure subject (no whole-figure A002).
  all ke: KeyEntry {
    one entries.ke
    some ke.refBoxes or some ke.refEdges or some ke.refZones
  }
  all k: KeyDecl {
    some k.keyBox => {
      k.keyBox.chrome = Solid
      no parent.(k.keyBox)
      no anchor.(k.keyBox)
      no src.(k.keyBox) and no dst.(k.keyBox)
      no over.(k.keyBox)
    }
  }

  // Reveal monotonicity for parent containment and edge endpoints.
  all b: Box | some b.parent => F/lte[b.parent.boxReveal, b.boxReveal]
  all e: Edge {
    F/lte[e.src.boxReveal, e.edgeReveal]
    F/lte[e.dst.boxReveal, e.edgeReveal]
  }

  // Every frame introduces at least one new box or edge (no empty step frames).
  all f: Frame | some (boxReveal.f) or some (edgeReveal.f)
}

/* Hypothesis A: an anchored caption appears no earlier than its anchor and spatial parent. */
pred AnchorMonotone {
  all c: Caption {
    F/lte[c.anchor.boxReveal, c.capReveal]
    some c.capParent => F/lte[c.capParent.boxReveal, c.capReveal]
  }
}

/* Hypothesis B: each key entry appears with its earliest referenced subject,
 * and the key card (if placed) appears with its earliest entry. */
pred KeyRevealFollowsSubjects {
  all ke: KeyEntry |
    ke.entryReveal = earliest[ke.refBoxes.boxReveal + ke.refEdges.edgeReveal + ke.refZones.zoneReveal]
  all k: KeyDecl {
    k.keyReveal = earliest[k.entries.entryReveal]
    some k.keyBox => k.keyBox.boxReveal = k.keyReveal
  }
}

/* Mutant B: erroneously forces key entries and key card to appear unconditionally at frame 1. */
pred KeyAlwaysAtFirstFrame {
  all ke: KeyEntry | ke.entryReveal = F/first
  all k: KeyDecl {
    k.keyReveal = F/first
    some k.keyBox => k.keyBox.boxReveal = F/first
  }
}

/* Frame projection: items visible in frame f. */
fun visBoxes[f: Frame]: set Box {
  { b: Box | F/lte[b.boxReveal, f] }
}

fun visZones[f: Frame]: set Zone {
  { z: Zone | F/lte[z.zoneReveal, f] }
}

fun visCaptions[f: Frame]: set Caption {
  { c: Caption | F/lte[c.capReveal, f] }
}

fun visEdges[f: Frame]: set Edge {
  { e: Edge | F/lte[e.edgeReveal, f] }
}

fun visTrunks[f: Frame]: set Trunk {
  { t: Trunk | F/lte[t.trunkReveal, f] }
}

/* Allows are handed to the kernel in frame f only when all referenced subjects are visible. */
fun visAllows[f: Frame]: set AllowDecl {
  { a: AllowDecl | a.allowBoxes in visBoxes[f] and a.allowEdges in visEdges[f] }
}

fun visKeyEntries[f: Frame]: set KeyEntry {
  { ke: KeyEntry | F/lte[ke.entryReveal, f] }
}

fun visKeys[f: Frame]: set KeyDecl {
  { k: KeyDecl | F/lte[k.keyReveal, f] }
}

/* Admissibility of a single projected frame scene handed to the kernel checker. */
pred FrameAdmissible[f: Frame] {
  let vb = visBoxes[f], vz = visZones[f], vc = visCaptions[f],
      ve = visEdges[f], vt = visTrunks[f], va = visAllows[f],
      vke = visKeyEntries[f], vk = visKeys[f] {
    // 1. Parent closure: no visible box lacks its container.
    all b: vb | some b.parent => b.parent in vb

    // 2. Zone coherence: visible zones cover at least one visible box,
    //    and any visible covered box has its zone visible.
    all z: vz | some (z.over & vb)
    all z: Zone | some (z.over & vb) => z in vz

    // 3. Caption coherence: every visible caption has its anchor and parent visible.
    all c: vc {
      c.anchor in vb
      some c.capParent => c.capParent in vb
    }

    // 4. Edge and trunk coherence: endpoints and shared trunk are visible.
    all e: ve {
      e.src in vb
      e.dst in vb
      some e.trunk => e.trunk in vt
    }
    all t: vt | some ((trunk.t) & ve)

    // 5. Allow coherence: no premature A001 from referencing unrevealed items.
    all a: va | a.allowBoxes in vb and a.allowEdges in ve

    // 6. Key coherence: no premature A002 from legend entries whose subjects are not yet shown.
    all ke: vke | some (ke.refBoxes & vb) or some (ke.refEdges & ve) or some (ke.refZones & vz)
    all k: vk {
      some (k.entries & vke)
      some k.keyBox => k.keyBox in vb
    }
  }
}

/* Positive safety assertion: every projected frame is kernel-admissible. */
assert EveryProjectedFrameAdmissible {
  (WellFormedScene and AnchorMonotone and KeyRevealFollowsSubjects) =>
    all f: Frame | FrameAdmissible[f]
}
check EveryProjectedFrameAdmissible for 4

/* Non-vacuity probe: a multi-frame scene exercising all orthogonal features exists. */
pred NonVacuousMultiFrame {
  WellFormedScene
  AnchorMonotone
  KeyRevealFollowsSubjects
  all f: Frame | FrameAdmissible[f]
  #Frame >= 2
  some b: Box | b.chrome = BorderlessGroup and some parent.b
  some z: Zone | some z.over
  some c: Caption | some c.capParent
  some e: Edge | some e.trunk
  some AllowDecl
  some k: KeyDecl | some k.keyBox and some k.entries
  some b: Box | b.boxReveal != F/first
}
run NonVacuousMultiFrame for 4 but 5 Box

/* Negative control 1: forgetting reveal monotonicity on anchored captions yields an orphan caption. */
assert MutantAnchorForgetsReveal {
  (WellFormedScene and KeyRevealFollowsSubjects) =>
    all f: Frame | FrameAdmissible[f]
}
check MutantAnchorForgetsReveal for 4

/* Negative control 2: showing the key unconditionally at frame 1 causes premature A002 mismatch. */
assert MutantKeyShownAtFrameOne {
  (WellFormedScene and AnchorMonotone and KeyAlwaysAtFirstFrame) =>
    all f: Frame | FrameAdmissible[f]
}
check MutantKeyShownAtFrameOne for 4
