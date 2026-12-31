# Tympan and Frisket from first principles

Review of Tympan 0.12.1 (commit `94296b1e`) and Frisket 1.2.1 (commit `9ec73ab`), 2026-12-31.
Both tools were built from those commits and used. Every claim below names its evidence: a file
in this folder, or a file and line in a repository. Section 12 lists what was not verified.

Folder: `evidence/` (trials, counts, the gate), `examples/` (four artifacts, today and proposed),
`lean/Forme.lean` (a small proved core; `lean/build.log` is its compiler output).

---

## 0. Summary and verdict (one page)

**What the tools do well.** The drawings and pages look good. Tympan's design of *an unproved
solver followed by a proved checker* is right and should be kept. Its kernel theorems are real:
they speak of whole scenes, not of single comparisons. Diagnostics with places and tried fixes,
the change report (`--before`), the figure in words (`reading`) and byte-for-byte determinism are
the right instruments for an agent.

**What is wrong, in five findings.**

1. **`ok` means "no ink collides". It does not mean "the picture says what the source says".**
   In my gate of 37 workplace tasks, 12 pass, and in **13 the tool reports `ok` for an artifact
   that misleads or cannot be read** (section 10, `evidence/gate.tsv`). A group is drawn round a
   box that is not a member, and the run is `ok` (`evidence/trials/t12-zone-foreign.png`). A
   footnote is printed as the word "[one]", and the run is `ok`. A figure is set with 3.2 pt type,
   and the run is `ok`.
2. **There is no definition of "complete", so the surface grows by request.** Completeness today
   is a table of D2's and Typst's features (`tympan/docs/spec/coverage.md`). The result after
   eight days is 128 key names, 12 small grammars inside strings, 125 diagnostic codes and four
   figure forms that exclude each other. Only 55 of the 128 key names state content
   (`evidence/surface/summary.txt`).
3. **The parts do not compose.** A sequence or a timeline cannot stand in a diagram. A line can
   end only on a box, not on a group, a line or a remark. A figure cannot stand in a table cell.
   A slide has nine fixed templates. A verdict does not compose either: Frisket places a Tympan
   figure at about 36 % of its size and neither tool checks the type at that size.
4. **The proofs are of unequal worth.** Tympan's are worth keeping in any future. Frisket's 38
   "claims" are each the specification of one predicate over a few integers: for example
   `line_fits_measure(line_w, measure)` is true exactly when `0 ≤ line_w`, `0 < measure` and
   `line_w ≤ measure`. No theorem quantifies over a list of lines, a page, a document or a
   sequence of patches. One proved
   predicate is called with `|| true` after it (`frisket/crates/frisket-layout/src/lib.rs:282`).
   The README's "Lean-4 proof of zero overfull lines" does not follow from what is proved.
5. **The warnings are the tool arguing with its own defaults.** On the project's own 56 figures,
   all are `ok`, 27 are `clean`, and 166 of 173 warnings end "No cure was found"
   (`evidence/gallery-check.tsv`). The first figure of the guide has six.

**"Turing complete" is the wrong property, and Frisket is right to avoid it.** A language that
can compute anything cannot be checked before it runs. The right property has three parts, each
of which can be proved or refuted (section 3):

- **Relational completeness of content**: every finite structure of entities, typed attributes and
  relations with a stated law (order, tree, set, graph) can be written.
- **Depiction completeness and closure**: each kind of relation has at least one visual relation
  that shows it faithfully, and any view may stand wherever a leaf may.
- **Fidelity**: reading the drawing back gives exactly what the source states. Nothing stated is
  lost and nothing unstated is shown.

Tympan fails the first two by witnesses and holds the third for lines only. Frisket holds the
first for prose and fails the others.

**The foundation I propose** (section 5, working name *Forme*): content is a finite relational
structure. A view is a term over six combinators, each of which shows one kind of relation by one
visual relation: `seq` (order by position), `nest` (membership by enclosure), `link` (a relation
by a line), `scale` (a quantity by position or length), `over` (a remark by layering), `style`
(a class by colour or weight). Layout is a fold over that term and it is deterministic. A proved
kernel checks fit, legibility and fidelity. A table, a paragraph, a page, a slide, a chart, a
sequence diagram and a timeline are instances. A small core is proved in Lean
(`lean/Forme.lean`, seven theorems, compiled).

**Verdict.**

| Part | Verdict |
|---|---|
| Tympan kernel and its proofs | **Keep.** Add the fidelity predicates. Wire the ones that exist |
| Tympan text, kit, router, export, snapping | **Keep** as the engine under the new surface |
| Tympan source format (TOML, four forms, 128 keys) | **Restart** from the algebra; convert the gallery |
| Stored `areas` grid, `arrange` | **Reshape**: derive by default, store only the author's pins |
| Charts, sequences, timelines as separate languages | **Reshape** into one `scale` combinator, usable anywhere |
| 41 reading warnings | **Reshape** into the objective the solver minimises, and one score |
| `plan`, `md`, the three exclusive forms | **Drop** |
| Frisket grammar stance (strict, LL, `fmt`) | **Keep**; make it the host notation of everything |
| Frisket line breaking, pagination, PDF, the look | **Keep** |
| Frisket kernel and its 38 claims | **Restart**: hand pages and slides to the Tympan kernel as scenes |
| Typst emitter | **Drop** (it already means something else than the PDF) |
| DOCX, PPTX | **Keep**, declared as lossy, with the laws each one keeps |
| Google Docs and Slides sync | **Split off**, or stop until a task needs it |
| Two tools, two grammars, two kernels, two kits | **Merge** into one engine and one notation; a figure is a document of one block |

Both code bases are days old (Tympan 8 days, Frisket 2). The cost of a restart of the surface is
low now and rises every week. Do experiments E1, E2 and E3 of section 11 first: they can
refute this report in about a week.

---

## 1. Method

- Built both tools from clean clones on disk and used the binaries (`tmp/bin/`).
- Wrote figures and documents **from the guides only** (`tympan guide`, `frisket guide`), then
  looked at every PNG and PDF. Sources and outputs: `evidence/trials/`.
- Ran `tympan check` on the project's own 56 figures: `evidence/gallery-check.tsv`.
- Counted the surface from `tympan schema figure|kit|plan`, `diagnostics.toml` and the Frisket
  grammar and crates: `evidence/surface/`.
- Read Collet's basis (`collet/docs/terminal-basis.md`, `tier-1-admission.md`, RFC-0007, 0008,
  0010) and its wiki (`tmp/collet-wiki/`).
- Proved a small core of the proposal in Lean 4.35 with the toolchain image: `lean/Forme.lean`.

All examples are invented (a bakery, a library).

---

## 2. What is being produced (question 1)

**Workplace readable content** is a finite, still artifact that a colleague reads in silence, to
decide or to act, without the author in the room. Four things define it.

### 2.1 The content

A **content** is a triple `C = (E, A, R)`:

- `E` is a finite set of **entities**. Each has a name and may have words (a label, a sentence, a
  paragraph). A statement in prose is an entity too.
- `A` is a set of **attributes**. An attribute is a partial function from entities to values of
  one type: nominal `N` (a class), ordinal `O` (a rank), quantitative `Q` (a number with a unit),
  time `T` (a date or an interval), or words.
- `R` is a set of **relations**. A relation is a finite set of pairs of entities with a stated
  **law**: `order` (a strict partial order), `tree` (each entity has at most one parent, no
  cycle), `set` (membership of entities in groups; groups may overlap), `graph` (any pairs).

This is a finite database in Codd's sense. The owner's nine relations are not nine generators:

