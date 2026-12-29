----------------------------- MODULE McpServer -----------------------------
(*
 * TLA+ behavioral specification of `tympan mcp` concurrent request handling,
 * cancellation, external editor races, atomic multi-frame publishing, and
 * clean shutdown draining.
 *
 * Models two concurrent requests (r1, r2) with:
 *   - Request kinds: "splice" (TOML writeback via fix/arrange) or "frames"
 *     (multi-frame render of 2 frames)
 *   - Concurrent client cancellation while a worker is in flight
 *   - External editor edits advancing diskRev concurrently
 *   - Compare-and-swap splice guard (diskRev = seenRev[r])
 *   - Atomic staged multi-frame publish (all frames share one generation or none)
 *   - Graceful shutdown that rejects new requests and drains in-flight workers
 *
 * Parameterized by MutantMode:
 *   "none"           - sound implementation
 *   "CancelWrites"   - worker ignores cancellation when committing to disk
 *   "StaleOverwrite" - splice worker skips diskRev = seenRev CAS check
 *   "PartialFrames"  - multi-frame render writes frame 1 directly before frame 2
 *)
EXTENDS Naturals

CONSTANTS
    MutantMode

VARIABLES
    serverPhase,    \* "open" | "draining" | "stopped"
    reqState,       \* [ReqIds -> {"idle", "running", "staged1", "done", "cancelled"}]
    reqKind,        \* [ReqIds -> {"none", "splice", "frames"}]
    seenRev,        \* [ReqIds -> 0..MaxRev]
    cancelledFlag,  \* [ReqIds -> BOOLEAN] (TRUE once client cancelled this request)
    wroteBy,        \* [ReqIds -> BOOLEAN] (TRUE if this request ever wrote to disk)
    diskRev,        \* current revision of the figure source on disk
    extEdits,       \* count of external edits so far (bounded for finite state space)
    nextGen,        \* next frame render generation ID
    frame1Gen,      \* generation ID of frame 1 currently on disk (0 = none)
    frame2Gen,      \* generation ID of frame 2 currently on disk (0 = none)
    spliceOk,       \* history invariant flag: every splice matched seenRev
    hadExternalEdit,\* witness flag: an external edit occurred
    hadCancel,      \* witness flag: a request was cancelled in flight
    hadFramePublish \* witness flag: a multi-frame render published atomically

vars == <<serverPhase, reqState, reqKind, seenRev, cancelledFlag, wroteBy,
          diskRev, extEdits, nextGen, frame1Gen, frame2Gen, spliceOk,
          hadExternalEdit, hadCancel, hadFramePublish>>

ReqIds == {1, 2}
MaxExtEdits == 2
MaxRev == 5
MaxGen == 3

Init ==
    /\ serverPhase = "open"
    /\ reqState = [r \in ReqIds |-> "idle"]
    /\ reqKind = [r \in ReqIds |-> "none"]
    /\ seenRev = [r \in ReqIds |-> 0]
    /\ cancelledFlag = [r \in ReqIds |-> FALSE]
    /\ wroteBy = [r \in ReqIds |-> FALSE]
    /\ diskRev = 0
    /\ extEdits = 0
    /\ nextGen = 1
    /\ frame1Gen = 0
    /\ frame2Gen = 0
    /\ spliceOk = TRUE
    /\ hadExternalEdit = FALSE
    /\ hadCancel = FALSE
    /\ hadFramePublish = FALSE

\* Accept a new request when the server is open and slot r is idle.
AcceptRequest(r) ==
    /\ serverPhase = "open"
    /\ reqState[r] = "idle"
    /\ \E k \in {"splice", "frames"} :
        /\ reqState' = [reqState EXCEPT ![r] = "running"]
        /\ reqKind' = [reqKind EXCEPT ![r] = k]
        /\ seenRev' = [seenRev EXCEPT ![r] = diskRev]
        /\ UNCHANGED <<serverPhase, cancelledFlag, wroteBy, diskRev, extEdits,
                       nextGen, frame1Gen, frame2Gen, spliceOk,
                       hadExternalEdit, hadCancel, hadFramePublish>>

