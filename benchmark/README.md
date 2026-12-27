# How far does an agent get?

Give a fresh author the release guide and one brief. Keep the first drawing that passes
`check`, not a hand-polished revision. Give a separate reader only the PNG and the
[rubric](rubric.md). Measure that reader on the owner's marks **before** it sees a benchmark
figure. This is an experiment, not part of `scripts/gate`. A model run costs money and is
not deterministic. There is no 0.4.0 result yet. The [nine-figure critique](../docs/studies/critique-0.4.0.md)
was a different experiment; its numbers must not stand in for these forty.

## Mark the calibration set

From the repository root on Linux with Python 3.11+ and a built release binary:

```sh
T=target/release/tympan
"$T" --version
benchmark/run --tympan "$T" --prepare
```

Give the owner just `target/benchmark/owner/`, including all its images. Open `index.html`
locally in a browser at 100% zoom; on a narrow screen scroll the picture sideways rather
than shrinking it. No server or network is needed. Read the rubric on the page, enter
counts (leave the other fields at zero), then **Record and next** even for a
clean picture. Use the selector to revisit a picture. **Download marks** before leaving;
load that file to resume. Send back the final `marks.json` once all 30 are recorded.

The packet uses gallery briefs 01–10, three pictures apiece at 830 px: new checked Tympan
renders (with `--upscale` where supported, to match the fixed width) and the committed D2
and Typst baselines. PNGs are stripped of identifying metadata,
ordered by content digest and numbered without a tool key. The reader sees the same bytes.
The styles and subjects themselves may be recognisable. Keep the packet with the marks: a
change to any image, its order or the rubric invalidates them. A different release can reuse
the unchanged packet; don't replace its renders. No calibration figure is a benchmark brief.

## Run

Supply two **trusted**, noninteractive commands. The names below stand for local wrappers
you provide, not bundled agents. Use a model/version-specific executable name on `PATH` or
an absolute path; only its basename is recorded, not arguments or credentials. Arguments
are split as shell words, not evaluated by a shell. Keep model settings fixed, start a new
session on each invocation and disable project context, history and other tools except the
author's local shell. Temporary directories separate inputs; this is **not a sandbox**.

```sh
benchmark/run --tympan "$T" --agent 'author-command'
benchmark/run --tympan "$T" --reader 'vision-command' --marks marks.json
```

- **Author** reads a prompt on stdin with instructions, the exact output of `tympan guide`
  and one brief. In the supplied working directory it writes a self-contained `figure.toml`.
  Keep the supplied `PATH` and environment in its shell: `tympan` there is the recorder.
  Use `tympan guide [TOPIC]`, `tympan explain CODE` and exactly `tympan check figure.toml`
  (JSON). Each check snapshots the draft and passes the real report and exit code back.
  Invalid input counts. The recorder refuses another check after the first `ok` or the
  tenth check. The author must stop and exit zero in either case. No external kits, extra
  data files, exceptions or hand edits. The runner renders the passing snapshot on an 830 px page,
  using the release's normal width policy without `--upscale`.
  The prompt asks for the full brief; neither `ok` nor a blind reading verifies fidelity.
- **Reader** receives `rubric.md` on stdin and just `figure.png` in a new working directory.
  Attach that image to the vision request. Return on stdout one JSON object of counts as
  specified in the rubric, no commentary; exit zero. The same command runs 30 times for
  calibration, then once for each passing brief. Missing marks, mismatched packets and
  missing, extra, negative or non-integer counts are errors, not votes for no defect.

The two commands can be combined by supplying all three options. Authoring alone writes
only a local record. Under `target/benchmark/full/` are `guide.md`, the completed
`attempts.json`, and one folder per brief containing author stdout, `round-*/report.json`,
the available draft for each check and, on success, `render.json` and `figure.png`.
`calibration.json` holds both sets of marks. Keep raw logs private. A nonzero command,
early stop, missing report or failed render stops the experiment; never drop the case or
substitute another drawing. Use `--work DIR` consistently for a fresh run (prepare or copy
`owner/` there). Existing author folders and published results are not overwritten.

## Split and results

The [briefs](briefs/) have no layout code: 13 small (up to six boxes), 14 medium (7–14)
and 13 large (15–25). Count stations or states, tables, participants for sequences and
tasks plus milestones for timelines. [held-out.txt](held-out.txt) fixes a third to the
nearest brief: 4 small, 5 medium, 4 large. **Do not tune a rule, default, rubric or score
on those briefs or their outputs.** For development add `--tuning` to both run commands.
This excludes the named files before opening them, uses `tuning/` instead of `full/` and
writes only `tuning/result.json`. There is no arbitrary brief selector. Keep full runs for
release measurement after freezing decisions. No rule is promoted here.

Only a complete calibrated full run writes `benchmark/results/<version>.json`. Its `build`
comes from `--version`; `figures` records each outcome and, for every `ok`, every item count
and the sum of **defects**. Observations such as crossings, hues and flow are reported but
never added to that sum. `metrics.all` and `metrics.held_out` report separately:

- `first_pass_share`: number passing check one divided by **all** briefs in the subset.
- `median_rounds_to_ok`: median check number of the first pass, including that check,
  among successes. Ten failed checks are not a success in round ten. `ok` gives the denominator.
- `defects`: total across passing drawings; `defect_free_share`: fraction of passing drawings
  with zero defects. Conditional median and share are `null` if none passed.

Read **every** result alongside the file's `calibration.agreement`. For each rubric item,
match counts within a picture: `agreed` is the smaller count, `missed` the remaining owner
count, `false` the remaining reader count, summed over pictures. `exact_figures` counts
pictures with equal counts, including two zeros. This measures agreement on counts, not
locations: two readers could identify different bends. There is no automatic qualification
threshold. The rubric adapts the [reading rules](../docs/rfcs/2026-12-27-reading-rules.md)
and the critique to what can actually be judged from pixels.

## Local tests

```sh
TYMPAN="$T" python3 -B benchmark/test_run.py -v
```

Uses the release binary and local deterministic command doubles in a temporary copy, no
models or release results. Without `TYMPAN`, only the corpus and arithmetic tests run.