| Named relation | In the model | Independent? |
|---|---|---|
| Sequence | a relation with law `order` | generator |
| Hierarchy | a relation with law `tree`; also a `set` family in which any two groups are nested or apart | generator, though a special case of both `set` and `graph` |
| Grouping | a relation with law `set` | generator |
| Correspondence | a relation with law `graph` | generator |
| Quantity | an attribute of type `Q` | generator |
| Comparison | one attribute over several entities; a table is entities by attributes | **derived**: it is a query, not content |
| Reference | the same entity named in two places | **derived**: identity of names |
| Emphasis | an attribute of type `O` (what to read first) | **derived**: one attribute |
| Change over time | two different things: an attribute of type `T` (content), and versions of the artifact (not content, section 6) | **conflated** |

Three things are missing from the list:

- **Argument.** Relations between statements: this because that, this but that, this for example.
  Rhetorical Structure Theory names about 25 of them (Mann and Thompson 1988). It is what prose
  conveys and a diagram cannot. In the model it is a `graph` over statement entities with a kind.
  A callout with `role = decision` is one such relation, written as a style.
- **Absence.** "No line from a to b" is a fact the reader takes from a picture. So what is not
  stated must not be shown (section 3, fidelity).
- **Status.** Who says it and how sure: draft, decided, measured, estimated. An attribute of type
  `N`, but one that every workplace document needs.

So the generators are three: **entity, attribute (of five types), relation (of four laws)**.

### 2.2 The medium

A **medium** is `m = (W, H, paged, s_min, live)`: the width, the height (unbounded for a scroll),
whether content is cut into frames of height `H`, the smallest type that can be read at the
distance of reading, and whether other people change the artifact while it is in use.

| Medium | W | H | paged | s_min | live |
|---|---|---|---|---|---|
| Page (A4, letter) | fixed | fixed | yes | about 7 pt | no |
| Slide (16:9) | fixed | fixed | one frame, never cut | about 14 pt | no |
| Screen (a web page, a README) | fixed | unbounded | no | about 11 px | no |
| Message (chat, a pull request) | narrow | unbounded | no | the host's | no |
| Live document (Docs, Slides) | the host's | the host's | the host's | the host's | **yes** |

A medium is not a kind of content. The same content should be shown in each. Today Frisket's
`kind = "deck"` is a different grammar from a document (`evidence/gate.tsv` G34).

### 2.3 The reader and the act of reading

The reader does not read from first to last. The reader **asks**. Reading is the evaluation of
queries on the artifact (after Larkin and Simon 1987: search, recognition, inference). Eight
query forms cover the content model:

| Query | Asks | Answered at a glance by |
|---|---|---|
| `lookup(e, a)` | what is `a` of `e`? | a table cell, a label |
| `compare(e, e', a)` | which is more? | a common scale, a shared column |
| `extreme(a)` | which is most? | length, position |
| `next(e, r)` | what follows `e`? | order of position, a line |
| `reach(e, e')` | is there a way from `e` to `e'`? | lines |
| `member(e, g)` | does `e` belong to `g`? | enclosure, colour |
| `where(name)` | where is this said? | a reference, a key |
| `first()` | what matters most? | size, weight, position |

**The artifact is correct** when each query gives the same answer on the drawing as on the
content. **It is good** when the queries the reader will ask are cheap. The first is checkable.
The second is a choice of encoding, and Bertin (1967), Cleveland and McGill (1984) and Mackinlay
(1986) rank the encodings.

### 2.4 What is out

1. Anything whose medium has a time axis: video, speech, animation as content. (A build of a
   slide in steps is a sequence of still frames and stays in.)
2. Anything the reader operates: filters, hover, forms, drill-down.
3. Pictures whose geometry is not derived from a finite structure and a look: photographs,
   illustration, maps of the earth, plans to scale, screen designs, hand drawing, 3D.
4. Typography as art: posters, brand layout, books with an index.
5. Computing the numbers. The content arrives finished. The tool maps values to positions and
   does no analysis.
6. Formulas beyond setting one formula as a unit of words.

---

## 3. What "complete" means (question 2)

### 3.1 Why not Turing completeness

Turing completeness says a language can compute every computable function. For an authoring
language that is a cost: whether a source terminates, fits its page or overflows cannot be decided
without running it, a diff cannot be reviewed without running both sides, and cost is unbounded.
TeX and Typst are Turing complete, and that is why neither can say "this will fit" before it
runs. **Frisket's choice is right.** The right place is a language that is *total and first
order*: no recursion, loops only over finite stated tables. Its checks are decidable in time
polynomial in the source.

Frisket's README then claims to be "typographically complete over the Boxes-and-Glue and Integer
Grid calculi". That sentence is not a property. No term language of boxes and glue is given, no
meaning of "complete over" is stated, and the author cannot write a box or glue at all.

### 3.2 The properties, stated so that they can be refuted

Symbols. `s` is a source. `[[s]]` is the content that `s` states. `ρ(s)` is the scene drawn from
`s` (a finite set of placed items). `δ` is the **reading function**: it takes a scene and returns
the content a careful reader takes from it, by fixed rules (inside means member; joined by a line
means related; left or above means earlier; longer means larger; same hue means same class).
`ok(s)` is the verdict of `check`.

| # | Property | Statement | Refuted by |
|---|---|---|---|
| P1 | **Relational completeness** | For every content `C` within the size limits there is a source `s` with `[[s]] = C` | one `C` that no source states |
| P2 | **Depiction completeness** | For every relation law and attribute type there is a view form that shows it with `δ(ρ(s)) = [[s]]` on that relation | a law with no faithful form |
| P3 | **Closure** | If `v` is a view, then `v` may stand wherever a leaf may, in every combinator | a pair (combinator, view) that is refused |
| P4 | **Fidelity** | `ok(s)` implies `δ(ρ(s)) = [[s]]`: nothing stated is lost, nothing unstated is shown | a source with `ok` whose drawing reads otherwise |
| P5 | **Decidable, total checking** | `check` returns for every input, in polynomial time, and its verdict is a function of source, kit and medium only | an input without a verdict, or two verdicts |
| P6 | **Canonical form** | There is `nf` with `nf(nf(s)) = nf(s)`, `[[nf(s)]] = [[s]]`, and `[[s]] = [[s']]` implies `nf(s) = nf(s')` | two normal sources with one meaning |
| P7 | **Locality** | (a) a change of one fact changes a bounded number of source lines; (b) an edit inside a subterm that keeps its size changes nothing outside it, and otherwise the items outside keep their order and their nesting | one fact that rewrites many lines; an edit that reorders strangers |
| P8 | **Commuting edits** | Edits to different names give the same source in either order | two edits whose order matters |
| P9 | **Composable verdicts** | A part is `ok` under stated assumptions (shown width, scale, ground). A whole that provides them need not check the part again; a whole that does not, fails | a whole that is `ok` with a part outside its assumptions |
| P10 | **Independent generators** | For every generator there is a gate task that needs it; every other form is sugar with a stated rewrite | a generator no task needs; a form with no rewrite |
| P11 | **Adequacy** | The share of the gate (section 10) that passes, within a stated budget of tokens read and written | a number |

P1 to P3 together are the analogue of "Turing complete" for this world: *everything in scope can
be said, shown, and nested*. P4 is the analogue of type soundness: *a passed check means
something*. P6 to P9 are what an agent needs and a person can do without (section 6).

P2 has a known limit, which the foundation must state and not hide: **enclosure cannot show every
family of sets.** Regions that are rectangles or convex shapes can show a family only if it can
be drawn as an Euler diagram, and not every family can. The honest form of P2 is therefore a
table of which visual relation is faithful for which law (section 5.3), in the manner of
Mackinlay's expressiveness criterion ("the facts and only the facts").

