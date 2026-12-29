--------------------------- MODULE ArrangeSearch ---------------------------
(*
 * TLA+ behavioral specification of `tympan arrange` 2-stage search
 * (RFC 2026-12-27-arrange).
 *
 * Models:
 *   - Stage 1: bounded candidate scoring with `--keep` filtering and top-K
 *     deterministic finalist selection (Stage1Budget, Stage2Budget).
 *   - Stage 2: full kernel check of each finalist in arbitrary evaluation order,
 *     retaining the unique canonical minimum sound finalist.
 *   - Publish: writes back the winner ONLY if a sound finalist exists;
 *     never writes an unsound grid; preserves kept boxes under `--keep`.
 *
 * Parameterized by MutantMode:
 *   "none"         - sound implementation
 *   "WriteUnsound" - falls back to writing an unsound finalist when none pass
 *   "MoveKept"     - admits candidates that move kept boxes under keepMode
 *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    MutantMode

VARIABLES
    scenario,       \* 1..4: representative arrange problem profiles
    keepMode,       \* BOOLEAN: whether --keep pins already-placed boxes
    phase,          \* "stage1" | "stage2" | "done"
    scoredSet,      \* subset of CandIds scored so far in Stage 1
    finalists,      \* subset of CandIds admitted to Stage 2
    checkedSet,     \* subset of finalists checked so far in Stage 2
    bestSound,      \* 0 (NONE) or best sound finalist ID seen so far
    bestUnsound,    \* 0 (NONE) or best unsound finalist ID (for mutant fallback)
    written         \* 0 (NONE) or candidate ID written to disk

vars == <<scenario, keepMode, phase, scoredSet, finalists, checkedSet,
          bestSound, bestUnsound, written>>

CandIds == 1..4
Stage1Budget == 4
Stage2Budget == 3

\* Deterministic candidate attributes for each representative problem profile:
\*   Scenario 1: multiple sound candidates with a tie broken by candidate ID
\*   Scenario 2: Stage-1 best (1) is unsound; runner-up (2) is sound
\*   Scenario 3: zero sound finalists (must write nothing)
\*   Scenario 4: candidate 1 has best grid score but moves a kept box;
\*               candidate 2 & 3 preserve kept boxes and pass check.

KeepOk(s, c) ==
    IF s = 4 THEN c /= 1 ELSE TRUE

Sound(s, c) ==
    CASE s = 1 -> c \in {1, 2, 3}
      [] s = 2 -> c \in {2, 3}
      [] s = 3 -> FALSE
      [] s = 4 -> c \in {1, 2, 3}

\* Stage-1 cheap grid score (lower is better).
GridScore(s, c) ==
    CASE s = 1 -> IF c = 4 THEN 3 ELSE 1
      [] s = 2 -> c
      [] s = 3 -> c
      [] s = 4 -> c

\* Stage-2 full kernel + reading rank (lower is better).
CheckRank(s, c) ==
    CASE s = 1 -> IF c \in {1, 2} THEN 1 ELSE 2
      [] s = 2 -> IF c = 2 THEN 1 ELSE 2
      [] s = 3 -> c
      [] s = 4 -> IF c = 1 THEN 1 ELSE IF c = 2 THEN 2 ELSE 3

\* Deterministic total order on Stage-1 candidates: (GridScore, id).
Stage1Better(s, a, b) ==
    \/ GridScore(s, a) < GridScore(s, b)
    \/ (GridScore(s, a) = GridScore(s, b) /\ a < b)

\* Deterministic total order on Stage-2 candidates: (CheckRank, id).
Stage2Better(s, a, b) ==
    \/ CheckRank(s, a) < CheckRank(s, b)
    \/ (CheckRank(s, a) = CheckRank(s, b) /\ a < b)

\* Whether candidate c is eligible in Stage 1.
Eligible(s, km, c) ==
    IF km /\ MutantMode /= "MoveKept" THEN KeepOk(s, c) ELSE TRUE

\* Deterministic canonical top-K finalists from all eligible candidates.
EligibleSet(s, km) ==
    { c \in CandIds : Eligible(s, km, c) }

TopKFinalists(s, km) ==
    LET elig == EligibleSet(s, km)
    IN { c \in elig : Cardinality({ d \in elig : Stage1Better(s, d, c) }) < Stage2Budget }

\* Unique canonical deterministic winner among sound finalists (0 if none).
CanonicalWinner(s, fs) ==
    LET soundFs == { c \in fs : Sound(s, c) }
    IN IF soundFs = {} THEN 0
       ELSE CHOOSE c \in soundFs : \A d \in soundFs : (c = d \/ Stage2Better(s, c, d))

Init ==
    /\ scenario \in 1..4
    /\ keepMode \in BOOLEAN
    /\ phase = "stage1"
    /\ scoredSet = {}
    /\ finalists = {}
    /\ checkedSet = {}
    /\ bestSound = 0
    /\ bestUnsound = 0
    /\ written = 0

\* Stage 1: score any unscored candidate in arbitrary order.
ScoreCandidate ==
    /\ phase = "stage1"
    /\ \E c \in CandIds \ scoredSet :
        /\ scoredSet' = scoredSet \cup {c}
        /\ UNCHANGED <<scenario, keepMode, phase, finalists, checkedSet,
                       bestSound, bestUnsound, written>>

\* Stage 1 -> Stage 2: once Stage 1 budget is complete, freeze deterministic top-K finalists.
SelectFinalists ==
    /\ phase = "stage1"
    /\ scoredSet = CandIds
    /\ finalists' = TopKFinalists(scenario, keepMode)
    /\ phase' = "stage2"
    /\ UNCHANGED <<scenario, keepMode, scoredSet, checkedSet, bestSound, bestUnsound, written>>

\* Stage 2: run full kernel check on any unchecked finalist in arbitrary order.
CheckFinalist ==
    /\ phase = "stage2"
    /\ \E c \in finalists \ checkedSet :
        /\ checkedSet' = checkedSet \cup {c}
        /\ IF Sound(scenario, c) THEN
               /\ bestSound' = IF bestSound = 0 \/ Stage2Better(scenario, c, bestSound)
                               THEN c ELSE bestSound
               /\ UNCHANGED bestUnsound
           ELSE
               /\ bestUnsound' = IF bestUnsound = 0 \/ Stage2Better(scenario, c, bestUnsound)
                                 THEN c ELSE bestUnsound
               /\ UNCHANGED bestSound
        /\ UNCHANGED <<scenario, keepMode, phase, scoredSet, finalists, written>>

\* Stage 2 -> Done: write winner only if sound (unless MutantMode = "WriteUnsound").
FinishArrange ==
    /\ phase = "stage2"
    /\ checkedSet = finalists
    /\ written' = IF bestSound /= 0 THEN bestSound
                  ELSE IF MutantMode = "WriteUnsound" THEN bestUnsound
                  ELSE 0
    /\ phase' = "done"
    /\ UNCHANGED <<scenario, keepMode, scoredSet, finalists, checkedSet, bestSound, bestUnsound>>

StutterDone ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next ==
    \/ ScoreCandidate
    \/ SelectFinalists
    \/ CheckFinalist
    \/ FinishArrange
    \/ StutterDone

Spec ==
    Init /\ [][Next]_vars /\ WF_vars(Next)

\* ---- Safety Invariants ----

TypeOK ==
    /\ scenario \in 1..4
    /\ keepMode \in BOOLEAN
    /\ phase \in {"stage1", "stage2", "done"}
    /\ scoredSet \subseteq CandIds
    /\ finalists \subseteq CandIds
    /\ checkedSet \subseteq finalists
    /\ bestSound \in 0..4
    /\ bestUnsound \in 0..4
    /\ written \in 0..4

BudgetBounded ==
    /\ Cardinality(scoredSet) <= Stage1Budget
    /\ Cardinality(finalists) <= Stage2Budget
    /\ Cardinality(checkedSet) <= Stage2Budget

NeverWritesUnsound ==
    written /= 0 => Sound(scenario, written)

KeptBoxesPinned ==
    keepMode => (
        (\A c \in finalists : KeepOk(scenario, c)) /\
        (written /= 0 => KeepOk(scenario, written))
    )

DeterministicWinner ==
    phase = "done" => written = CanonicalWinner(scenario, finalists)

\* ---- Liveness Property ----

BoundedTermination ==
    <>(phase = "done")

\* ---- Reachability Probe ----

ProbeSoundWriteReached ==
    /\ phase = "done"
    /\ scenario = 4
    /\ keepMode = TRUE
    /\ written = 2
    /\ Sound(scenario, written)
    /\ KeepOk(scenario, written)

NotSoundWriteReached ==
    ~ProbeSoundWriteReached

=============================================================================
