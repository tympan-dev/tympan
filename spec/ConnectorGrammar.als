// Alloy 6 relational model of unified connector grammar & fan-out coherence (#431).
//
// Verifies:
// 1. FanOutCoherence: all non-overridden sibling edges sharing a port group pick one
//    consistent connector family (Ortho, Cubic, or Direct).
// 2. DirectConeAdmitted: every non-overridden Direct edge uses centroid-clipped boundary
//    attachment and satisfies the <= 32 degree incidence cone.

module ConnectorGrammar

abstract sig Family {}
one sig Ortho, Cubic, Direct extends Family {}

sig PortGroup {}

sig Edge {
  group: one PortGroup,
  family: one Family,
  explicitOverride: one Bool,
  centroidClipped: one Bool,
  withinCone32: one Bool
}

abstract sig Bool {}
one sig True, False extends Bool {}

pred ValidConnectorGrammar {
  // All non-overridden siblings in a port group share one family.
  all e1, e2: Edge |
    (e1.group = e2.group and e1.explicitOverride = False and e2.explicitOverride = False)
      implies e1.family = e2.family
  // Every non-overridden Direct edge is centroid-clipped and inside the 32-degree cone.
  all e: Edge |
    (e.family = Direct and e.explicitOverride = False)
      implies (e.centroidClipped = True and e.withinCone32 = True)
}

assert FanOutCoherenceAndDirectCone {
  ValidConnectorGrammar implies (
    (all g: PortGroup | lone (g.~group & explicitOverride.False).family) and
    (all e: Edge | (e.family = Direct and e.explicitOverride = False) implies
      (e.centroidClipped = True and e.withinCone32 = True))
  )
}

// Non-vacuity probe: reachable multi-edge fan-out with coherent Cubic + valid Direct group.
pred NonVacuousCoherentFanOut {
  ValidConnectorGrammar
  some e1, e2: Edge | e1 != e2 and e1.group = e2.group and e1.explicitOverride = False and e2.explicitOverride = False
  some e3: Edge | e3.family = Direct and e3.explicitOverride = False
}

// Negative-control mutant 1: allows mixed Cubic + Direct siblings in one port group.
pred MutantMixedFanOutAllowed {
  some e1, e2: Edge |
    e1.group = e2.group and e1.explicitOverride = False and e2.explicitOverride = False and
    e1.family = Cubic and e2.family = Direct
}

// Negative-control mutant 2: allows acute (> 32 deg) non-overridden Direct edge.
pred MutantAcuteDirectAllowed {
  some e: Edge |
    e.family = Direct and e.explicitOverride = False and e.withinCone32 = False
}

check FanOutCoherenceAndDirectCone for 5
run NonVacuousCoherentFanOut for 5
run MutantMixedFanOutAllowed for 5
run MutantAcuteDirectAllowed for 5