### 3.3 Tympan judged

| # | Verdict | Witness |
|---|---|---|
| P1 | **Fails** | A relation holds between boxes only. A line to a group, to a line or to a remark is S012; a remark on a remark is S012 (`trials/t06-edge-targets.toml`, `t07-callout.toml`). A list inside a box cannot be written |
| P2 | **Partly** | `graph` by lines: yes. `tree` and `order` by the grid: yes by hand. Overlapping `set`: accepted and drawn wrongly (`t02-zone.png`: the shared box reads as a member of one zone). Attributes of type `N` have no binding to meaning but an optional `[[key]]` |
| P3 | **Fails** | Four forms exclude each other (`docs/spec/figure.md:13-18`). A sequence in a diagram is S003 (`t04`), a timeline in a diagram is S003 (`t05`). A chart in a diagram works (`gate/mixed.toml`) |
| P4 | **Holds for lines, fails elsewhere** | Proved: a route starts and ends at its boxes and passes no stranger (`check_sound_start`, `_end`, `_through_box`). Not checked: a zone round a non-member is `ok` (`t12-zone-foreign.png`); a child set level with its parent is `ok` (`gate/org.png`); a step inserted in a flow is drawn after the last step and is `ok` (`t11-edit.png`) |
| P5 | **Holds** | Bounded input; `admit_total`, `check_total` proved for the kernel; the rest tested. Same bytes on two runs |
| P6 | **Fails** | No `fmt`. One edge has six notations (`[[edge]]`, a line of `edges`, an entry of a `to` list, `->` in a `table` row, `after`, a step). `eq/e1.toml` and `eq/e2.toml` give the same geometry from different sources. Eleven different keys make a box stand out and all are accepted with no stated meaning (`eq/m1.toml` to `m13.toml`). An edge's own default name, `a>b`, is refused when written as its `id` (S005, `eq/e3.toml`) |
| P7 | **(a) fails, (b) is measured but not held** | One inserted step rewrote both rows of `areas` and three other places (`t11-edit.toml`). The change report is excellent; the guide itself says "Edges are routed afresh on every run" |
| P8 | **Fails where order of writing is meaning** | The second edge between two boxes is named `a>b~2` by position; timeline items take rows "in the order written"; "the first line written decides" a table's level (`docs/spec/figure.md:249-250`) |
| P9 | **Fails** | See Frisket P9 |
| P10 | **Fails** | No core is named. 34 key names state arrangement, 24 style, 10 the medium or the engine (`evidence/surface/tympan-keys.tsv`) |

### 3.4 Frisket judged

| # | Verdict | Witness |
|---|---|---|
| P1 | **Holds for prose, fails at the edges** | Order, three levels of heading, tables, six kinds of reference. A term with its definition, an open or done item, an argument relation other than a callout role: none can be stated (`gate.tsv` G26, G27) |
| P2 | **Fails by backend** | A list with a second level is in the grammar. The PDF sets the inner item as a paragraph beginning with a hyphen; the Typst output nests it (`trials/fr/d01.pdf`, `d01.typ`). So there is no single `ρ` |
| P3 | **Fails** | A figure in a table cell is printed as the words of its directive (`gate/doc.pdf`). Nine slide templates, a closed list (S011). A deck and a document are different grammars (S010) |
| P4 | **Fails** | `ok` for: a footnote printed as "[one]"; "See Section 2" in a document with no section numbers; a formula set as typewriter text; a title slide with no title, made from the guide's own example; unknown attribute `frobnicate = 3` on a callout (`trials/fr/d01.pdf`, `d02.pdf`, `k02.pdf` page 1) |
| P5 | **Holds** | LL(2), bounded. But the text report gives no place for an error, only a code and a sentence |
| P6 | **Best of the two** | `frisket fmt` exists and `parse(fmt(ast)) = ast` is tested. Still two tables (pipe and `::: table`) and two decisions (`callout { role = decision }` and `::: decision`) |
| P7 | **Holds** | Line-oriented source |
| P8 | **Holds** | Blocks are an ordered list |
| P9 | **Fails** | A figure of 814 units is placed two-up on A4 at about 36 % (about 78 mm wide, measured on the page image). Its smallest type is then 3.2 pt. Frisket: `ok`, 0 warnings. Tympan knows: with `target = { width_mm = 78, min_pt = 6 }` written into the figure by hand, the same run fails with G011 (`gate/doc.pdf`, `gate/doc-target.md`). The width the whole gives is never passed to the part. On a slide, body type is about 20 pt and figure type about 6 pt (`k02.pdf` page 5). The `figure` directive also takes `scene_width` and `scene_height`: the author restates the figure's size |
| P10 | **Fails** | Eleven container kinds; `callout`, `decision`, `theorem`, `lemma`, `proof`, `card` are one generator (a frame with a role) |

---

## 4. Surface area (question 3)

### 4.1 Counts

`evidence/surface/summary.txt` has the full table.

| | Tympan | Frisket |
|---|---|---|
| Key names an author may write | 128 (249 places) | 11 front matter, about 17 attribute keys |
| Enumerated values | 64 | 9 templates, 11 container kinds, 6 reference kinds, 3 kits, 4 pages |
| Small grammars inside strings | 12 | 1 (the attribute list) |
| Forms that exclude each other | 4 | 2 (document, deck) |
| Commands, options | 11, 21 | 8, about 10 |
| Diagnostic codes | 125 | 45 |
| Further formats | kit 99 names, plan 88 names, report 16 sections | 6 outputs, patch and snapshot JSON |
| Guide | 60,619 bytes in 10 topics | 4,541 bytes in 2 |

In all, an agent that uses both tools fully faces about **500 named things**, before kits.

### 4.2 Classification of Tympan's 128 key names

My classification, one row per key in `evidence/surface/tympan-keys.tsv`.

| Class | Count | Examples | Judgement |
|---|---|---|---|
| Content: what is said | 55 | `box`, `from`, `to`, `label`, `over`, `series`, `spans`, `after` | The generators are here, with repeats |
| Arrangement: where it goes | 34 | `areas`, `columns`, `gap`, `align`, `offset`, `lane`, `from_port`, `via`, `label_at` | Choices. They belong to the solver, with a few pins for the author |
| Style: how it looks | 24 | `color`, `role`, `surface`, `accent`, `border`, `shape`, `symbol`, `heading_mode` | Channels with no stated meaning |
| Medium or engine | 10 | `target`, `width_px`, `min_pt`, `wrap`, `reveal`, `separator`, `max` | Leaks |
| Reuse | 5 | `imports`, `preset`, `use`, `component`, `params` | Sugar; fine if it stays without recursion |

**Redundant** (several ways, section 3.3 P6): six notations for an edge; eleven ways to make a
box stand out; eight ways to set words beside a thing (`note`, `footer`, `subtitle`, a text box,
a callout, three edge labels, a chart mark's note, `note over`); eight ways to group (container,
zone, `slots`, `table`, colour with a key, a lane, a timeline lane, chart `by`); four tables;
`symbol = "queue"` and `shape = "queue"`; `[[key]]` and `[key]`; three rules for a default label
(`docs/spec/figure.md:139-141`, `:621-623`).

**Leaks of the implementation**: `lane = "row:1"` (the index of a gap), `label_at = 2` (the index
of a leg of a route the author did not draw), `via` in canvas units, item paths such as
`c.y[2]` and `chart.c.series[0].column` in `[[allow]]`, `--width`, `--scale`, `--upscale`,
`--snap-width`, `clamped_from`, sizes as multiples of 0.125, Frisket's `scene_width`.

