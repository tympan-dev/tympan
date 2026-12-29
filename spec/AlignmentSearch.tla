--------------------------- MODULE AlignmentSearch ---------------------------
EXTENDS Naturals

CONSTANTS
  MaxSolves,
  SkipBudgetGuard,
  AcceptWorseIncumbent

VARIABLES
  solves,           \* Number of VPSC solves executed (0..MaxSolves+2)
  bestBends,        \* Current incumbent bent spines count
  bestL1,           \* Current incumbent L1 displacement
  incumbentFeas,    \* Whether current incumbent satisfies all hard separation constraints
  lastImproved,     \* Whether the most recent incumbent change strictly improved (bends, L1)
  phase             \* "Searching" | "Done"

vars == <<solves, bestBends, bestL1, incumbentFeas, lastImproved, phase>>

TypeOK ==
  /\ solves \in 0..(MaxSolves + 2)
  /\ bestBends \in 0..3
  /\ bestL1 \in 0..3
  /\ incumbentFeas \in BOOLEAN
  /\ lastImproved \in BOOLEAN
  /\ phase \in {"Searching", "Done"}

Init ==
  /\ solves = 0
  /\ bestBends \in 1..3
  /\ bestL1 \in 1..3
  /\ incumbentFeas = TRUE
  /\ lastImproved = TRUE
  /\ phase = "Searching"

LexBetter(b1, l1, b0, l0) ==
  (b1 < b0) \/ (b1 = b0 /\ l1 < l0)

\* Evaluate one Brandes-Kopf / branch-and-bound VPSC candidate.
SolveStep ==
  /\ phase = "Searching"
  /\ (SkipBudgetGuard \/ solves < MaxSolves)
  /\ solves < MaxSolves + 2
  /\ \E candB \in 0..3, candL \in 0..3, feas \in BOOLEAN :
       /\ solves' = solves + 1
       /\ IF feas /\ (AcceptWorseIncumbent \/ LexBetter(candB, candL, bestBends, bestL1))
          THEN /\ bestBends' = candB
               /\ bestL1' = candL
               /\ incumbentFeas' = feas
               /\ lastImproved' = ((candB = bestBends /\ candL = bestL1) \/ LexBetter(candB, candL, bestBends, bestL1))
               /\ phase' = IF (candB = 0 /\ candL = 0) THEN "Done" ELSE "Searching"
          ELSE /\ UNCHANGED <<bestBends, bestL1, incumbentFeas, lastImproved>>
               /\ phase' = IF (~SkipBudgetGuard /\ solves + 1 = MaxSolves) THEN "Done" ELSE "Searching"

FinishSearch ==
  /\ phase = "Searching"
  /\ (bestBends = 0 \/ (~SkipBudgetGuard /\ solves = MaxSolves))
  /\ phase' = "Done"
  /\ UNCHANGED <<solves, bestBends, bestL1, incumbentFeas, lastImproved>>

Done ==
  /\ phase = "Done"
  /\ UNCHANGED vars

Next ==
  \/ SolveStep
  \/ FinishSearch
  \/ Done

Spec == Init /\ [][Next]_vars /\ WF_vars(SolveStep \/ FinishSearch)

BudgetBounded ==
  solves <= MaxSolves

FeasibilityPreserved ==
  incumbentFeas = TRUE

\* Strict lexicographic descent on every incumbent update.
IncumbentMonotone ==
  lastImproved = TRUE

NotZeroBendReached ==
  ~(phase = "Done" /\ bestBends = 0 /\ solves >= 1)

Termination ==
  <>(phase = "Done")

=============================================================================
