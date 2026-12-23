import Lean
import Aeneas

/-!
# Total-shape audit (`Tauten.Total`)

One self-contained file, reusable without the tauten CLI. It imports `Lean`
and `Aeneas` and nothing else. The audited library is a parameter (a module
name prefix, for example `` `Proofs ``), so a project with its own theorem
namespace uses the file unedited.

A theorem of the shape `∀ (x₁ : α₁) … (xₙ : αₙ), f x₁ … xₙ ⦃ _ ⦄`, where no
`αᵢ` is a proposition (no hypotheses) and `f` is applied to exactly those
variables, states that `f` never fails (no panic, no overflow, no
out-of-bounds access, terminates) for every input: `totalOver` returns `f`.
A theorem whose conclusion is a triple about `f`, with or without
hypotheses, has `f` as its `subjectOf`.

A theorem `∀ x₁ … xₙ, H₁ → … → Hₖ → f x₁ … xₙ ⦃ _ ⦄` (k ≥ 1) whose every
hypothesis is an allocation-bound instance (`Tauten.Alloc.SliceFits` or
`VecFits`, from the vendored `TautenAlloc.lean`, with a numeral element size,
over one of the `xᵢ` or a chain of structure projections of one) states that
`f` never fails for every input whose collections obey the allocation bound
Rust guarantees: `totalUnder` returns `f` and the assumption IDs.

`Tauten.Total.report` prints, per extracted function that is the subject of
some theorem of the library, `TOTAL <f> (<theorem>)` when some theorem is
total over it, else `SPEC <f>` (covered only under hypotheses). It decides
nothing; a gate that wants to refuse a `SPEC` function reads the lines.

    -- vendored as `<Library>/TautenTotal.lean`, then in a file the gate builds:
    import <Library>.TautenTotal
    run_cmd Tauten.Total.report `<Library>
-/

open Lean Elab Command Meta

namespace Tauten.Total

/-- Theorems declared in a module under `library`, sorted by name. -/
def theoremsIn (env : Environment) (library : Name) : Array Name :=
  (env.constants.fold (init := (#[] : Array Name)) fun acc decl info =>
    match env.getModuleIdxFor? decl with
    | some idx =>
      let module := env.header.moduleNames[idx.toNat]!
      if library.isPrefixOf module && info.isThm && !decl.isInternal then acc.push decl
      else acc
    | none => acc).qsort (fun a b => a.toString < b.toString)

/-- The function a theorem states never fails for every input, if it has
that shape. -/
def totalOver (type : Expr) : MetaM (Option Name) :=
  forallTelescope type fun xs body => do
    for x in xs do
      if ← isProp (← inferType x) then return none
    unless body.isAppOfArity ``Aeneas.Std.WP.spec 3 do return none
    let program := body.getAppArgs[1]!
    let fn := program.getAppFn
    unless fn.isConst do return none
    let args := program.getAppArgs
    unless args.size == xs.size do return none
    for (arg, x) in args.zip xs do
      unless arg == x do return none
    return some fn.constName!

/-- Whether `e` is one of the theorem's bound variables or a chain of
structure projections of one: an input of the function, never a computed
term (so the bound cannot be used to state an arithmetic precondition). -/
partial def isInput (env : Environment) (xs : Array Expr) (e : Expr) : Bool :=
  match e with
  | .fvar _ => xs.contains e
  | .proj _ _ s => isInput env xs s
  | _ =>
    let fn := e.getAppFn
    if fn.isConst then
      match env.getProjectionFnInfo? fn.constName! with
      | some info => e.getAppNumArgs == info.numParams + 1 && isInput env xs e.appArg!
      | none => false
    else false

/-- The assumption ID of an allocation-bound hypothesis: its head is
`Tauten.Alloc.SliceFits` or `Tauten.Alloc.VecFits` as declared in the
vendored module `TautenAlloc`, its element size is a numeral and its
collection is an input of the function (`isInput`). -/
def allocHypothesis (env : Environment) (xs : Array Expr) (h : Expr) : MetaM (Option String) := do
  let fn := h.getAppFn
  unless fn.isConst do return none
  let head := fn.constName!
  let known := ["Tauten.Alloc.SliceFits", "Tauten.Alloc.VecFits"]
  unless known.contains head.toString do return none
  match env.getModuleIdxFor? head with
  | some idx =>
    match env.header.moduleNames[idx.toNat]! with
    | .str _ last => unless last == "TautenAlloc" do return none
    | _ => return none
  | none => return none
  let args := h.getAppArgs
  unless args.size == 3 do return none
  unless (← getNatValue? args[1]!).isSome do return none
  unless isInput env xs args[2]! do return none
  return some "ALLOC.object-size"

/-- The function a theorem states never fails for every input that obeys the
allocation bound, if it has that shape: every hypothesis is an allocation
instance over an input (`allocHypothesis`), at least one, and `f` is applied
to exactly the non-proposition variables. Returns `f` and the assumption IDs.
Any other hypothesis gives `none`. -/
def totalUnder (env : Environment) (type : Expr) : MetaM (Option (Name × Array String)) :=
  forallTelescope type fun xs body => do
    let mut vars : Array Expr := #[]
    let mut ids : Array String := #[]
    let mut hyps := 0
    for x in xs do
      let t ← inferType x
      if ← isProp t then
        match ← allocHypothesis env xs t with
        | some id =>
          hyps := hyps + 1
          unless ids.contains id do ids := ids.push id
        | none => return none
      else vars := vars.push x
    if hyps == 0 then return none
    unless body.isAppOfArity ``Aeneas.Std.WP.spec 3 do return none
    let program := body.getAppArgs[1]!
    let fn := program.getAppFn
    unless fn.isConst do return none
    let args := program.getAppArgs
    unless args.size == vars.size do return none
    for (arg, x) in args.zip vars do
      unless arg == x do return none
    return some (fn.constName!, ids)

/-- The extracted function a theorem's conclusion is a triple about (`… ⦃ _ ⦄`
over an application of a constant), whatever its hypotheses. -/
def subjectOf (type : Expr) : MetaM (Option Name) :=
  forallTelescope type fun _ body => do
    unless body.isAppOfArity ``Aeneas.Std.WP.spec 3 do return none
    let fn := body.getAppArgs[1]!.getAppFn
    unless fn.isConst do return none
    return some fn.constName!

/-- Print `TOTAL <f> (<theorem>)` or `SPEC <f>` for every function that is
the subject of a theorem of `library`, sorted by function name. -/
def report (library : Name) : CommandElabM Unit := do
  let env ← getEnv
  let mut total : Array (Name × Name) := #[]
  let mut subjects : Array Name := #[]
  for decl in theoremsIn env library do
    if let some info := env.find? decl then
      if let some fn ← liftTermElabM (subjectOf info.type) then
        unless subjects.contains fn do subjects := subjects.push fn
      if let some fn ← liftTermElabM (totalOver info.type) then
        unless total.any (·.1 == fn) do total := total.push (fn, decl)
  for fn in subjects.qsort (fun a b => a.toString < b.toString) do
    match total.find? (·.1 == fn) with
    | some (_, thm) => logInfo m!"TOTAL {fn} ({thm})"
    | none => logInfo m!"SPEC {fn}"

end Tauten.Total