**Arbitrary**: nine hues, five symbols, twelve shapes, thirteen heads, five surfaces, nine
heading places; limits of 8 series, 16 lines, 32 lifelines, 60 rows, 4 levels of group in a
sequence; 41 reading rules with limits such as "80 % empty" and "2:1".

**Unreachable from the guide**: `zone` and `callout` do not occur in any guide topic (0 matches in
`docs/guide.md` and `docs/guide/*.md`). `slots` and `edges` are named without their grammar. In
Frisket the guide omits `::: table`, `figure-grid`, `card-grid`, `slot`, `asset`, `divider`,
`theorem`, footnotes, citations and half the attribute keys. A surface an agent cannot find is
cost without reach.

### 4.3 What an agent must read

- **Tympan.** The first topic is 18,087 bytes, about 4,500 tokens. With it alone I wrote a flow
  with a decision and a way back in two commands (`t10`). For a zone or a callout the agent must
  read `docs/spec/figure.md` (43.7 KB), where each has two lines and no example.
- **Frisket.** 2,704 bytes. My first document needed three rounds to `ok`, and the `ok` document
  had three defects that only the PDF shows (`trials/fr/d01.pdf`).
- **Reports.** JSON is the default and is 8.0 times the size of the source over the 56 figures;
  the text report is 1.4 times.

### 4.4 The smallest surface with the same reach

The foundation of section 5 needs about **100 named things** where today there are about 500: six
block forms, six combinators, three fact forms, six marks, five channels, four media, six
commands, six classes of error with perhaps thirty codes, and a kit. This is a design target and
not a measurement. Section 7 shows four artifacts at 37 % to 64 % of today's tokens.

---

## 4b. What Collet's foundation teaches

**What makes it work.**

1. Completeness is stated **relative to a written catalogue** of tasks, so it is a number that
   moves, not a slogan (RFC-0007 §3.5).
2. The things that pass between tools have **types** (carriers), so a chain can be checked.
3. The **positions** come from a fact outside the design (what a process can observe), which
   gives an argument for a lower bound.
4. The **closures** C1, C2 and C5 are constraints a witness either meets or does not.
5. An **admission charter**: a new tool must name the tasks it moves from failing to passing.
6. The basis **audited itself** and found 8 of 26 tasks failing. That honesty is the real asset.

**Where it is weaker than it looks.**

1. The gate does not exist yet. `docs/basis/tools.toml`, `tasks.toml` and `tests/basis.rs` are
   named in the present tense and are not in the repository (milestone M7).
2. The catalogue has 26 tasks, written by the author of the tools.
3. "Structurally minimal" is not a theorem. Three positions and four tools; the count of tools is
   packaging.
4. The carriers grew from four to eight in one audit. They describe the tools; they are not
   derived.
5. The bound `k ≤ 3` is arbitrary, and whether `jq` counts was a decision.
6. C3 (latency) and C4 (coherence) are not checkable by a type check.
7. The Lean proofs are of components (diff, draw, index), not of the basis.

**What should differ here.** Collet composes tools in a pipe; the consumer is a program. We
compose content in space; the consumer is an eye. So the analogue of a typed pipe is the
**interface of a view** (its size, its anchors, its assumptions). The analogue of the positions is
the short list of **visual relations the eye groups by** (section 5.3). The analogue of the
reachability gate is a gate over (content, medium, queries) with a budget of tokens (section 10).
And unlike Collet's, part of this foundation is worth proving, because the objects are geometry.

---

## 5. The foundation (question 4)

Working name: **Forme**. In letterpress the forme is the type and the blocks locked together,
ready for the press. It is the thing the tympan and the frisket both serve. The name is a
placeholder.

### 5.1 Three layers, four functions

```
content  C = (E, A, R)        what is said           medium-free; a finite database
   |  show                    which relation is shown by which visual relation
view     V                    a term of the algebra  what the author writes when the default is not wanted
   |  layout                  measure bottom-up, place top-down, break, route
scene    S                    placed ink             integer rectangles, strokes, curves, glyph runs
```

| Function | Type | Nature |
|---|---|---|
| `show` | content → view | a default by the law of each relation, or stated by the author |
| `layout` | view × medium × kit → scene | **chosen**: a deterministic solver, not proved |
| `check` | scene × view × medium → verdict | **checked**: a proved kernel |
| `read` (δ) | scene → content | the inverse of `show` then `layout`; a command, and the statement of fidelity |

The source holds content, optional view terms, and **pins** (relations the author requires of the
arrangement). It never holds a derived layout.

### 5.2 The view algebra

Three leaves and six combinators. Each combinator shows one kind of relation by one visual
relation. `?` and `for` are the only control.

```
V ::= text(words)                  leaf: a run of words with inline marks
    | mark(kind)                   leaf: a box, a dot, a bar, a symbol
    | image(file)                  leaf: a raster, with its size
    | seq(axis, V, ..., V)         order            -> position along an axis; may break into lines or frames
    | nest(frame, V)               membership, tree -> enclosure, with padding
    | link(a, b, words?)           graph            -> a line between two anchors; an anchor is any placed view
    | scale(attr -> axis, marks)   Q, T, O          -> position or length on a common scale
    | over(V, V)                   remark, region   -> layering; a region behind a set of views
    | style(V, channel = attr)     N, O             -> hue, weight, shape; the key is derived, never written
    | V ? V                        the first alternative that fits the medium
    | for row in table: V          a view for each row of a stated finite table
```

Derived, each with a stated rewrite: `grid` is a `seq` of `seq`s whose tracks are shared; a
`table` is a `grid` of `text`; a list is a `grid` of marker and body; a `row` of a slide is a
`seq`. The language is total: no recursion, no arithmetic beyond a scale, `for` only over a table
that is written out. Checking is decidable in polynomial time (P5).

**Composition** is two things. *Substitution*: any view stands where a leaf stands (P3). *Sharing*:
one placed view may be an end of several links, a member of several regions and a row of a scale
at once. So a scene is a tree (by `nest` and `seq`) with relations across it, which is the
compound graph of Bluefish. Today's tools have substitution in a few fixed places and sharing only
for boxes.

**The interface of a view** is all that a parent may use: its size as a function of the width
offered, its anchors, and its assumptions (the least scale at which its type is still readable,
the ground it expects). Everything else is private. Law L2 depends on this.

### 5.3 Which visual relation is faithful for which law

The basis of visual relations is Engelhardt's list of object-to-object relations (spatial
clustering, separation, lineup, linking, containment, superimposition) and object-to-space
relations (a metric axis). It agrees with what perception groups by: proximity, alignment,
connection, common region, similarity.

| Shown by | `order` | `tree` | `set` | `graph` | `Q` | `T` | `O` | `N` |
|---|---|---|---|---|---|---|---|---|
| `seq` (position in a line) | total orders only | by indent, weakly | no | no | no | no | yes | no |
| `nest` (enclosure) | no | **yes** | only families that nest or are apart; overlap needs `over` and a check | no | no | no | no | yes |
| `link` (a line) | yes (partial orders too) | yes | weakly | **yes** | no | no | no | no |
| `scale` (position, length) | yes | no | no | no | **yes** | **yes** | yes | yes (a band each) |
| `style` (hue, weight) | no | no | yes, up to about 8 | no | weakly | no | by lightness | **yes**, up to about 8 |
| `over` (a region behind) | no | no | yes, if no stranger falls inside | no | no | no | no | no |

Every law and type has a faithful column entry, so P2 can hold. No single row covers all columns,
so no tool with one visual relation is complete: boxes and lines alone cannot show a quantity; a
table alone cannot show reachability. **This table, not a competitor's feature list, is what
"coverage" should mean.** The default of `show` picks the best faithful entry for the reader's
queries, in the manner of Mackinlay.

