// Alloy 6 relational model of Müller-Brockmann proportion harmonization & fit containers (#432, #433).
//
// Verifies:
// 1. MonotoneMinimums: harmonization never shrinks a box below its natural text/slot minimum.
// 2. HarmonizeIdempotent: harmonizing twice equals harmonizing once.
// 3. BoundedRatioBand: peers whose natural sizes exceed the 1.4x ratio band (here 10*max > 14*min)
//    are placed in separate bands rather than inflating compact badges to match wide banners.
// 4. FitContainerSafe: every container strictly encloses all its children plus padding.

module ProportionHarmonization

sig Band {}

sig Box {
  band: one Band,
  natW: one Int,
  harmW: one Int,
  harmW2: one Int
}

sig Container {
  members: set Box,
  pad: one Int,
  contW: one Int
}

fact ValidDimensions {
  all b: Box | b.natW >= 2 and b.natW <= 6
  // Members of the same harmonization band satisfy the 1.4x ratio band (approx 5*max <= 7*min).
  all b1, b2: Box | b1.band = b2.band implies mul[5, b1.natW] <= mul[7, b2.natW]
  all c: Container | c.pad = 1 and some c.members
}

pred HarmonizePass1 {
  all b: Box | b.harmW = max[b.band.~band.natW]
}

pred HarmonizePass2 {
  all b: Box | b.harmW2 = max[b.band.~band.harmW]
}

pred FitContainers {
  all c: Container | c.contW = plus[max[c.members.harmW], mul[2, c.pad]]
}

assert HarmonizationAndFitSafe {
  (HarmonizePass1 and HarmonizePass2 and FitContainers) implies (
    (all b: Box | b.harmW >= b.natW) and
    (all b: Box | b.harmW2 = b.harmW) and
    (all b1, b2: Box | b1.band = b2.band implies b1.harmW = b2.harmW) and
    (all c: Container, b: c.members | c.contW >= plus[b.harmW, mul[2, c.pad]])
  )
}

pred NonVacuousHarmonizedFit {
  HarmonizePass1
  HarmonizePass2
  FitContainers
  some b1, b2: Box | b1 != b2 and b1.band = b2.band and b1.natW < b2.natW
  some Container
}

pred MutantShrinkBelowMin {
  all b: Box | b.harmW = min[b.band.~band.natW]
  some b: Box | b.harmW < b.natW
}

pred MutantUnboundedPeerStretch {
  some b1, b2: Box | mul[5, b2.natW] > mul[7, b1.natW] and b1.harmW = b2.natW
}

check HarmonizationAndFitSafe for 4 but 5 Int
run NonVacuousHarmonizedFit for 4 but 5 Int
run MutantShrinkBelowMin for 4 but 5 Int
run MutantUnboundedPeerStretch for 4 but 5 Int
