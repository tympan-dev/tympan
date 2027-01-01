# World charter

> **Accepted by the owner on 1 January 2027, as proposed.** The choices marked "proposed" below are
> in force. Where this page records evidence against a choice, that choice is expected to be revised
> when the first checks are run; a revision is proposed to the owner, never made by an agent.

This page states what Tympan's world holds, who can act on it, what the tool does to it, and which
properties its verbs are to have. It was read from the code at `593a0457` (2026-12-31); no test,
proof or model was run for it. The intended design is in the
[world model RFC](../rfcs/2026-12-31-tympan-model-and-completeness-basis.md) (`#501`), whose family
is mostly `not-started`: this page describes what ships and names the plan where the two differ.

An **objective** is a property the verbs must have; its **parameter** is the choice that makes it
precise. Evidence has a **tier**: *proof* (every case, kernel functions only), *property test* (many
cases on the real code, run through the "binary" or the "library"), *bounded model check* (every
case of a model up to a size), or *none*. An *example test* is one worked case. Choices for the owner
are numbered **Q1** to **Q24**. In paths, `engine/` means `crates/tympan-engine/src/`, likewise
`model/`, `source/` and `arrange/`; `cli/` means `crates/tympan/src/`. `figure.md`, `coverage.md`,
`kernel.md` and `decisions.md` are in `docs/spec/`; `guide.md` and `guide/` are in `docs/`.

## 1. Entities

| Entity | What it is | Code type |
|---|---|---|
| Figure | One source file, read | `Figure`, `Body` |
| Box, container, table row, slot | A placed thing with words; one with its own grid; the rows an edge can end on | `BoxDecl`, `Container`, `SlotsCard` |
| Edge, port | A line between boxes or rows; where on a side it ends | `EdgeDecl`, `Port` |
| Zone, callout, key | A backdrop round named boxes, outside the grid; an outside caption tied to a box; what colours and styles mean | `ZoneDecl`, `CalloutDecl`, `KeyDecl`, `KeyCard` |
| Chart, data file | Data drawn on scales; the CSV or JSON beside the figure | `Chart`, `DataFiles` |
| Sequence, timeline | Participants and ordered steps; dated items in lanes | `Sequence`, `Timeline` |
| Frame, target | One step of `reveal`; the declared print or screen size | `Frames`, `Target` |
| Allow | An exception declared in the source, with a reason | `AllowDecl` |
| Kit, theme | Fonts, colours, styles and symbols; one palette of them | `Kit`, `Palette` |
| Pack, preset, shape | Reusable looks and outlines | `Pack`, `PresetDecl`, `ShapeTemplate` |
| Unarranged figure | Boxes that have no grid yet | `UnarrangedFigure` |
| Scene, drawing | What the kernel checks; the list of what is painted | `Scene`, `Drawing`, `CheckedDrawing` |
| Report, diagnostic, fix | The verdict; one finding; a tried edit of the source | `Report`, `Diagnostic`, `Fix` |
| Source location | File, line and byte span of a thing; may be absent | `Location` |
| Reading, plan, changes | The placed figure in words; steps to redraw it in another app; the difference from an earlier version | `Reading`, `Plan`, `Changes` |
| Image, Markdown embed | An SVG, PNG or GIF; a marker, picture block and digest | `Artifact`, `Marker` |
| Typed relation, projection, encoding, view interface, medium, host offer, ink decoder, taste cost, basis task | Parts of the world model RFCs that are not built | prose only |