### 5.4 The laws

Proved means compiled in `lean/Forme.lean` for the fragment of leaves, `seq` on two axes and
`nest`, at integer coordinates, with Lean's standard axioms only (`lean/build.log`).

**L1. Measuring is a homomorphism, and `seq` is associative.**
`width(seq_x(a, b)) = width(a) + gap + width(b)`, `height(seq_x(a, b)) = max(height(a), height(b))`,
and `seq_x(seq_x(a, b), c)` and `seq_x(a, seq_x(b, c))` have the same size and the same placement.
So a flat row is a canonical form. *Proved*: `beside_assoc_size`, `beside_assoc_place`.

**L2. Layout is a fold: locality.** If `t` and `t'` have the same interface, then for every
context `c` the placements of `c[t]` and `c[t']` are equal outside the hole, and the hole starts
at the same point. *Proved for sizes*: `local_edit`. And placing is equivariant under translation,
`place(v, x + dx, y + dy) = shift(dx, dy)(place(v, x, y))`, so when the interface does change, a
sibling moves as a rigid whole or not at all. *Proved*: `place_shift`.

**L3. No overlap that was not stated.** For views of leaves, `seq` and `nest` with gaps and
padding at least zero, any two placed items are disjoint, or one is a frame that holds the other.
*Proved*: `laminar`, from `place_inside`. Consequence: in this fragment Tympan's G001 to G003
cannot occur. The checker is needed exactly where the algebra permits a collision: words in a
fixed size, links, labels of links, marks on a scale, overlays, offsets.

**L4. Fidelity**, one clause for each combinator. Together they are `δ(ρ(s)) = [[s]]`.

| Combinator | Clause | Standing |
|---|---|---|
| `nest` | `x` lies inside frame `f` exactly when `x` is a member of `f` | *Proved here* for the fragment (`frame_holds`, `outsider_disjoint_beside`, `_above`) |
| `over` (a region) | the same, for a region round views that are not neighbours | A check. The predicate exists and is proved in Tympan (`soft_backdrop_foreign_disjoint`, `crates/tympan-kernel/src/zone.rs:80`) but is called only to dock the key (`crates/tympan-layout/src/key_dock.rs:429`) |
| `seq` | `x` is before `y` on the axis exactly when it is before `y` in the list | by construction; not proved here |
| `link` | the line touches `a` and `b` and comes within the gap of nothing else | **Proved in Tympan today** (`check_sound_start`, `_end`, `_through_box`) |
| `scale` | for `Q`: `pos(v) = α·v + β`, `α ≠ 0`; a length is proportional only if the axis holds zero; for `O`, `T`: monotone | Tympan: G015 and exact integer positions, tested |
| `style` | equal channel value exactly when equal attribute value; different values differ by at least the kit's threshold | Tympan: W008, W011, A002, tested |
| remark | the remark is nearer to its subject than to any other thing | Tympan: `check_anchored_caption`, proved |

**L5. Verdicts compose.** A part carries `(t, g)`: its smallest type in its own units and the
ground it was judged on. A whole that places the part at scale `k` in medium `m` is `ok` only if
`k · t ≥ s_min(m)` and its ground is `g`. This is one inequality. Tympan has it proved as
`print_size_exact` (`em · width_mm · 720 ≥ min_pt · canvas · 254`). It is never called with the
width at which Frisket places the figure.

**L6. Determinism.** `layout` is a function of source, kit and medium. Tympan's hard rule 5.

**L7. Canonical form.** As P6. Frisket's `fmt` is the model.

**L8. Patches commute.** A source is a map from names to declarations. Two patches that set or
remove different names commute. *Proved*: `patch_commute`. This requires that order of writing
is never meaning, except inside a `seq`, where order *is* the content.

**L9. Write-back is a lens.** Every command that changes the source (`fix`, `arrange`, a sync from
a live document) has a `get` (layout) and a `put` and obeys GetPut and PutGet. `arrange` today
breaks the spirit of it: it writes a whole derived grid, after which the source no longer says
which cells the author meant. The next edit shows the cost (`trials/t11-edit.png`).

### 5.5 What is checked and what is chosen

| Checked: a law, proved, blocks | Chosen: a cost, minimised, never blocks |
|---|---|
| fit in the medium: canvas, frame, slot | line breaks, page breaks |
| disjointness where the algebra permits collision | sizes of tracks and gaps |
| fidelity L4 | order of siblings where the content gives none |
| legibility: type at the shown scale, contrast | routes, ports, places of labels |
| references resolve; nothing is accepted and ignored | which alternative of `a ? b` |

Today's 41 reading rules belong in the right column. They are the **objective** of the solver:
crossings, bends, detours, lines against the flow, hollow boxes, ragged rows. The report gives one
score and its three largest terms. **A finding the tool cannot cure is not a diagnostic.** 166 of
173 warnings on the project's own figures say "No cure was found": the tool is reporting the
limits of its own solver to an author who can do nothing with them.

### 5.6 The instances

| Artifact | Term |
|---|---|
| Paragraph | `seq_x` of words, broken into a `seq_y` of lines; the break is chosen (Knuth and Plass) |
| Page | `seq_y` of blocks, cut into frames of height `H` |
| List | a `grid` of marker and body; a second level is a `nest` |
| Heading | the label of a `nest` round its section, shown by `style` |
| Table | a `grid` of `text`; its header row is a `scale` of type `N` |
| Callout, card, decision | `nest` with `style(role)`; the role is an argument relation |
| Box diagram | `nest`, `seq` or `grid`, `link` |
| Swimlanes | a `grid` of lane by step, with `link` |
| Sequence diagram | `scale(x: actor N, y: step O)` with `link` marks; an activation bar is a span from a call to its reply |
| Timeline, Gantt chart | `scale(x: T, y: lane N)` with span marks and `link` |
| Chart | `scale` with marks; small multiples are a `grid` of it |
| Record card, entity-relation | `nest` of a `grid`, with `link` at row anchors |
| Key | derived from the `style` bindings; a `grid` of swatch and name; never written |
| Zone | `nest` when the members are neighbours; else `over`, with L4 checked |
| Slide | a `nest` of fixed size round a `grid` of slots; a template is a named grid in the kit |
| Deck | a `seq` of frames; a build is a `seq` of frames over one layout |
| Figure with caption | `nest(seq_y(figure, words))` |
| Footnote, citation | a reference, and a `seq` in the foot of the frame |

The claim "a sequence diagram and a timeline are `scale` instances" is a hypothesis until it is
done (experiment E4). An activation bar needs a join of a call with its reply; that is first
order, but it must be shown.

### 5.7 Prior work: taken and new

Citations marked **(v)** were checked by a web search today; **(m)** are from memory.

