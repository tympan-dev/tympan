------------------------------ MODULE FixLoop ------------------------------
(*
 * TLA+ behavioral specification of the `tympan fix` greedy fix-application loop
 * (RFC 2026-12-27-fix-command and crates/tympan-engine/src/apply.rs).
 *
 * Models:
 *   - Lexicographical score descent: (errors, blocking_warnings, warnings)
 *   - Cascade from geometry fix to newly unused [[allow]] (A001)
 *   - Index-shifting table removal on legend mismatches (A002: removing key[0]
 *     shifts key[1] -> key[0], requiring count-based progress check)
 *   - Strict refusal of [[allow]]-adding edits while allowing A001 removals
 *   - Atomic end-of-loop publish (temp file + rename; never mid-loop writes)
 *   - Finite budget caps (MaxKept, WorkLimit) guaranteeing termination
 *
 * Parameterized by MutantMode for calibrated negative-control verification:
 *   "none"           - sound implementation
 *   "AllowCreep"     - mistakenly keeps an [[allow]]-adding fix
 *   "StrandA001"     - mistakenly blocks A001 removal edits touching [[allow]]
 *   "KeyShiftReject" - naively checks key[0] absence instead of total A002 drop
 *   "InPlaceWrite"   - writes to disk on each kept fix instead of atomic publish
 *   "EqualScoreKept" - accepts a fix with equal score instead of strict descent
 *)
EXTENDS Naturals

CONSTANTS
    MaxKept,
    WorkLimit,
    MutantMode

VARIABLES
    phase,          \* "running" | "publishing" | "done"
    errors,         \* count of geometry/source errors (0..2)
    a001,           \* count of unused [[allow]] warnings (0..1)
    a002,           \* count of legend mismatch warnings with index-shifting keys (0..2)
    otherWarn,      \* count of other non-blocking warnings (0..1)
    allows,         \* current [[allow]] table count in working source (0..2)
    initAllows,     \* initial [[allow]] table count (constant per trace)
    kept,           \* number of kept fixes (0..MaxKept)
    work,           \* cumulative outer check work (0..WorkLimit)
    everOk,         \* TRUE once the figure has achieved ok (errors = 0)
    diskVer,        \* version published on disk (0 = initial file, k = after k kept fixes)
    lastLexOk,      \* TRUE iff the most recently kept fix strictly lowered lex score
    didCascade,     \* witness flag: geometry fix triggered an A001 cascade
    didIndexShift   \* witness flag: A002 index-shifting fix succeeded from a002 = 2

vars == <<phase, errors, a001, a002, otherWarn, allows, initAllows,
          kept, work, everOk, diskVer, lastLexOk, didCascade, didIndexShift>>

\* A figure is `ok` when it has zero errors (and here zero blocking warnings).
IsOk(e) == e = 0

\* Total unexcused warnings in the report.
TotalWarnings(w1, w2, wo) == w1 + w2 + wo

\* Strict lexicographical comparison of (errors, warnings) tuples.
LexLt(e1, w1, e2, w2) ==
    (e1 < e2) \/ (e1 = e2 /\ w1 < w2)

\* Whether any genuinely keepable fix can still be applied under the current MutantMode.
CanApplyGeom ==
    errors > 0
CanApplyA001 ==
    a001 > 0 /\ MutantMode /= "StrandA001"
CanApplyA002 ==
    a002 > 0 /\ (a002 = 1 \/ MutantMode /= "KeyShiftReject")
CanKeepMutantAllow ==
    otherWarn > 0 /\ MutantMode = "AllowCreep"
CanKeepMutantEqual ==
    otherWarn > 0 /\ MutantMode = "EqualScoreKept"

HasKeepableFix ==
    CanApplyGeom \/ CanApplyA001 \/ CanApplyA002 \/ CanKeepMutantAllow \/ CanKeepMutantEqual

Init ==
    /\ phase = "running"
    /\ errors \in 0..2
    /\ a001 \in 0..1
    /\ a002 \in 0..2
    /\ otherWarn \in 0..1
    /\ allows \in 0..1
    /\ (a001 = 1 => allows >= 1)
    /\ initAllows = allows
    /\ kept = 0
    /\ work = 0
    /\ everOk = IsOk(errors)
    /\ diskVer = 0
    /\ lastLexOk = TRUE
    /\ didCascade = FALSE
    /\ didIndexShift = FALSE