**What the tool claims to draw:** four exclusive forms ([figure format](../spec/figure.md), "The
file") and nine kinds. The nine come from splitting the chart form; no document states the number.

| Form | Kinds | Detail |
|---|---|---|
| Boxes | box diagram: containers, tables, slots, zones, callouts, a key, charts in cells | [guide](../guide.md) |
| Standalone chart | line, bar, area, scatter, heat map (matrix or calendar), waffle | [charts](../guide/charts.md) |
| Timeline | timeline, written as a chart with `kind = "timeline"` | [timelines](../guide/timelines.md) |
| Sequence | sequence diagram, with its own step language | [sequences](../guide/sequence.md) |

## 2. Outside actors

| Actor | What it can do | What the tool does about it today |
|---|---|---|
| Author, usually an agent | Mistype, contradict itself, edit the source during a run | Named diagnostics with tried fixes; `md` stops if the page changed meanwhile (S018) |
| Hostile source, kit, pack or symbol | Try to exhaust time or memory, leave the folder, put script in the SVG | Size limits (S016), a restricted SVG subset for symbols (K007), confined imports (S032) |
| Other people's files | Stand where an output would go | `md render` never overwrites an image without a digest (M003); `render` never writes over its source |
| MCP client | Send requests | Answered one at a time; the tools write no file |
| Host that embeds the output | Rescale it, or put it on another ground | Nothing binds the host; the size is judged at the stated or default width |
| Drawing app given a plan | Draw it differently | The [plan guide](../guide/plan.md) states what may still be claimed |
| Font shaper, rasteriser, encoder, viewer | Draw other ink than was measured | Trusted; covered by golden images and the pixel audit |
| Reader | See colours differently, or use a screen reader | Contrast checked in every theme; `md` requires `alt` or a title; colour-vision simulation only in tests of the kit |
| CI, pre-commit hook | Act on the exit status | 0 passed, 1 findings, 2 unusable input |

## 3. Verbs as shipped

Eleven commands (`COMMANDS` in `cli/options/catalogue.rs`).

| Verb | Kind | Emits |
|---|---|---|
| `check` | checks | The report; on request the geometry, a plan, and the changes from an earlier version |
| `render` | produces | SVG, PNG or GIF, only when the figure passes; the report |
| `fix` | transforms the source | The source with tried fixes applied; the report with what was kept and what was not |
| `arrange` | transforms the source | The source with `areas` written; the report with the finalists |
| `md render` | produces | Light and dark images and the picture block in the page |
| `md check` | checks | Which embeds are missing, stale, current or foreign |
| `kit check` | checks; can produce | The report of a kit; with `-o` a specimen source and its pictures |
| `explain`, `guide`, `schema` | report | The text of a code; a guide topic; the JSON Schema of a figure, kit or plan |
| `mcp` | serves the others | `guide`, `check`, `render`, `fix` and `arrange` over stdio |

**Described in prose, not shipped** (world model RFC, "Six Orthogonal CLI Morphisms" and law A7): the
commands `query` and `fmt`, and six modes: `-` for stdin and stdout, `--locs`, `--debug-svg`, host
offer flags, `--kit-default`, MCP output schemas. **Shipped, not in the RFC's list of verbs:**
`arrange` and `explain`, which the README and guide do describe. The RFC schedules the
source-writing of `arrange` (`#512`) and the drawing plan (`#510`) for removal.

## 4. Objectives

### 4.1 Safety: no false `ok`

**Statement.** Whatever the author or a hostile input writes, Tympan never reports `ok` for a
drawing that breaks a stated rule without an `[[allow]]`, and never writes or overwrites a file it
should not.

| Parameter | Options | Proposed |
|---|---|---|
| **Q1** Actors | (a) author mistakes; (b) also hostile input; (c) also a host that rescales | **(b)**; (c) is out of scope for now and belongs to the host offer (`#507`) |
| **Q2** Bad outcomes | (a) a false `ok`; (b) also writing or overwriting wrongly; (c) also unbounded time and leaving the folder | **(b)**. [SECURITY.md](../../SECURITY.md) already puts (c) in scope for security reports |

**Known failures.** Still in the code: a zone drawn round a box that is not a member
(`#461`), and a second zone that hides the outline of the first (`#462`). Both are closed only because
they were folded into `#503`, which is open. The cause is an exemption from the rule that every
painted operation is checked: zone backdrops are held to the canvas alone (`engine/covered.rs:9-28`).
Fixed: curves that run together passed as a crossing (`#523`); also `#75`, `#76`, `#77`, `#82`, `#118`,
`#215`, `#302`. No past wrong write was found.

| Evidence today | Tier | Where |
|---|---|---|
| The rule functions miss no fault in the scene they are given, and report no false one | Proof | [kernel record](../spec/kernel.md); `proofs/claims.json` lists 66 claims |
| An `ok` figure shows no overlap to an independent detector, over the corpus and generated figures | Property test, library | `tests/audit/tests/soundness.rs:494-523` |
| Damaged input gives one report, no panic and no file on failure, within limits | Property test, binary | `tests/audit/tests/hostile.rs:346` |
| Every entry painted is inside its checked item, zones and blank paper excepted | Checked in every run, not proved | `engine/covered.rs`; [kernel record](../spec/kernel.md) |
| A failed `render` leaves the old file; `md render` leaves foreign files | Example tests | `crates/tympan/tests/cli.rs:122`, `crates/tympan/tests/md.rs:188` |
| `fix` publishes once at the end and adds no `[[allow]]`; `arrange` writes only a sound result | Bounded model check | `spec/FixLoop.tla`, `spec/ArrangeSearch.tla` |

**Planned check.** *Structural, for a model:* every painted operation belongs to a checked item
(expected to fail on zones until `#503`), and no write happens without a passing report. *Numbers,
not for Alloy:* distances, angles and contrast stay with the kernel proofs and the audit, which
gains a detector for strangers inside a zone.

### 4.2 Faithfulness: nothing stated is lost

**Statement.** Every key the source accepts either changes something observable in the report or the
reading, or is refused. **Stronger goal, stated separately:** every declared relation between
entities can be told from the image alone. That is a claim about distances, angles and colours, so it
belongs to tests (`#506`).

| Parameter | Options | Proposed |
|---|---|---|
| **Q3** Declared difference | (a) any key; (b) any content key, not placement; (c) any relation between entities | **(a)**; (c) for the stronger goal |
| **Q4** Visible through | (a) the bytes of the image; (b) the report or the reading; (c) the image alone, to a reader | **(b)**; (c) for the stronger goal. The test below also accepts a key that changes only the drawing, so (b) as worded is stricter than what is tested |

**Known failures.** Still in the code: `heading` on a zone is accepted and ignored (`#453`,
closed into `#503`); the ports of a custom shape are checked and then not used (`#525`, open); the
reading has no field for zones or callouts (`#466`, closed into `#506`; `model/diag.rs:932`). Fixed: no
test covered ignored keys as a class (`#463`); the plan lost the subtitle (`#528`).

**Evidence today.** A property test on the library, `every_key_changes_something_or_is_refused`
(`crates/tympan-engine/tests/every_key.rs:45`), demands a witness for every key the parser knows, with
one chosen value per key. It lists nine exceptions (`:32-42`): two zone headings and seven keys that
serve custom-shape ports. While they stand, the objective does not hold. For the stronger goal:
none; an audit checks only that the reading agrees with the placed scene on sides, rows and groups
(`tests/audit/tests/reading.rs:84`).

**Planned check.** *Structural:* keep `every_key`, narrow "visible" to the signed-off parameter, and
bring the exceptions to zero. *Numbers:* property tests that decode relations from the finished
drawing and compare them with the source.

### 4.3 Closure: what may stand in what

**Statement (the goal).** Every view (box diagram, chart, timeline, sequence, table) can stand in
every cell of a diagram, and the result is checked as one figure.

| Parameter | Options | Proposed |
|---|---|---|
| **Q5** Intended pairs | (a) only the pairs `figure.md` documents; (b) every view in every cell, as law A4 of the world model RFC; (c) verbs only: what one writes, another reads | **(b)** as the goal, with the check expected to fail today |
| **Q6** Does a documented refusal count as closed? | yes, if it has a code and advice; or no | **Left open**: decide it separately. "Yes" makes most of today's gaps pass |

Under (a) the objective would hold almost by definition, since `figure.md` documents the exclusions.
Under (b) "every" is strong, so the list of views and cells has to be written down.

| Placed in a cell of a box diagram | Today |
|---|---|
| Table, slots, container | Works |
| Chart (the six chart kinds) | Works (`crates/tympan-engine/tests/embedded_charts.rs`) |
| Timeline | S003 (`source/structure/declare.rs:173-187`, with a test) |
| Sequence | S003: a file with `[sequence]` is read as a sequence and takes only `[figure]`, `[box]` and `[colors]` (`source/sequence.rs:83-90`) |

**Known failures.** The S003 refusals above are in `#516` (open), with edges that cannot end on a
zone, a callout, another edge or a chart mark. A shape can state ports that no edge attaches to
(`#525`, open). X004 is a neighbour, from `check` to a drawing app: a sequence, timeline, standalone
chart, or diagram with zones, callouts, curves or slots has no plan (`engine/plan/refusal.rs:6-50`).
It fails (c), not (b), and goes away if the plan is removed.

**Evidence today.** For (b) none: the tests hold the refusals in place. For (c) example tests of
`fix`, `arrange` and `md render`, each followed by a check.

**Planned check.** *Structural:* a small model lists views, cells and ports and looks for a refused
pair; each one found is replayed as a figure on the binary. *Numbers:* whether the joined drawing is
free of overlap stays with the kernel and the audit.

### 4.4 Coverage: the class of diagrams

**Statement.** Tympan can draw, and report `ok` for, every diagram of a stated class up to a stated
size. "Any diagram" without a class is not a statement.

| **Q7** The class | What it holds | How it differs |
|---|---|---|
| (a) **Proposed base:** the four forms and nine kinds of section 1 | What the format accepts | Describes the product as it is; combinations are left to Closure |
| (b) The D2 and Typst table ([coverage](../spec/coverage.md)) | What two other tools are used for; the owner's aim of 2026-12-23 | Has rows marked "later" and "not planned", such as free drawing |
| (c) The RFC's 36 tasks, or its matrix of relation laws by encodings | Tasks an author must be able to do | Asks for combinations the code refuses. The RFC would replace (b) with it (`#518`) |

**Known failures.** Fixed in 0.5.0: a `document` took no line at its bottom (`#401`), and a `pill` or
`oval` took no loop (`#402`). They show that the class must cross outlines with edges, not only list
kinds. Open: a harmless self-loop at a shaped box is refused (`#532`). Under (b), the "later" rows,
such as lists in boxes, links, PDF, and Arabic, Hebrew and CJK.

**Evidence today.** None for a class. The galleries are examples, and the audit's generator measures
soundness, not how much is accepted. `docs/basis/` and `tests/basis.rs` do not exist yet.

**Planned check.** *Structural:* a generator of the class up to a size, fed to the binary, that
demands `ok` or a refusal from the signed-off list (Q12). *Numbers:* the generator must leave room, so
that a tight fit is not mistaken for a gap.

### 4.5 Idempotence and determinism

**Statement.** The same declared inputs give the same bytes; running `fix`, `arrange` or `md render`
on its own result changes nothing more.

| Parameter | Options | Proposed |
|---|---|---|
| **Q8** Declared inputs | (a) the source; (b) also kit, fonts, theme and options; (c) also Tympan's version | **(c)**; the embed digest already includes the version (`engine/stamp.rs:22-33`). Data files and packs need naming too: a figure reads them |
| **Q9** Is declaration order an input? | yes, as today (`arrange/graph/layers.rs:28`); or no, as law A5 (`#512`) | **Left open** |
| **Q10** PNG bytes | Linux x86_64 only, as the architecture RFC promises; or everywhere | **Left open** |
| **Q11** `fix` stops after 16 kept fixes (`engine/apply.rs:19`), so a second run may go on | exempt runs that hit the limit; or raise or drop it | **Left open** |

**Known failures.** `#464`: `arrange` puts an inserted step last (closed into `#512` and `#513`).
`#109`, `#110`, `#115`: an edit moved lines or boxes it did not name (fixed in 0.2.0). These are
failures of stability under edits, not of repetition. No failure of "twice equals once" is known.

| Evidence today | Tier | Where |
|---|---|---|
| Two runs of `render` and `md render`, in other locales, time zones and homes, give the same bytes | Property test, binary, over the corpus | `tests/audit/tests/determinism.rs:26`, `:87` |
| `md render` a second time leaves the page as it was | Example test, binary | `crates/tympan/tests/md.rs:88` |
| The search of `arrange` gives the same result twice | Example test, library | `arrange/search.rs:247` |
| `fix` never leaves a figure worse | Property test, library | `crates/tympan-engine/tests/fix_command.rs:429` |
| `fix` twice, or `arrange` twice, equals once | **None** | The [arrange RFC](../rfcs/2026-12-27-arrange.md) says a figure with full `areas` is untouched without `--all` |

**Planned check.** Property tests on the shipped binary, not Alloy. **First test to add:** over the
corpus, run `fix` twice and `arrange` twice and compare the source after each run.

## 5. Objectives not chosen, and why

**Controllability** (every refusal has a way out). There is evidence for it: 84 error codes with
advice, `#532` (open), `#401` and `#402`. It cannot be stated until the final refusals are chosen:

- **Q12** Which are meant to be final? S016, too large (the advice is to split the figure); S031, a
  date that contradicts `after` (no fix is offered, since only the author knows which is wrong);
  T003, unsupported mathematics; X004, no plan; the S003 and S012 refusals of 4.3.
- **Q13** Does a warning that says "No cure was found" count as stuck? The guide's example shows six.

**Minimality** (no verb repeats the others) is a question for when a verb or element kind is added or
removed, not a standing law. The overlaps to look at then:

- *Verbs:* `fix` and applying a report's fixes by hand; `md check` and a fresh `md render`; `check` at a
  size and `render` to PNG at that size; `--themes` and repeated `--theme`; `--geometry` and `--plan`;
  `explain` and the texts in a report; MCP tools and commands; `run_drawing` and `run` for a host.
- *Language:* `[[edge]]` and `edges`; `table` and `slots`; `[[key]]` and `[key]`; `trunk` and
  `join = "trunk"`; zone and container; `shape = "text"` and callout; `offset`, `align` and `align_with`.

## 6. Where prose and code disagree

Each line is a decision: change the code, or change the prose. **Planned** marks a gap that an
accepted but unbuilt RFC already covers, where the question is only whether the prose should say so.

| | Prose | Code |
|---|---|---|
| **Q14** Components | `[component]` is "active in `0.8.0`" (`coverage.md:44`); "There are no components" (`figure.md:356-357`) | Refused (`source/structure.rs:308`) |
| **Q15** Box outlines | Eleven built in (`coverage.md:29`) | Twelve (`model/outline.rs:64`) |
| **Q16** Timeline arrows | G018: "does not search for a way round" (`diagnostics.toml:370`); "a way round is searched for" (`figure.md:619`) | One of the two texts is wrong |
| **Q17** `max` in an `[[allow]]` | "`W022`–`W025` only" (`figure.md:382`) | Also W028 and later (`model/diag/codes.rs:316`), as `guide.md:116` says |
| **Q18** Schemas | The refusal names "figure or kit" (`cli/args.rs:178`) | `plan` is served too (`cli/command.rs:20-24`) |
| **Q19** Contrast | Ratios, "5.34 to 1" (`README.md:89`) | APCA `Lc` values (`cli/human.rs:125`) |
| **Q20** Scope | "Not an automatic layout engine" (`README.md:139`, `AGENTS.md`) | `arrange` ships, and decision P25 replaces that sentence (`decisions.md:111`) |
| **Q21** Ignored keys | "Unknown keys are never ignored" (`diagnostics.toml:20`); `figure.md:348` lists a zone's `heading` without a caveat | Nine known keys do nothing (4.2); unknown keys are refused. Planned for zones (`#503`) |
| **Q22** MCP model | `spec/McpServer.tla` has two concurrent requests, cancellation and writes | One request at a time, cancellation ignored, no writes (`cli/mcp.rs:71-148`) |
| **Q23** Bounded specs | "TLA+ does not apply to a batch compiler" (`decisions.md:29-30`); `spec/README.md` lists six models | `spec/` holds nine: five Alloy, four TLA+ |
| **Q24** Plan and `arrange` | Offered as features (`README.md:51`, [plan guide](../guide/plan.md)) | Shipped; the RFC removes the plan and the source-writing of `arrange`. Planned (`#510`, `#512`) |

Also planned: views in every cell (Q5), order independence (Q9), `query` and `fmt` (section 3).

## 7. Strong statements in the docs today

| Statement | Where | What backs it | Tier |
|---|---|---|---|
| "The checker is proved sound in Lean 4" | `README.md:67` | 66 claims in `proofs/claims.json` | Proof, for the scene it is given |
| "neither a missed fault nor a false one" | `kernel.md:13` | The same; findings the stages raise themselves are tested, not proved (`:158-160`) | Proof, kernel only |
| "A report says `ok` only when nothing overlaps that the author did not allow ..." | `README.md:136-137` | Kernel theorems and the audit; zones are not covered (4.1) | Proof and property test, with a gap |
| A layout bug "cannot cost a wrong `ok`" | [architecture RFC](../rfcs/2026-12-23-architecture.md) | The same; its trust table names the zone exception | As above |
| Rounding gives "never a false `ok`" | `decisions.md:10` (D1) | Outward rounding; that text ink is inside its rectangle is tested | Property test |
| "A run that fails writes no file" | `README.md:114` | `cli/command.rs:312-336`; the hostile-input audit | Property test, binary |
| "The same inputs give the same bytes" | `AGENTS.md`, architecture RFC | `tests/audit/tests/determinism.rs` | Property test, binary, `render` and `md render` only |
| `fix` "never writes an `[[allow]]`" | `guide.md:273` | `engine/apply.rs`; `spec/FixLoop.tla` | Bounded model check |
| "Nothing is ever left out of a plan silently" | `diagnostics.toml:430` | `engine/plan/refusal.rs`; `#528` was such a loss, now fixed | Example tests |
| "nothing moves from one step to the next, and every step is checked" | `guide/frames.md:4` | `tests/audit/tests/frames.rs` | Property test |
| Laws A0 to A5 "verified" in Alloy | World model RFC | `models/relational/`, under revision; not counted as evidence on this page | Bounded model check at most |

Until Q7 is settled and checked, no document should say that Tympan can draw any diagram of a class.

## 8. Concerns outside the menu

These recur in the history and fit none of the objectives above.

- **Stability under edits.** The owner's stated priority (`decisions.md:33-35`): a small edit moves
  nothing else. Law A6, `#513`. `#109`, `#110`, `#115` and `#464` belong here.
- **Taste.** The [reading rules](../spec/reading.md) warn; whether a figure is beautiful is "not checkable".
- **Provenance and compatibility.** Some findings have no source location (`#508`). Codes are never
  reused; the format may change until 1.0, but not silently.
- **Speed.** Past slow cases (`#79`, `#353`) are fixed; limits exist, no objective does.
- **Shown size and accessibility.** A host that rescales can make type unreadable (`#507`); `alt`
  and contrast are checked, colour vision is not checked per figure.
- **Models that match the program, and proofs that have callers** (`#505`).