| Source | Taken | Not taken |
|---|---|---|
| TeX: Knuth, *The TeXbook*, 1984 (m); Knuth and Plass, "Breaking paragraphs into lines", 1981 (m) | boxes with a natural size and glue; measure, then place; breaking as a least-cost path; badness as a number | macros: Turing complete |
| Pretty printing: Oppen 1980 (m); Hughes 1995 (m); Wadler, "A prettier printer" (m); Bernardy 2017 (m); Porncharoenwase, Pombrio, Torlak, "A Pretty Expressive Printer", OOPSLA 2023 (v) | a document algebra with laws; choice between layouts by the width (`a ? b`); an explicit cost; the last one proves optimality in Lean | text only |
| Cassowary: Badros, Borning, Stuckey 2001 (m). VPSC: Dwyer, Marriott, Stuckey 2005 (m) | separation constraints for pins and alignment. Tympan has a 1D separation solver already (P35) | general constraints as the author's language: not local, not reviewable |
| Wilkinson, *The Grammar of Graphics*, 1999 (m); Satyanarayan, Moritz, Wongsuphasawat, Heer, "Vega-Lite", TVCG 23(1), 2017 (v) | data, scale, mark, channel; facets; an algebra that composes views | data transforms; interaction |
| Bertin 1967 (m); Cleveland and McGill 1984 (m); Mackinlay, "Automating the design of graphical presentations of relational information", TOG 5(2), 1986 (v) | expressiveness, "the facts and only the facts", as law L4; effectiveness as the default of `show` | |
| Engelhardt, *The Language of Graphics*, thesis, Amsterdam, 2002 (v) | the basis of section 5.3 | it gives no rules; here each relation gets a check |
| Pollock, Mei, Huang, Evans, Jackson, Satyanarayan, "Bluefish", UIST 2024 (v) | relations as the unit; a mark shared by several relations; the compound scene graph | no check; a library in a general language |
| Ye et al., "Penrose", TOG 39(4), 2020 (v) | content, instance and look as three texts | numerical optimisation: not deterministic, not checkable |
| Yorgey, "Monoids: theme and variations", Haskell 2012 (v), the `diagrams` library | composition as a monoid; the envelope as the interface of a part | a host language that is Turing complete |
| Pandoc (m) | the tree of blocks and inlines; many writers from one tree | writers that promise nothing |
| Typst: Mädje, thesis, 2022 (m) | one language for prose, tables and figures | scripting |
| D2 (m) | `a -> b: label` and nesting, which agents already know | a free choice of layout engine |
| CSS Grid (m) | `grid-template-areas`: Tympan's `areas`, kept as a notation for a small stated grid | the cascade |
| Mann and Thompson, "Rhetorical Structure Theory", 1988 (m) | relations between statements as content | the full list of relations |
| Foster, Greenwald, Moore, Pierce, Schmitt, "Combinators for bidirectional tree transformations" (paper and laws v; venue TOPLAS 2007 m) | GetPut and PutGet as law L9 | |
| Misue, Eades, Lai, Sugiyama, "Layout adjustment and the mental map", JVLC 6(2), 1995 (v) | keep the order of unchanged items on each axis: P7(b) | |
| Larkin and Simon 1987 (m) | reading as search, recognition and inference: the queries of section 2.3 | |
| McConnell, Mehlhorn, Näher, Schweitzer, "Certifying algorithms", 2011 (m) | an unproved solver with a proved checker: Tympan's architecture | |
| Category theory | one sentence: views are terms of an operad, layout is an algebra of it (a fold), and fidelity says that a square commutes. I use nothing else and claim no theorem from it | |

**New, to my knowledge.** No ingredient is new. Five combinations are, as far as I can tell:

1. Fidelity as a geometric check in both directions, proved, with the reading function as its
   executable inverse.
2. Verdicts that compose across figure, page and slide through stated assumptions.
3. Completeness as a gate over (content, medium, queries) with a budget of tokens.
4. Edit laws (locality, commuting patches, canonical form) as part of the foundation.
5. One algebra and one kernel for prose and for diagrams.

I did not search for prior systems that do 1 or 2; treat "new" as unverified.

### 5.8 The proved core

`lean/Forme.lean`, 367 lines, Lean 4.35, no Mathlib, exit status 0, axioms `propext`,
`Classical.choice`, `Quot.sound` only.

| Theorem | Says |
|---|---|
| `place_inside` | every placed item is inside the rectangle its view was given |
| `outsider_disjoint_beside`, `_above` | an item of one branch is disjoint from every item of the other |
| `frame_holds` | every item of a frame's body is inside the frame |
| `laminar` | any two placed items are disjoint, or one is a frame that holds the other |
| `place_shift` | placing is equivariant under translation |
| `local_edit` | replacing a subtree by one of the same size changes nothing outside it |
| `beside_assoc_size`, `beside_assoc_place` | `seq` is associative |
| `patch_commute` | patches on different names commute |

It does not model text, breaking, links, scales, overlays or alignment other than top and left.
It is evidence that the laws are the right shape and cheap, not a kernel.

---

## 6. Agents in particular (question 5)

The first line of Tympan's guide is: "`ok` is not the same as good: **open the PNG** before you
publish." That line is the gap this section is about.