\* 1. Keep a geometry/source error fix. May cascade into a newly unused [[allow]] (A001).
ApplyGeomFix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ CanApplyGeom
    /\ \E cascade \in BOOLEAN :
        /\ (cascade => (allows > 0 /\ a001 = 0))
        /\ LET newE == errors - 1
               newA1 == IF cascade THEN 1 ELSE a001
               oldW == TotalWarnings(a001, a002, otherWarn)
               newW == TotalWarnings(newA1, a002, otherWarn)
           IN
           /\ errors' = newE
           /\ a001' = newA1
           /\ kept' = kept + 1
           /\ work' = work + 1
           /\ everOk' = (everOk \/ IsOk(newE))
           /\ lastLexOk' = LexLt(newE, newW, errors, oldW)
           /\ diskVer' = IF MutantMode = "InPlaceWrite" THEN kept + 1 ELSE diskVer
           /\ didCascade' = (didCascade \/ cascade)
           /\ UNCHANGED <<phase, a002, otherWarn, allows, initAllows, didIndexShift>>

\* 2. Keep an A001 fix that removes an unused [[allow]] table.
ApplyA001Fix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ CanApplyA001
    /\ LET newA1 == a001 - 1
           oldW == TotalWarnings(a001, a002, otherWarn)
           newW == TotalWarnings(newA1, a002, otherWarn)
       IN
       /\ a001' = newA1
       /\ allows' = IF allows > 0 THEN allows - 1 ELSE 0
       /\ kept' = kept + 1
       /\ work' = work + 1
       /\ lastLexOk' = LexLt(errors, newW, errors, oldW)
       /\ diskVer' = IF MutantMode = "InPlaceWrite" THEN kept + 1 ELSE diskVer
       /\ UNCHANGED <<phase, errors, a002, otherWarn, initAllows, everOk, didCascade, didIndexShift>>

\* 3. Keep an A002 legend fix; removing key[0] when a002 = 2 shifts key[1] -> key[0].
ApplyA002IndexShiftFix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ CanApplyA002
    /\ LET newA2 == a002 - 1
           oldW == TotalWarnings(a001, a002, otherWarn)
           newW == TotalWarnings(a001, newA2, otherWarn)
       IN
       /\ a002' = newA2
       /\ kept' = kept + 1
       /\ work' = work + 1
       /\ lastLexOk' = LexLt(errors, newW, errors, oldW)
       /\ diskVer' = IF MutantMode = "InPlaceWrite" THEN kept + 1 ELSE diskVer
       /\ didIndexShift' = (didIndexShift \/ (a002 = 2))
       /\ UNCHANGED <<phase, errors, a001, otherWarn, allows, initAllows, everOk, didCascade>>

\* 4. Candidate fix that would add a new [[allow]] table to silence otherWarn.
\*    Rejected by adds_allow unless MutantMode = "AllowCreep".
TryAllowAddingFix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ otherWarn > 0
    /\ IF MutantMode = "AllowCreep" THEN
           LET newWo == otherWarn - 1
               oldW == TotalWarnings(a001, a002, otherWarn)
               newW == TotalWarnings(a001, a002, newWo)
           IN
           /\ otherWarn' = newWo
           /\ allows' = allows + 1
           /\ kept' = kept + 1
           /\ work' = work + 1
           /\ lastLexOk' = LexLt(errors, newW, errors, oldW)
           /\ UNCHANGED <<phase, errors, a001, a002, initAllows, everOk, diskVer, didCascade, didIndexShift>>
       ELSE
           \* Checked and rejected: consumes 1 unit of work only.
           /\ work' = work + 1
           /\ UNCHANGED <<phase, errors, a001, a002, otherWarn, allows, initAllows,
                          kept, everOk, diskVer, lastLexOk, didCascade, didIndexShift>>