\* Client cancels an in-flight request (sets cancelledFlag; worker may still be unwinding).
CancelRequest(r) ==
    /\ reqState[r] \in {"running", "staged1"}
    /\ ~cancelledFlag[r]
    /\ cancelledFlag' = [cancelledFlag EXCEPT ![r] = TRUE]
    /\ hadCancel' = TRUE
    /\ UNCHANGED <<serverPhase, reqState, reqKind, seenRev, wroteBy, diskRev,
                   extEdits, nextGen, frame1Gen, frame2Gen, spliceOk,
                   hadExternalEdit, hadFramePublish>>

\* External editor modifies the figure on disk concurrently.
ExternalEdit ==
    /\ serverPhase /= "stopped"
    /\ extEdits < MaxExtEdits
    /\ diskRev < MaxRev
    /\ diskRev' = diskRev + 1
    /\ extEdits' = extEdits + 1
    /\ hadExternalEdit' = TRUE
    /\ UNCHANGED <<serverPhase, reqState, reqKind, seenRev, cancelledFlag, wroteBy,
                   nextGen, frame1Gen, frame2Gen, spliceOk, hadCancel, hadFramePublish>>

\* Worker finishes a splice request: checks cancellation and CAS(diskRev = seenRev[r]).
FinishSplice(r) ==
    /\ reqState[r] = "running"
    /\ reqKind[r] = "splice"
    /\ IF cancelledFlag[r] /\ MutantMode /= "CancelWrites" THEN
           \* Honour cancellation: abort without writing.
           /\ reqState' = [reqState EXCEPT ![r] = "cancelled"]
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, wroteBy,
                          diskRev, extEdits, nextGen, frame1Gen, frame2Gen,
                          spliceOk, hadExternalEdit, hadCancel, hadFramePublish>>
       ELSE IF diskRev /= seenRev[r] /\ MutantMode /= "StaleOverwrite" THEN
           \* External edit raced us: abort with conflict without overwriting.
           /\ reqState' = [reqState EXCEPT ![r] = "done"]
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, wroteBy,
                          diskRev, extEdits, nextGen, frame1Gen, frame2Gen,
                          spliceOk, hadExternalEdit, hadCancel, hadFramePublish>>
       ELSE
           \* Commit splice to disk (incrementing diskRev if within bound).
           /\ diskRev < MaxRev
           /\ reqState' = [reqState EXCEPT ![r] = "done"]
           /\ wroteBy' = [wroteBy EXCEPT ![r] = TRUE]
           /\ diskRev' = diskRev + 1
           /\ spliceOk' = (spliceOk /\ (diskRev = seenRev[r]))
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, extEdits,
                          nextGen, frame1Gen, frame2Gen,
                          hadExternalEdit, hadCancel, hadFramePublish>>

\* Multi-frame worker step 1: render frame 1 into staging (or directly to disk in PartialFrames).
RenderFrame1(r) ==
    /\ reqState[r] = "running"
    /\ reqKind[r] = "frames"
    /\ nextGen <= MaxGen
    /\ IF cancelledFlag[r] /\ MutantMode /= "CancelWrites" THEN
           /\ reqState' = [reqState EXCEPT ![r] = "cancelled"]
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, wroteBy,
                          diskRev, extEdits, nextGen, frame1Gen, frame2Gen,
                          spliceOk, hadExternalEdit, hadCancel, hadFramePublish>>
       ELSE
           /\ reqState' = [reqState EXCEPT ![r] = "staged1"]
           /\ IF MutantMode = "PartialFrames" THEN
                  /\ frame1Gen' = nextGen
                  /\ wroteBy' = [wroteBy EXCEPT ![r] = TRUE]
              ELSE
                  UNCHANGED <<frame1Gen, wroteBy>>
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, diskRev,
                          extEdits, nextGen, frame2Gen, spliceOk,
                          hadExternalEdit, hadCancel, hadFramePublish>>