| Need | Why it is an agent's need | In the foundation as |
|---|---|---|
| Few tokens to read | The guide is paid for in every session | P10, P11: a first correct artifact within 1,500 tokens of guide; notation near what agents know (`a -> b: label`, pipe tables, Markdown) |
| Few tokens to write | Output is the slow part | Content only; arrangement is derived; data is stated once and shown many times |
| Few tokens of report | Paid in every round | Text by default (JSON is 8.0 times the source today); errors first; one score, not 41 codes |
| No eyes | Looking is costly and weak at small geometry | P4, and `read` as a command. `ok` must mean "you need not look" |
| Edits by patch | An agent rewrites lines, it does not drag | P7, L2; a source that is a map from names to facts |
| Several agents | Work is split | P8, L8 |
| Repair | An agent cannot nudge until it looks right | Every error has a place and a tried fix (Tympan has this; Frisket's text report has neither) |
| Determinism | Retries, caches, review | L6 |
| A diff a person can approve | A person signs off | P6; a change report in terms of content (`--before` today) |
| No hidden state | Calls are stateless | Commands are functions; those that write obey L9 |
| Honest refusal | An agent believes `ok` | Nothing is accepted and ignored. Today: `heading` on a zone (tympan#453), `frobnicate = 3` on a callout, a directive printed as words in a cell |
| A draft to look at | A failed run writes nothing today | Keep that default; add an explicit draft output that is marked as failed |

Two things follow that are not in either tool:

- **`read` is the agent's eyes.** Tympan's `reading` is the right idea and is incomplete: it names
  no zone (`trials/t02-zone.toml`), drops the row an edge starts from (`t09-slots.toml`), and for
  a scatter chart says "series: value; x: 2 to 8" and names no point (`gate/quad.toml`). Frisket's
  names no list and no paragraph. A reading that omits what is drawn cannot stand in for a look.
- **Data once.** Today a table in a document and a chart of the same numbers are two sources in
  two languages (`examples/B-compare/today.md`, `today-bars.toml`). An agent that updates one and
  not the other publishes a contradiction and both runs are `ok`.

---

## 7. Four artifacts, today and proposed

**There is no implementation of the proposed notation.** The files show size and shape only;
nothing was rendered from them. Every `today` file was run and is `ok`. A token here is a run of
letters, digits and underscores, or one other non-space character.

The notation in one screen (a sketch, not a specification):

```
document = [ front ] { block }
block    = heading | paragraph | list | table | figure | frame
table    = [ "table" name ] pipe-table                    a named finite relation
figure   = "```" form [ name ] [ title ] [ "from" table ] { fact | option } "```"
form     = "graph" | "plot"                               others are definitions in the kit
fact     = name { arrow name } [ ":" words ]              a link:    inbox -> triage: yes
         | name "=" title [ "{" role "}" ]                an entity: triage = "Known issue?" {decision}
         | name "{" name { name } "}"                     a group:   studio { throw kiln }
         | mark { channel ":" column }                    a mark:    bar x: oven y: loaves
option   = "alt:" words | pin
pin      = name ( "before" | "above" | "beside" ) name    what the author requires of the arrangement
frame    = ":::" kind [ title ] { block } ":::"           kind = slide | row | col | note | ...
```

| Artifact | Today | Proposed | Tokens, proposed / today |
|---|---|---|---|
| A. A flow with a decision and a way back | 1 file, 620 bytes, 36 lines, 193 tokens | 1 file, 291 bytes, 10 lines, 71 tokens | 37 % |
| B. A page: a table and a bar chart of the same data | 2 files, 697 bytes, 24 lines, 246 tokens | 1 file, 506 bytes, 16 lines, 154 tokens | 63 % |
| C. A slide: three points beside a figure | 2 files, 967 bytes, 49 lines, 291 tokens | 1 file, 474 bytes, 21 lines, 124 tokens | 43 % |
| D. A plan with dates and dependencies | 1 file, 542 bytes, 12 lines, 207 tokens | 1 file, 497 bytes, 11 lines, 132 tokens | 64 % |

Files: `examples/*/today.*`, `examples/*/proposed.forme`, `examples/counts.tsv`.

**A, today** (`examples/A-flow/today.toml`, in part):

```toml
[figure]
areas = """
  inbox  triage  answer    close
  inbox  triage  escalate  engineer
"""
title = "A support request"
[box.inbox]
[box.triage]
shape = "diamond"
label = "Known issue?"
[[edge]]
from = "triage"
to = "answer"
label = "yes"
# ... five more edge tables
```

**A, proposed** (`examples/A-flow/proposed.forme`, whole):

````
```graph support "A support request"
alt: A request is triaged, then answered or escalated; escalations return to triage.
inbox -> triage
triage -> answer: yes
triage -> escalate: no
answer -> close
escalate -> engineer
engineer -> triage: new article
triage = "Known issue?" {decision}
```
````

**B, proposed** (whole). The data is written once and shown twice:

````
table ovens
| oven  | price | loaves | heat_up |
| ---   | ---:  | ---:   | ---:    |
| Deck  | 4,200 | 24     | 45 min  |
| Rack  | 9,800 | 96     | 20 min  |
| Stone | 2,100 | 8      | 90 min  |

```plot loaves "Loaves per load" from ovens
alt: The rack oven bakes 96 loaves a load, the deck oven 24 and the stone oven 8.
bar x: oven y: loaves
```
````

**C, proposed.** The figure stands in the slide's row. No second file, no template name, no
`scene_width`. The check passes the slot's width down, so 6 pt type on a slide is an error (L5).

**D, proposed.** The plan is a table. The same table is a Gantt chart under `plot` with a span
mark, and would be a plain table with no figure block at all. D saves least: Tympan's timeline is
already close to a table of facts.

What the counts do not show: A's 620 bytes include a stored grid that the next edit must rewrite
by hand or by `arrange` (`trials/t11-edit.toml`). The proposed source for that edit is one changed
line and one new line.

---

## 8. What the proofs are worth

| Proofs | What they establish | Worth |
|---|---|---|
| **Tympan kernel**: 53 recorded claims, 788 audited theorems, 27,643 lines of Lean over the translated Rust | For an admitted scene, `check` returns; it reports every violation of G001 to G009 and G013 and nothing false, with exact amounts; snapping keeps order and separation; tracks tile; curves are bounded soundly | **High, and independent of the surface.** The kernel sees rectangles, strokes and curves. It would check a page or a slide as well as a figure |
| The same, limits | The scene is what the stages hand over. That the scene is what is drawn is tested, not proved (`docs/spec/kernel.md` says so plainly). The kernel is 6,063 of 124,343 lines: 4.9 %. Nothing is proved about meaning. One fidelity predicate is proved and not used for its purpose (L4, `over`) | State these on the README beside "proved" |
| **Frisket kernel**: 38 claims, 39 audited theorems, 2,307 lines of Lean | Each theorem is `f x ⦃ b => (b = true ↔ <the body of f>) ⦄` for one predicate or unit conversion over a few integers: `line_fits_measure_spec`, `widow_orphan_ok_spec`, `patch_length_delta_ok_spec`, and 35 more (`proofs/Proofs/Kernel.lean:187`, `Patch.lean`, `Slide.lean`) | **Low.** They show that each comparison is that comparison and does not overflow. No theorem quantifies over a list: the words `List`, `Slice` and `Array` do not occur in `proofs/Proofs/`. The three kernel functions that take a slice (`heading_levels_valid`, `spans_ordered`, `table_columns_fit`) have no theorem, though `docs/spec/kernel.md` lists "table column fit" and "byte-span partition" as proved |
| The same, limits | `widow_orphan_ok` is called as `!widow_orphan_ok(...) \|\| true` (`crates/frisket-layout/src/lib.rs:282`): its value is thrown away. The README says "a Lean-4 proof of zero overfull lines", "UTF-16 `batchUpdate` replay equivalence" and "translation-validated". None of these is a theorem in the repository | Reword the README now. This is the same fault as a report that says `ok` for what was not checked |
| Alloy and TLA+ models in both | Not run by me. They are bounded models of a batch tool | Unknown. Ask of each: which defect did it catch? Drop those with no answer |

**The better use of the proof effort in Frisket** is to have none of its own. A page is a scene:
blocks are boxes, lines of words are labels in slots, a slide slot is a parent. Hand that scene to
the Tympan kernel and G002, G003, G004 and G005 give, with proofs that already exist, "no line
leaves its measure", "no two blocks overlap" and "nothing leaves the slide". That is a real
document-level theorem at the cost of an adapter.

---

## 9. The verdict in detail (question 6)

### 9.1 Tympan

| Part | Verdict | Reason |
|---|---|---|
| `tympan-kernel`, `proofs/` | Keep; extend | Section 8. Add L4 for `nest`, `over`, `seq`, `scale`. Wire `soft_backdrop_foreign_disjoint` to zones first: it closes `t12` |
| `tympan-text`, `tympan-kit`, `tympan-export` | Keep | Measured text, the look, snapping and contrast are the hard-won quality, and they are surface-free |
| `tympan-layout` (router, ports, trunks, labels) | Keep as the `link` combinator | Generalise an end from "a box" to "any placed view" (P1, P3) |
| `tympan-source`, `docs/spec/figure.md`, the schema | Restart | P1, P3, P6, P10 fail by design, not by defect. Write a converter for the gallery |
| `areas` as the stored truth | Reshape | Keep `areas` as an optional stated grid. Default: derive. Store pins as relations |
| `tympan-arrange` | Reshape into the default layout | It works for flows (`t10`). It breaks trees (`gate/org.png`) and inserts badly (`t11`). Both are L4 clauses it does not know |
| `tympan-chart`, `tympan-sequence`, timelines | Reshape into `scale` | Then a sequence, a timeline and a chart stand in any slot and take links |
| 41 `W` rules, `docs/spec/reading.md` | Reshape into the objective | Section 5.5. Keep the measurements; drop them as diagnostics |
| `check --before`, `reading`, tried fixes | Keep; complete `reading` into `read` | The best ideas in the project |
| `fix` | Keep | Make it a lens (L9) |
| `md` | Drop | A document is native |
| `plan` (a drawing plan for another app) | Drop | 200 key places for a draft side feature with no gate task |
| `mcp` | Keep, thin | |
| GIF, `reveal` | Keep as a `seq` of frames | Slides need builds |

### 9.2 Frisket

| Part | Verdict | Reason |
|---|---|---|
| Strict Markdown, LL(2), no raw HTML, `fmt` | Keep; promote | It becomes the host of every block, figures included |
| Knuth–Plass, pagination, PDF, kits | Keep | The pages read well (`trials/fr/d02.pdf`) |
| `frisket-kernel`, `proofs/` | Restart as an adapter to the shared kernel | Section 8 |
| Nine slide templates | Reshape | A template is a named `grid` in the kit; an author may write a grid (G33) |
| `kind = "deck"` as a second grammar | Reshape | The medium is a setting, not a grammar (G34) |
| Typst emitter | Drop | It nests a list the PDF flattens, prints a footnote's name as its text, and uses another design (`trials/fr/d01.typ`). Two renderers that disagree halve trust in both |
| DOCX, PPTX | Keep, declared lossy | Word reflows. State for each exporter which laws survive: structure yes, fit no |
| Google Docs and Slides sync, Apps Script | Split off, or stop | It is the live medium: a different problem (lenses, concurrent edits) with a 315-line RFC of its own. I could not test it |
| The guide | Rewrite with the grammar | It names about half of what the grammar accepts |

### 9.3 The tools the foundation says should exist

1. **One engine**: kernel, scene, algebra, kit, text. A library.
2. **One notation and one command line** over it: `check`, `render`, `fix`, `fmt`, `read`,
   `guide`. A figure is a document of one block. The names Tympan and Frisket can stay as two
   doors (figure out, page or deck out). There must not be two grammars, two kernels, two kits,
   two catalogues of codes and two guides.
3. **`read`** as a public command: the reading function δ on any artifact the engine made.
4. **A sync tool for live documents**, separate, only when a gate task demands it.
5. **Should not exist**: `plan`; the Typst emitter; `arrange` and `md` as commands; separate
   languages for sequences, timelines and charts; an Apps Script generator inside the core.
6. **An admission rule**, as Collet has: a new key, form or code names the gate task it moves
   from failing to passing, and the generator it cannot be rewritten into.

---

## 10. The reachability gate (question 7, first half)

`evidence/gate.tsv`: 37 tasks. Each is (what must be conveyed, the relations, the medium). A task
passes when a source written from the guide is `ok` **and** the drawing, looked at, answers the
reader's queries correctly. 35 were run; one was read from the docs; one could not be run.

| Result today | Count | Tasks |
|---|---|---|
| Pass | 12 | G01, G06, G07, G08, G09, G11, G12, G13, G19, G30, G32, G35 |
| Partial | 3 | G10, G14, G37 |
| **Fail, and the tool said `ok`** | **13** | G02, G03, G04, G05, G20, G21, G23, G24, G25, G26, G28, G29, G31 |
| Fail, refused with an error | 7 | G15, G16, G17, G18, G22, G33, G34 |
| Refused by design | 1 | G27 |
| Not verified | 1 | G36 |

The 12 passes are the centre of each tool: a flow, swimlanes, a sequence, a plan, a chart, a
state machine, a record diagram, a decision record, a slide of numbers. The 13 silent failures are
all cases of P4 or P9. The 7 refusals are all cases of P1 or P3.

**Caveat.** I wrote the catalogue, I chose several tasks because they lie at the edge, and I was
the only reader. It is not a sample of real work. Its use is as a fixed list that a change must
not make worse, and as Collet's is meant to be, a number that moves.

As a test file the gate needs, for each task: the content as tables, the medium, the queries with
their answers, a source, and a budget (tokens of guide read, tokens written, rounds). It passes
when `check` is `ok` and `read` answers every query. That last step replaces my eyes, and it is
why `read` must exist first.

---

## 11. How this could be wrong (question 7, second half)

### 11.1 The strongest arguments against the proposal

1. **Agents already write D2, Mermaid, HTML and SVG well.** A new notation has no prior. The
   tokens saved in the source may be lost in the guide and in errors.
2. **Arrangement is content.** A good diagram's layout carries meaning that no relation states:
   left to right is time, top to bottom is abstraction. "The author states the arrangement" was
   the founding decision (D2, D-stop) and the gallery was judged better than D2 on it. Deriving
   by default may give back that advantage.
3. **Fidelity checks may cry wolf.** The reading rules already do. A containment rule that fires
   on every tight layout would be the 42nd warning.
4. **One algebra may be worse at everything.** The sequence language is terse because it is
   special. A table and a `plot` line may cost more tokens and give worse defaults.
5. **Stability against derivation.** The owner's stated priority is "refining a figure in small
   steps, with each change checked and nothing else moving". A stored grid gives that. A solver
   that runs every time may not, whatever L2 says about the tiling fragment: routes are global.
6. **The proofs do not transfer for free.** L4 for curves, hulls and scales is new proof work.
   Section 8 may underrate the cost.
7. **A restart of a week-old project is still churn.** There are no outside users. The cheaper
   path may be to fix the 13 silent failures one by one and learn from use.
8. **Lossy outputs sink the laws.** If most readers get DOCX or Google Docs, the checked PDF is
   not what they read, and P4 is true of a file nobody opens.
9. **My gate is biased** (section 10), and my classification of keys is one person's judgement.

### 11.2 The cheapest experiments that would settle them

| # | Experiment | Settles | Cost | The proposal loses if |
|---|---|---|---|---|
| E1 | Three checks from the kernel as it is: zone against strangers (the predicate exists), parent above child for a tree, type size at the placed scale from Frisket (the theorem exists). Run on the 56 figures and the gallery documents | 3, and whether P4 is cheap | 2 days | more than 5 % of findings are false |
| E2 | A script of a few hundred lines that lowers the proposed `graph` block to Tympan TOML and calls `arrange`. Then 20 briefs, three arms: Tympan with its guide, the lowered notation with a 1,500-token guide, D2 or Mermaid. Measure tokens read and written, rounds to `ok`, and defects found by a blind reader | 1, 4 | 3 days | it does not cut tokens and rounds by 30 % at equal defects |
| E3 | 30 single-fact edits on gallery figures. Compare the stored grid with derive-plus-pins: the share of unchanged items that keep their order on both axes | 2, 5 | 2 days | deriving reorders more than the stored grid |
| E4 | Write the three gallery sequences and two timelines as terms of section 5.2, on paper | 4, and the claim of section 5.6 | 1 day | any drawn feature has no term |
| E5 | Hand one Frisket page to the Tympan kernel as a scene | section 8 | 2 days | the adapter needs kernel changes |
| E6 | Move W034, W023 and W028 (118 of 173 findings) into defaults or a score; count clean figures again | finding 5 | 1 day | the clean count does not rise from 27 of 56 |
| E7 | The gate, written by a second author, with `read` in place of eyes | 9 | 2 days | the pass rate differs much from mine |

E1 and E6 are worth doing whatever the outcome of the rest. E2 and E3 decide the restart.

---

## 12. What I could not verify

- **Google Docs and Slides sync, Apps Script**: no account; not run.
- **DOCX and PPTX in Word, PowerPoint or Google**: I read the XML of one DOCX and opened no PPTX.
- **HTML output**: written, not opened in a browser.
- **Alloy and TLA+ models, `scripts/gate`, `scripts/proofs`** of either repository: not run. I read
  the Lean statements and the claims files; I did not rebuild those proofs.
- **Kits, `tympan mcp`, `frisket mcp`, `check --plan`, GIF, math in labels**: not exercised.
- **Token counts** are bytes divided by four, or a regular expression. No model tokenizer.
- **Counts of Frisket's attribute keys and codes** are from `grep` and are approximate.
- **The classification of Tympan's keys** (section 4.2) and **every judgement of a drawing** are
  mine alone, and I designed the tasks I judged.
- **Citations marked (m)** are from memory. For Misue et al. the search confirmed "orthogonal
  ordering" and not the other two models I remembered. For Foster et al. the paper and its laws
  were confirmed, the venue and year were not.
- **Novelty** (section 5.7): not searched.
- **The proposed notation** is not implemented and no file in it was rendered. The Lean core
  covers leaves, `seq` and `nest` only.
- **The Frisket repository moved during the review** (commits after `9ec73ab`, a move to tauten
  2.8.0). They were not reviewed.
- **Collet's Lean proofs** were counted, not read.