\* 5. Candidate fix with equal score (trades one warning for another).
\*    Rejected by strict lex check unless MutantMode = "EqualScoreKept".
TryEqualScoreFix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ otherWarn > 0
    /\ IF MutantMode = "EqualScoreKept" THEN
           LET oldW == TotalWarnings(a001, a002, otherWarn)
           IN
           /\ kept' = kept + 1
           /\ work' = work + 1
           /\ lastLexOk' = LexLt(errors, oldW, errors, oldW)
           /\ UNCHANGED <<phase, errors, a001, a002, otherWarn, allows, initAllows,
                          everOk, diskVer, didCascade, didIndexShift>>
       ELSE
           /\ work' = work + 1
           /\ UNCHANGED <<phase, errors, a001, a002, otherWarn, allows, initAllows,
                          kept, everOk, diskVer, lastLexOk, didCascade, didIndexShift>>

\* 6. Candidate fix that would break an already-ok figure (always rejected).
TryDegradingOkFix ==
    /\ phase = "running"
    /\ kept < MaxKept
    /\ work < WorkLimit
    /\ IsOk(errors)
    /\ otherWarn > 0
    /\ work' = work + 1
    /\ UNCHANGED <<phase, errors, a001, a002, otherWarn, allows, initAllows,
                   kept, everOk, diskVer, lastLexOk, didCascade, didIndexShift>>

\* 7. Loop terminates when no keepable fix remains or a budget cap is reached.
FinishLoop ==
    /\ phase = "running"
    /\ (~HasKeepableFix \/ kept = MaxKept \/ work >= WorkLimit)
    /\ phase' = IF kept > 0 THEN "publishing" ELSE "done"
    /\ UNCHANGED <<errors, a001, a002, otherWarn, allows, initAllows,
                   kept, work, everOk, diskVer, lastLexOk, didCascade, didIndexShift>>

\* 8. Atomic temp-file + rename publish of the final rewritten source.
AtomicCommit ==
    /\ phase = "publishing"
    /\ diskVer' = kept
    /\ phase' = "done"
    /\ UNCHANGED <<errors, a001, a002, otherWarn, allows, initAllows,
                   kept, work, everOk, lastLexOk, didCascade, didIndexShift>>

\* 9. Terminal stuttering so finite executions do not deadlock TLC.
StutterDone ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next ==
    \/ ApplyGeomFix
    \/ ApplyA001Fix
    \/ ApplyA002IndexShiftFix
    \/ TryAllowAddingFix
    \/ TryEqualScoreFix
    \/ TryDegradingOkFix
    \/ FinishLoop
    \/ AtomicCommit
    \/ StutterDone

Spec ==
    Init /\ [][Next]_vars /\ WF_vars(Next)

\* ---- Safety Invariants ----

TypeOK ==
    /\ phase \in {"running", "publishing", "done"}
    /\ errors \in 0..2
    /\ a001 \in 0..1
    /\ a002 \in 0..2
    /\ otherWarn \in 0..1
    /\ allows \in 0..2
    /\ initAllows \in 0..1
    /\ kept \in 0..MaxKept
    /\ work \in 0..WorkLimit
    /\ everOk \in BOOLEAN
    /\ diskVer \in 0..MaxKept
    /\ lastLexOk \in BOOLEAN
    /\ didCascade \in BOOLEAN
    /\ didIndexShift \in BOOLEAN

NeverAddsAllow ==
    allows <= initAllows

NeverDegradesOk ==
    everOk => IsOk(errors)

StrictLexDescent ==
    lastLexOk

NoStrandedA001 ==
    (phase = "done" /\ kept < MaxKept /\ work < WorkLimit) => a001 = 0

IndexShiftProgress ==
    (phase = "done" /\ kept < MaxKept /\ work < WorkLimit) => a002 = 0

AtomicPublish ==
    /\ (phase = "running" => diskVer = 0)
    /\ (phase = "publishing" => diskVer = 0)
    /\ (phase = "done" => diskVer = kept)

\* ---- Liveness Property ----

Terminates ==
    <>(phase = "done")

\* ---- Reachability Probe (checked as negated invariant in probe-MultiCascade.cfg) ----

ProbeMultiCascadeReached ==
    /\ phase = "done"
    /\ didCascade
    /\ didIndexShift
    /\ errors = 0
    /\ a001 = 0
    /\ a002 = 0
    /\ diskVer = kept
    /\ kept >= 4

NotMultiCascadeReached ==
    ~ProbeMultiCascadeReached

=============================================================================
