import Aeneas

/-!
# Step machines: reachability, invariants, worlds, discharge

A protocol written as a pure step function `step : S → E → S × C` (state,
event, command) is proved once here, generically:

* `Reachable` and `inv_of_step`: an invariant that holds initially and is
  kept by every step holds in every reachable state.
* `run` / `inv_run`: the same along a finite trace of events, with the
  commands it emits.
* `RMachine`, `RReachable`, `rinv_of_step`: the same for a step function as
  Aeneas extracts it, returning `Result (S × C)`; the per-step obligation is
  a Hoare triple over the extracted function.
* `World` and `SysReachable` (`RSysReachable` for an extracted step): the
  machine run against a world that interprets its commands, delivers its
  events, and may take adversary steps (a crash, a delay) at any time;
  `sys_inv_of_step` is the induction for the pair, `rsys_inv_of_step` the
  same for an extracted step that may fail (`rsys_inv_of_spec` with the
  step premise as a triple), and `rsys_of_model` transfers
  results from a total pure model.
* `rrun` and its lemmas; quiet runs (`World.quiet`, `QuietStep`,
  `QuietSteps`, `QuietReachable`), with `rsys_quiet_bounded`,
  `rsys_quiet_converges` and `rsys_quiet_can_finish` under a measure
  (#117).
* `Crash`, `SysCrashReachable` and `RSysCrashReachable`: the same with
  crashes that restart the machine from what survived (#122); the
  `*_crash_inv_of_*` inductions add one premise for the restart, and
  transfers carry crash-free results over.
* `Discharged` and `discharged_of_inv`: in every reachable terminal
  configuration, nothing the machine acquired is still held.

A project states its invariant and proves one lemma per step; everything
else is these theorems. This file is shipped identically in the proofs
template (`Proofs/TautenMachine.lean`).
-/

namespace Tauten.Machine

open Aeneas Aeneas.Std Result

/-- A pure step machine. -/
structure Machine (S E C : Type) where
  step : S → E → S × C

variable {S E C W : Type}

/-- The states reachable from an initial state by any sequence of events. -/
inductive Reachable (m : Machine S E C) (init : S → Prop) : S → Prop
  | init (s : S) : init s → Reachable m init s
  | step (s : S) (e : E) : Reachable m init s → Reachable m init (m.step s e).1

/-- An invariant that holds initially and is kept by every step holds in
every reachable state. -/
theorem inv_of_step (m : Machine S E C) (init : S → Prop) (Inv : S → Prop)
    (h0 : ∀ s, init s → Inv s) (hstep : ∀ s e, Inv s → Inv (m.step s e).1) :
    ∀ s, Reachable m init s → Inv s := by
  intro s h
  induction h with
  | init s hs => exact h0 s hs
  | step s e _ ih => exact hstep s e ih

/-- Run a trace of events; the final state and the commands, in order. -/
def run (m : Machine S E C) : S → List E → S × List C
  | s, [] => (s, [])
  | s, e :: es =>
    let (s', c) := m.step s e
    let (s'', cs) := run m s' es
    (s'', c :: cs)

theorem run_nil (m : Machine S E C) (s : S) : run m s [] = (s, []) := rfl

theorem run_cons (m : Machine S E C) (s : S) (e : E) (es : List E) :
    run m s (e :: es) = ((run m (m.step s e).1 es).1, (m.step s e).2 :: (run m (m.step s e).1 es).2) := rfl

/-- One command per event. -/
theorem run_length (m : Machine S E C) (s : S) (es : List E) :
    (run m s es).2.length = es.length := by
  induction es generalizing s with
  | nil => rfl
  | cons e es ih => simp [run_cons, ih]

/-- Running a trace from a reachable state ends in a reachable state. -/
theorem run_reachable (m : Machine S E C) (init : S → Prop) (s : S) (es : List E)
    (h : Reachable m init s) : Reachable m init (run m s es).1 := by
  induction es generalizing s with
  | nil => exact h
  | cons e es ih => rw [run_cons]; exact ih _ (Reachable.step s e h)

/-- An inductive invariant holds after any trace. -/
theorem inv_run (m : Machine S E C) (Inv : S → Prop)
    (hstep : ∀ s e, Inv s → Inv (m.step s e).1) (s : S) (es : List E) (h : Inv s) :
    Inv (run m s es).1 := by
  induction es generalizing s with
  | nil => exact h
  | cons e es ih => rw [run_cons]; exact ih _ (hstep s e h)

/-! ## The extracted form: a step that returns a `Result` -/

/-- A step function as Aeneas extracts it. -/
structure RMachine (S E C : Type) where
  step : S → E → Result (S × C)

/-- The states reachable through successful steps. -/
inductive RReachable (m : RMachine S E C) (init : S → Prop) : S → Prop
  | init (s : S) : init s → RReachable m init s
  | step (s : S) (e : E) (s' : S) (c : C) :
      RReachable m init s → m.step s e = ok (s', c) → RReachable m init s'

/-- The induction for extracted steps: the per-step obligation is a Hoare
triple over the extracted function. -/
theorem rinv_of_step (m : RMachine S E C) (init : S → Prop) (Inv : S → Prop)
    (h0 : ∀ s, init s → Inv s) (hstep : ∀ s e, Inv s → m.step s e ⦃ r => Inv r.1 ⦄) :
    ∀ s, RReachable m init s → Inv s := by
  intro s h
  induction h with
  | init s hs => exact h0 s hs
  | step s e s' c _ hok ih =>
    have := hstep s e ih
    rw [hok] at this
    simpa [WP.spec_ok] using this

/-- An extracted step that never fails and agrees with a pure model gives
the pure model's reachable states. -/
theorem rreachable_of_model (m : RMachine S E C) (p : Machine S E C)
    (hmodel : ∀ s e, m.step s e = ok (p.step s e)) (init : S → Prop) :
    ∀ s, RReachable m init s → Reachable p init s := by
  intro s h
  induction h with
  | init s hs => exact Reachable.init s hs
  | step s e s' c _ hok ih =>
    rw [hmodel] at hok
    have heq : p.step s e = (s', c) := by simpa using hok
    have := Reachable.step s e ih
    rwa [heq] at this

/-! ## A machine against a world -/

/-- The world a machine runs in: it delivers events, interprets commands,
and may take adversary steps (a crash, a lost message) at any time. -/
structure World (E C W : Type) where
  deliver : W → E → Prop
  interpret : W → C → W → Prop
  adversary : W → W → Prop

/-- Reachable (machine state, world) configurations: the machine takes a
delivered event and the world interprets the command, or the world moves
on its own. -/
inductive SysReachable (m : Machine S E C) (w : World E C W) (init : S × W → Prop) :
    S × W → Prop
  | init (x : S × W) : init x → SysReachable m w init x
  | step (s : S) (v v' : W) (e : E) :
      SysReachable m w init (s, v) → w.deliver v e →
      w.interpret v (m.step s e).2 v' → SysReachable m w init ((m.step s e).1, v')
  | adversary (s : S) (v v' : W) :
      SysReachable m w init (s, v) → w.adversary v v' → SysReachable m w init (s, v')

/-- The induction for a machine and its world: the invariant must hold
initially, survive every delivered step with its command's effect, and
survive every adversary step. -/
theorem sys_inv_of_step (m : Machine S E C) (w : World E C W) (init : S × W → Prop)
    (Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s v v' e, Inv (s, v) → w.deliver v e →
      w.interpret v (m.step s e).2 v' → Inv ((m.step s e).1, v'))
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v')) :
    ∀ x, SysReachable m w init x → Inv x := by
  intro x h
  induction h with
  | init x hx => exact h0 x hx
  | step s v v' e _ hd hi ih => exact hstep s v v' e ih hd hi
  | adversary s v v' _ ha ih => exact hadv s v v' ih ha

/-- Reachable configurations of an extracted step against a world: a
step counts only when the extracted function succeeds. -/
inductive RSysReachable (m : RMachine S E C) (w : World E C W) (init : S × W → Prop) :
    S × W → Prop
  | init (x : S × W) : init x → RSysReachable m w init x
  | step (s s' : S) (c : C) (v v' : W) (e : E) :
      RSysReachable m w init (s, v) → w.deliver v e → m.step s e = ok (s', c) →
      w.interpret v c v' → RSysReachable m w init (s', v')
  | adversary (s : S) (v v' : W) :
      RSysReachable m w init (s, v) → w.adversary v v' → RSysReachable m w init (s, v')

/-- The induction for an extracted step and its world: the invariant must
hold initially, survive every delivered step that the extracted function
completes (`ok`) with its command's effect, and survive every adversary
step. A failing step is not a transition, so no total model is needed;
effects a host performs before failing belong in the world. -/
theorem rsys_inv_of_step (m : RMachine S E C) (w : World E C W)
    (init Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s s' c v v' e, Inv (s, v) → w.deliver v e →
      m.step s e = ok (s', c) → w.interpret v c v' → Inv (s', v'))
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v')) :
    ∀ x, RSysReachable m w init x → Inv x := by
  intro x h
  induction h with
  | init x hx => exact h0 x hx
  | step s s' c v v' e _ hd hok hi ih => exact hstep s s' c v v' e ih hd hok hi
  | adversary s v v' _ ha ih => exact hadv s v v' ih ha

/-- `rsys_inv_of_step` with the step premise as a Hoare triple over the
extracted function, the form per-step proofs usually take (#121): from an
invariant state and a delivered event, the step succeeds and, followed by
any interpretation of its command, keeps the invariant. A triple also says
the step does not fail, so this suits a step that succeeds on every
delivered event; for one that may refuse a delivered event, use
`rsys_inv_of_step`. -/
theorem rsys_inv_of_spec (m : RMachine S E C) (w : World E C W)
    (init Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s v e, Inv (s, v) → w.deliver v e →
      m.step s e ⦃ r => ∀ v', w.interpret v r.2 v' → Inv (r.1, v') ⦄)
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v')) :
    ∀ x, RSysReachable m w init x → Inv x := by
  refine rsys_inv_of_step m w init Inv h0 ?_ hadv
  intro s s' c v v' e hinv hd hok hi
  have := hstep s v e hinv hd
  rw [hok] at this
  simp only [WP.spec_ok] at this
  exact this v' hi

/-- An extracted step that never fails and agrees with a pure model
reaches only the pure model's configurations, so everything proved about
the model holds for the extracted code. -/
theorem rsys_of_model (m : RMachine S E C) (p : Machine S E C)
    (hmodel : ∀ s e, m.step s e = ok (p.step s e)) (w : World E C W) (init : S × W → Prop) :
    ∀ x, RSysReachable m w init x → SysReachable p w init x := by
  intro x h
  induction h with
  | init x hx => exact SysReachable.init x hx
  | step s s' c v v' e _ hd hok hi ih =>
    rw [hmodel] at hok
    have heq : p.step s e = (s', c) := by simpa using hok
    have := SysReachable.step s v v' e ih hd (by rw [heq]; exact hi)
    rwa [heq] at this
  | adversary s v v' _ ha ih => exact SysReachable.adversary s v v' ih ha

/-! ## Runs of an extracted machine, and quiet runs (#117)

`rrun` runs a trace through an extracted step. A quiet run is a run
against the same world with no adversary step: `QuietReachable` is
`RSysReachable` against `w.quiet`, so every invariant principle above
applies to it unchanged. Under a measure, `rsys_quiet_bounded` bounds the
length of every quiet run and `rsys_quiet_converges` says where one stops;
`rsys_quiet_can_finish` is the weaker form that some quiet run finishes.
None of them says anything about a run in which the adversary moves, about
fairness or eventual delivery, or about a host. -/

/-- Run a trace of events through an extracted step: the final state and
the commands, in order; fails where the step fails. -/
def rrun (m : RMachine S E C) : S → List E → Result (S × List C)
  | s, [] => ok (s, [])
  | s, e :: es =>
    Aeneas.Std.bind (m.step s e) fun r =>
      Aeneas.Std.bind (rrun m r.1 es) fun t => ok (t.1, r.2 :: t.2)

theorem rrun_nil (m : RMachine S E C) (s : S) : rrun m s [] = ok (s, []) := rfl

theorem rrun_cons (m : RMachine S E C) (s : S) (e : E) (es : List E) :
    rrun m s (e :: es) =
      Aeneas.Std.bind (m.step s e) fun r =>
        Aeneas.Std.bind (rrun m r.1 es) fun t => ok (t.1, r.2 :: t.2) := rfl

/-- A run of a nonempty trace succeeds exactly when its first step does and
the rest runs from there. -/
theorem rrun_cons_ok (m : RMachine S E C) (s : S) (e : E) (es : List E) (s'' : S)
    (cs : List C) :
    rrun m s (e :: es) = ok (s'', cs) ↔
      ∃ s' c cs', m.step s e = ok (s', c) ∧ rrun m s' es = ok (s'', cs') ∧ cs = c :: cs' := by
  rw [rrun_cons]
  cases h : m.step s e with
  | ret r =>
    rw [bind_ok]
    cases h2 : rrun m r.1 es with
    | ret t =>
      rw [bind_ok]
      constructor
      · intro heq
        obtain ⟨rfl, rfl⟩ := Prod.mk.inj (Result.ok_injective heq)
        exact ⟨r.1, r.2, t.2, rfl, h2, rfl⟩
      · rintro ⟨s', c, cs', hok, hrest, rfl⟩
        obtain rfl := Result.ok_injective hok
        obtain rfl := Result.ok_injective (h2.symm.trans hrest)
        rfl
    | vis i k =>
      rw [bind_vis]
      constructor
      · intro hc; exact absurd hc vis_not_ok
      · rintro ⟨s', c, cs', hok, hrest, -⟩
        obtain rfl := Result.ok_injective hok
        exact absurd (h2.symm.trans hrest) vis_not_ok
    | div =>
      rw [bind_div]
      constructor
      · intro hc; exact absurd hc div_not_ok
      · rintro ⟨s', c, cs', hok, hrest, -⟩
        obtain rfl := Result.ok_injective hok
        exact absurd (h2.symm.trans hrest) div_not_ok
  | vis i k =>
    rw [bind_vis]
    constructor
    · intro hc; exact absurd hc vis_not_ok
    · rintro ⟨_, _, _, hok, -, -⟩; exact absurd hok vis_not_ok
  | div =>
    rw [bind_div]
    constructor
    · intro hc; exact absurd hc div_not_ok
    · rintro ⟨_, _, _, hok, -, -⟩; exact absurd hok div_not_ok

theorem rrun_length (m : RMachine S E C) (s : S) (es : List E) (s' : S) (cs : List C) :
    rrun m s es = ok (s', cs) → cs.length = es.length := by
  induction es generalizing s cs with
  | nil => intro h; simp only [rrun_nil, ok.injEq, Prod.mk.injEq] at h; rw [← h.2]; rfl
  | cons e es ih =>
    intro h
    obtain ⟨s1, c, cs', _, hrest, rfl⟩ := (rrun_cons_ok m s e es s' cs).1 h
    simp [ih s1 cs' hrest]

theorem rrun_reachable (m : RMachine S E C) (init : S → Prop) (s : S) (es : List E)
    (s' : S) (cs : List C) :
    RReachable m init s → rrun m s es = ok (s', cs) → RReachable m init s' := by
  induction es generalizing s cs with
  | nil => intro h hr; simp only [rrun_nil, ok.injEq, Prod.mk.injEq] at hr; rw [← hr.1]; exact h
  | cons e es ih =>
    intro h hr
    obtain ⟨s1, c, cs', hok, hrest, _⟩ := (rrun_cons_ok m s e es s' cs).1 hr
    exact ih s1 cs' (RReachable.step s e s1 c h hok) hrest

theorem rinv_run (m : RMachine S E C) (Inv : S → Prop)
    (hstep : ∀ s e s' c, Inv s → m.step s e = ok (s', c) → Inv s')
    (s : S) (es : List E) (s' : S) (cs : List C) :
    Inv s → rrun m s es = ok (s', cs) → Inv s' := by
  induction es generalizing s cs with
  | nil => intro h hr; simp only [rrun_nil, ok.injEq, Prod.mk.injEq] at hr; rw [← hr.1]; exact h
  | cons e es ih =>
    intro h hr
    obtain ⟨s1, c, cs', hok, hrest, _⟩ := (rrun_cons_ok m s e es s' cs).1 hr
    exact ih s1 cs' (hstep s e s1 c h hok) hrest

/-- A step that never fails and agrees with a total model runs as the model
does. -/
theorem rrun_of_model (m : RMachine S E C) (p : Machine S E C)
    (hmodel : ∀ s e, m.step s e = ok (p.step s e)) (s : S) (es : List E) :
    rrun m s es = ok (run p s es) := by
  induction es generalizing s with
  | nil => rfl
  | cons e es ih =>
    rw [rrun_cons, hmodel, bind_ok, ih, bind_ok]
    rfl

/-- The same world with no adversary step. -/
def World.quiet (w : World E C W) : World E C W :=
  { w with adversary := fun _ _ => False }

/-- One delivered, successful step with its command interpreted. -/
def QuietStep (m : RMachine S E C) (w : World E C W) (x y : S × W) : Prop :=
  ∃ e c, w.deliver x.2 e ∧ m.step x.1 e = ok (y.1, c) ∧ w.interpret x.2 c y.2

/-- `y` is reached from `x` by exactly `n` quiet steps. -/
inductive QuietSteps (m : RMachine S E C) (w : World E C W) :
    Nat → S × W → S × W → Prop
  | refl (x : S × W) : QuietSteps m w 0 x x
  | step (n : Nat) (x y z : S × W) :
      QuietSteps m w n x y → QuietStep m w y z → QuietSteps m w (n + 1) x z

/-- Reached from `x` without the adversary. Not a new relation: every
invariant principle for `RSysReachable` applies to it. -/
def QuietReachable (m : RMachine S E C) (w : World E C W) (x y : S × W) : Prop :=
  RSysReachable m w.quiet (· = x) y

/-- A quiet step before a quiet run is a longer quiet run. -/
theorem quiet_steps_cons (m : RMachine S E C) (w : World E C W) (x y z : S × W) (n : Nat)
    (h : QuietStep m w x y) (hs : QuietSteps m w n y z) : QuietSteps m w (n + 1) x z := by
  induction hs with
  | refl y => exact QuietSteps.step 0 x x y (QuietSteps.refl x) h
  | step n y y' z _ hz ih => exact QuietSteps.step (n + 1) x y' z (ih h) hz

theorem quiet_reachable_iff (m : RMachine S E C) (w : World E C W) (x y : S × W) :
    QuietReachable m w x y ↔ ∃ n, QuietSteps m w n x y := by
  constructor
  · intro h
    induction h with
    | init y hy => subst hy; exact ⟨0, QuietSteps.refl _⟩
    | step s s' c v v' e _ hd hok hi ih =>
      obtain ⟨n, hn⟩ := ih
      exact ⟨n + 1, QuietSteps.step n x (s, v) (s', v') hn ⟨e, c, hd, hok, hi⟩⟩
    | adversary _ _ _ _ ha _ => exact ha.elim
  · rintro ⟨n, hn⟩
    induction hn with
    | refl x => exact RSysReachable.init x rfl
    | step n x y z _ hz ih =>
      obtain ⟨e, c, hd, hok, hi⟩ := hz
      exact RSysReachable.step y.1 z.1 c y.2 z.2 e ih hd hok hi

/-- Every quiet step keeps `Inv` and lowers `μ`: no quiet run from `x` is
longer than `μ x`, whichever events the world delivers. Says nothing about
a run in which the adversary moves. -/
theorem rsys_quiet_bounded (m : RMachine S E C) (w : World E C W)
    (Inv : S × W → Prop) (μ : S × W → Nat)
    (hkeep : ∀ x y, Inv x → QuietStep m w x y → Inv y)
    (hdec : ∀ x y, Inv x → QuietStep m w x y → μ y < μ x) :
    ∀ x, Inv x → ∀ n y, QuietSteps m w n x y → n ≤ μ x := by
  intro x hx n y hs
  have key : n + μ y ≤ μ x ∧ Inv y := by
    induction hs with
    | refl => exact ⟨by omega, hx⟩
    | step n x y z _ hz ih =>
      obtain ⟨hle, hy⟩ := ih hx
      have := hdec y z hy hz
      exact ⟨by omega, hkeep y z hy hz⟩
  omega

/-- If, in addition to keeping `Inv`, a state that is not terminal can
always take a quiet step, then wherever a quiet run stops the machine is
terminal and `Post` holds. A step that fails is no transition, so a state
whose only delivered events fail is stuck: `hlive` rules that out. Nothing
about fairness, eventual delivery or a host follows. -/
theorem rsys_quiet_converges (m : RMachine S E C) (w : World E C W)
    (Inv Post : S × W → Prop) (terminal : S → Prop)
    (hkeep : ∀ x y, Inv x → QuietStep m w x y → Inv y)
    (hlive : ∀ x, Inv x → ¬ terminal x.1 → ∃ y, QuietStep m w x y)
    (hpost : ∀ x, Inv x → terminal x.1 → Post x) :
    ∀ x, Inv x → ∀ y, QuietReachable m w x y → (¬ ∃ z, QuietStep m w y z) →
      terminal y.1 ∧ Post y := by
  intro x hx y hr hstuck
  obtain ⟨n, hs⟩ := (quiet_reachable_iff m w x y).1 hr
  have hy : Inv y := by
    clear hr hstuck
    induction hs with
    | refl => exact hx
    | step n x y z _ hz ih => exact hkeep y z (ih hx) hz
  by_cases ht : terminal y.1
  · exact ⟨ht, hpost y hy ht⟩
  · exact (hstuck (hlive y hy ht)).elim

/-- The existence form: if from every state that is not terminal SOME quiet
step lowers `μ`, then SOME quiet run reaches a terminal state where `Post`
holds. Another choice of the world may still loop for ever: this does not
say the machine converges. -/
theorem rsys_quiet_can_finish (m : RMachine S E C) (w : World E C W)
    (Inv Post : S × W → Prop) (terminal : S → Prop) (μ : S × W → Nat)
    (hkeep : ∀ x y, Inv x → QuietStep m w x y → Inv y)
    (hsome : ∀ x, Inv x → ¬ terminal x.1 → ∃ y, QuietStep m w x y ∧ μ y < μ x)
    (hpost : ∀ x, Inv x → terminal x.1 → Post x) :
    ∀ x, Inv x → ∃ y, QuietReachable m w x y ∧ terminal y.1 ∧ Post y := by
  suffices H : ∀ k x, μ x = k → Inv x →
      ∃ y n, QuietSteps m w n x y ∧ terminal y.1 ∧ Post y by
    intro x hx
    obtain ⟨y, n, hs, ht, hp⟩ := H _ x rfl hx
    exact ⟨y, (quiet_reachable_iff m w x y).2 ⟨n, hs⟩, ht, hp⟩
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro x hk hx
    by_cases ht : terminal x.1
    · exact ⟨x, 0, QuietSteps.refl x, ht, hpost x hx ht⟩
    · obtain ⟨y, hy, hlt⟩ := hsome x hx ht
      obtain ⟨z, n, hs, hz, hp⟩ := ih (μ y) (by omega) y rfl (hkeep x y hx hy)
      exact ⟨z, n + 1, quiet_steps_cons m w x y z n hy hs, hz, hp⟩

/-! ## Crashes that restart the machine (#122)

A crash loses the machine state; the machine restarts in a state rebuilt
from what survived. `Crash` says what a crash may do, and the relations
below add that move to `SysReachable` and `RSysReachable`. The existing
relations are unchanged: `sys_crash_of_sys` and `rsys_crash_of_rsys` carry
every crash-free result over, and with no crash the new relations reach
nothing more (`sys_of_sys_crash_none`, `rsys_of_rsys_crash_none`). -/

/-- What a crash may do: from world `v`, the machine restarts in `s'` with
world `v'`, one of the worlds that may survive `v`. A relation, since what
survives (which unsynced writes, a rename under one name or both) is not
determined. The state lost in the crash is not an argument, so a restart
cannot depend on it. -/
abbrev Crash (S W : Type) := W → S → W → Prop

/-- `SysReachable` with one more move: a crash, after which the machine
restarts as `crash` allows. -/
inductive SysCrashReachable (m : Machine S E C) (w : World E C W)
    (crash : Crash S W) (init : S × W → Prop) : S × W → Prop
  | init (x : S × W) : init x → SysCrashReachable m w crash init x
  | step (s : S) (v v' : W) (e : E) :
      SysCrashReachable m w crash init (s, v) → w.deliver v e →
      w.interpret v (m.step s e).2 v' →
      SysCrashReachable m w crash init ((m.step s e).1, v')
  | adversary (s : S) (v v' : W) :
      SysCrashReachable m w crash init (s, v) → w.adversary v v' →
      SysCrashReachable m w crash init (s, v')
  | restart (s s' : S) (v v' : W) :
      SysCrashReachable m w crash init (s, v) → crash v s' v' →
      SysCrashReachable m w crash init (s', v')

/-- `RSysReachable` with one more move: a crash, after which the machine
restarts as `crash` allows. -/
inductive RSysCrashReachable (m : RMachine S E C) (w : World E C W)
    (crash : Crash S W) (init : S × W → Prop) : S × W → Prop
  | init (x : S × W) : init x → RSysCrashReachable m w crash init x
  | step (s s' : S) (c : C) (v v' : W) (e : E) :
      RSysCrashReachable m w crash init (s, v) → w.deliver v e →
      m.step s e = ok (s', c) → w.interpret v c v' →
      RSysCrashReachable m w crash init (s', v')
  | adversary (s : S) (v v' : W) :
      RSysCrashReachable m w crash init (s, v) → w.adversary v v' →
      RSysCrashReachable m w crash init (s, v')
  | restart (s s' : S) (v v' : W) :
      RSysCrashReachable m w crash init (s, v) → crash v s' v' →
      RSysCrashReachable m w crash init (s', v')

/-- `sys_inv_of_step` across crashes: the invariant must also survive every
restart `crash` allows. -/
theorem sys_crash_inv_of_step (m : Machine S E C) (w : World E C W) (crash : Crash S W)
    (init Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s v v' e, Inv (s, v) → w.deliver v e →
      w.interpret v (m.step s e).2 v' → Inv ((m.step s e).1, v'))
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v'))
    (hcrash : ∀ s s' v v', Inv (s, v) → crash v s' v' → Inv (s', v')) :
    ∀ x, SysCrashReachable m w crash init x → Inv x := by
  intro x h
  induction h with
  | init x hx => exact h0 x hx
  | step s v v' e _ hd hi ih => exact hstep s v v' e ih hd hi
  | adversary s v v' _ ha ih => exact hadv s v v' ih ha
  | restart s s' v v' _ hc ih => exact hcrash s s' v v' ih hc

/-- `rsys_inv_of_step` across crashes: the invariant must also survive
every restart `crash` allows. -/
theorem rsys_crash_inv_of_step (m : RMachine S E C) (w : World E C W) (crash : Crash S W)
    (init Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s s' c v v' e, Inv (s, v) → w.deliver v e →
      m.step s e = ok (s', c) → w.interpret v c v' → Inv (s', v'))
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v'))
    (hcrash : ∀ s s' v v', Inv (s, v) → crash v s' v' → Inv (s', v')) :
    ∀ x, RSysCrashReachable m w crash init x → Inv x := by
  intro x h
  induction h with
  | init x hx => exact h0 x hx
  | step s s' c v v' e _ hd hok hi ih => exact hstep s s' c v v' e ih hd hok hi
  | adversary s v v' _ ha ih => exact hadv s v v' ih ha
  | restart s s' v v' _ hc ih => exact hcrash s s' v v' ih hc

/-- `rsys_inv_of_spec` across crashes: the step premise as a Hoare triple,
and the invariant must also survive every restart `crash` allows. -/
theorem rsys_crash_inv_of_spec (m : RMachine S E C) (w : World E C W) (crash : Crash S W)
    (init Inv : S × W → Prop) (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s v e, Inv (s, v) → w.deliver v e →
      m.step s e ⦃ r => ∀ v', w.interpret v r.2 v' → Inv (r.1, v') ⦄)
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v'))
    (hcrash : ∀ s s' v v', Inv (s, v) → crash v s' v' → Inv (s', v')) :
    ∀ x, RSysCrashReachable m w crash init x → Inv x := by
  refine rsys_crash_inv_of_step m w crash init Inv h0 ?_ hadv hcrash
  intro s s' c v v' e hinv hd hok hi
  have := hstep s v e hinv hd
  rw [hok] at this
  simp only [WP.spec_ok] at this
  exact this v' hi

/-- Every configuration reachable without crashes is reachable with them,
whatever `crash` allows. -/
theorem sys_crash_of_sys (m : Machine S E C) (w : World E C W) (crash : Crash S W)
    (init : S × W → Prop) :
    ∀ x, SysReachable m w init x → SysCrashReachable m w crash init x := by
  intro x h
  induction h with
  | init x hx => exact SysCrashReachable.init x hx
  | step s v v' e _ hd hi ih => exact SysCrashReachable.step s v v' e ih hd hi
  | adversary s v v' _ ha ih => exact SysCrashReachable.adversary s v v' ih ha

/-- With no crash, the crash relation reaches nothing more. -/
theorem sys_of_sys_crash_none (m : Machine S E C) (w : World E C W) (init : S × W → Prop) :
    ∀ x, SysCrashReachable m w (fun _ _ _ => False) init x → SysReachable m w init x := by
  intro x h
  induction h with
  | init x hx => exact SysReachable.init x hx
  | step s v v' e _ hd hi ih => exact SysReachable.step s v v' e ih hd hi
  | adversary s v v' _ ha ih => exact SysReachable.adversary s v v' ih ha
  | restart _ _ _ _ _ hc _ => exact hc.elim

/-- Every configuration an extracted step reaches without crashes is
reachable with them, whatever `crash` allows. -/
theorem rsys_crash_of_rsys (m : RMachine S E C) (w : World E C W) (crash : Crash S W)
    (init : S × W → Prop) :
    ∀ x, RSysReachable m w init x → RSysCrashReachable m w crash init x := by
  intro x h
  induction h with
  | init x hx => exact RSysCrashReachable.init x hx
  | step s s' c v v' e _ hd hok hi ih => exact RSysCrashReachable.step s s' c v v' e ih hd hok hi
  | adversary s v v' _ ha ih => exact RSysCrashReachable.adversary s v v' ih ha

/-- With no crash, the crash relation of an extracted step reaches
nothing more. -/
theorem rsys_of_rsys_crash_none (m : RMachine S E C) (w : World E C W)
    (init : S × W → Prop) :
    ∀ x, RSysCrashReachable m w (fun _ _ _ => False) init x → RSysReachable m w init x := by
  intro x h
  induction h with
  | init x hx => exact RSysReachable.init x hx
  | step s s' c v v' e _ hd hok hi ih => exact RSysReachable.step s s' c v v' e ih hd hok hi
  | adversary s v v' _ ha ih => exact RSysReachable.adversary s v v' ih ha
  | restart _ _ _ _ _ hc _ => exact hc.elim

/-- `rsys_of_model` across crashes: with the same crash relation on both
sides, an extracted step that never fails and agrees with a pure model
reaches only the model's configurations. -/
theorem rsys_crash_of_model (m : RMachine S E C) (p : Machine S E C)
    (hmodel : ∀ s e, m.step s e = ok (p.step s e)) (w : World E C W) (crash : Crash S W)
    (init : S × W → Prop) :
    ∀ x, RSysCrashReachable m w crash init x → SysCrashReachable p w crash init x := by
  intro x h
  induction h with
  | init x hx => exact SysCrashReachable.init x hx
  | step s s' c v v' e _ hd hok hi ih =>
    rw [hmodel] at hok
    have heq : p.step s e = (s', c) := by simpa using hok
    have := SysCrashReachable.step s v v' e ih hd (by rw [heq]; exact hi)
    rwa [heq] at this
  | adversary s v v' _ ha ih => exact SysCrashReachable.adversary s v v' ih ha
  | restart s s' v v' _ hc ih => exact SysCrashReachable.restart s s' v v' ih hc

/-- In every reachable terminal configuration nothing acquired is held. -/
def Discharged (m : Machine S E C) (w : World E C W) (init : S × W → Prop)
    (terminal : S → Prop) (held : S × W → Prop) : Prop :=
  ∀ s v, SysReachable m w init (s, v) → terminal s → ¬ held (s, v)

/-- Discharge from an inductive invariant that implies it. -/
theorem discharged_of_inv (m : Machine S E C) (w : World E C W) (init : S × W → Prop)
    (terminal : S → Prop) (held : S × W → Prop) (Inv : S × W → Prop)
    (h0 : ∀ x, init x → Inv x)
    (hstep : ∀ s v v' e, Inv (s, v) → w.deliver v e →
      w.interpret v (m.step s e).2 v' → Inv ((m.step s e).1, v'))
    (hadv : ∀ s v v', Inv (s, v) → w.adversary v v' → Inv (s, v'))
    (himp : ∀ s v, Inv (s, v) → terminal s → ¬ held (s, v)) :
    Discharged m w init terminal held := by
  intro s v h ht
  exact himp s v (sys_inv_of_step m w init Inv h0 hstep hadv (s, v) h) ht

end Tauten.Machine