\* Multi-frame worker step 2: atomically publish both frames (unless cancelled).
PublishAllFrames(r) ==
    /\ reqState[r] = "staged1"
    /\ reqKind[r] = "frames"
    /\ IF cancelledFlag[r] /\ MutantMode /= "CancelWrites" THEN
           /\ reqState' = [reqState EXCEPT ![r] = "cancelled"]
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, wroteBy,
                          diskRev, extEdits, nextGen, frame1Gen, frame2Gen,
                          spliceOk, hadExternalEdit, hadCancel, hadFramePublish>>
       ELSE
           /\ nextGen <= MaxGen
           /\ reqState' = [reqState EXCEPT ![r] = "done"]
           /\ wroteBy' = [wroteBy EXCEPT ![r] = TRUE]
           /\ frame1Gen' = nextGen
           /\ frame2Gen' = nextGen
           /\ nextGen' = nextGen + 1
           /\ hadFramePublish' = TRUE
           /\ UNCHANGED <<serverPhase, reqKind, seenRev, cancelledFlag, diskRev,
                          extEdits, spliceOk, hadExternalEdit, hadCancel>>

\* Graceful shutdown begins: stop accepting new requests.
BeginShutdown ==
    /\ serverPhase = "open"
    /\ serverPhase' = "draining"
    /\ UNCHANGED <<reqState, reqKind, seenRev, cancelledFlag, wroteBy, diskRev,
                   extEdits, nextGen, frame1Gen, frame2Gen, spliceOk,
                   hadExternalEdit, hadCancel, hadFramePublish>>

\* Once every in-flight worker has drained, transition to stopped.
CompleteShutdown ==
    /\ serverPhase = "draining"
    /\ \A r \in ReqIds : reqState[r] \in {"idle", "done", "cancelled"}
    /\ serverPhase' = "stopped"
    /\ UNCHANGED <<reqState, reqKind, seenRev, cancelledFlag, wroteBy, diskRev,
                   extEdits, nextGen, frame1Gen, frame2Gen, spliceOk,
                   hadExternalEdit, hadCancel, hadFramePublish>>

StutterStopped ==
    /\ serverPhase = "stopped"
    /\ UNCHANGED vars

WorkerStep(r) ==
    \/ FinishSplice(r)
    \/ RenderFrame1(r)
    \/ PublishAllFrames(r)

Next ==
    \/ \E r \in ReqIds : AcceptRequest(r) \/ CancelRequest(r) \/ WorkerStep(r)
    \/ ExternalEdit
    \/ BeginShutdown
    \/ CompleteShutdown
    \/ StutterStopped

Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ \A r \in ReqIds : WF_vars(WorkerStep(r))
    /\ WF_vars(CompleteShutdown)

\* ---- Safety Invariants ----

TypeOK ==
    /\ serverPhase \in {"open", "draining", "stopped"}
    /\ reqState \in [ReqIds -> {"idle", "running", "staged1", "done", "cancelled"}]
    /\ reqKind \in [ReqIds -> {"none", "splice", "frames"}]
    /\ seenRev \in [ReqIds -> 0..MaxRev]
    /\ cancelledFlag \in [ReqIds -> BOOLEAN]
    /\ wroteBy \in [ReqIds -> BOOLEAN]
    /\ diskRev \in 0..MaxRev
    /\ extEdits \in 0..MaxExtEdits
    /\ nextGen \in 1..(MaxGen + 1)
    /\ frame1Gen \in 0..MaxGen
    /\ frame2Gen \in 0..MaxGen
    /\ spliceOk \in BOOLEAN
    /\ hadExternalEdit \in BOOLEAN
    /\ hadCancel \in BOOLEAN
    /\ hadFramePublish \in BOOLEAN

CancelledWritesNothing ==
    \A r \in ReqIds : cancelledFlag[r] => ~wroteBy[r]

SpliceOnSeen ==
    spliceOk

AllOrNoFrames ==
    frame1Gen = frame2Gen

StoppedIsQuiescent ==
    serverPhase = "stopped" =>
        \A r \in ReqIds : reqState[r] \in {"idle", "done", "cancelled"}

\* ---- Liveness Property ----

CleanDrain ==
    (serverPhase = "draining") ~>
        (serverPhase = "stopped" /\ \A r \in ReqIds : reqState[r] \in {"idle", "done", "cancelled"})

\* ---- Reachability Probe ----

ProbeConcurrentDrainReached ==
    /\ serverPhase = "stopped"
    /\ hadExternalEdit
    /\ hadCancel
    /\ hadFramePublish
    /\ frame1Gen = frame2Gen
    /\ frame1Gen > 0

NotConcurrentDrainReached ==
    ~ProbeConcurrentDrainReached

=============================================================================
