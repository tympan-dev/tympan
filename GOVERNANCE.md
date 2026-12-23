# Governance

The owner ([@tknawara](https://github.com/tknawara)) decides Tympan's scope and what ships.
Day-to-day authority is delegated: agents working on Tympan may accept RFCs, merge, and manage
issues and milestones, and the owner can overrule any of it.

## Who does what

- **The owner** sets scope and direction, makes or overrules any decision, tags releases and is
  the only one who publishes anything outside this repository.
- **Agents** file and triage issues, write and accept RFCs under the delegation below, implement,
  run the gate, merge to `main`, and close the issues their merged commits resolve.
- **Contributors** open issues. A PR needs an `accepted` issue behind it, except a trivial fix
  (if you cannot tell whether it is trivial, it is not).

## The delegation

Recorded 2026-12-23. An agent working on Tympan may:

- accept an RFC it is satisfied with, writing "accepted under the owner's delegation" and the
  date in the RFC's decision log and in [the decision log](docs/spec/decisions.md);
- merge to `main` when `scripts/gate` passes on the change;
- create, label, schedule, split and close issues, and create and close milestones.

It may not: publish to crates.io or any registry, cut a release or push a tag, register a name
or a domain, change another project, or reverse one of the owner's own decisions (D1 to D6 and
the scope). When a decision is costly to reverse and the agent is unsure, the RFC stays a draft
and the issue gets `needs-owner` with the one question to answer.

Decisions made under delegation are marked as such so the owner can find and revise them.

## Triage

A [GitHub issue](https://github.com/tympan-dev/tympan/issues) tracks a problem, the agreed
outcome and the work left. The label set is in [.github/labels.yml](.github/labels.yml), applied
by `scripts/labels.sh`.

| Label | How to use it |
| --- | --- |
| `needs-triage` | New issue awaiting a decision. Remove on acceptance or decline. |
| `accepted` | This outcome is wanted. If it needs an RFC, implementation waits for the RFC. |
| `declined` | Not pursued. Record why and close as not planned. |
| `blocked` | Work cannot proceed. Link the dependency. |
| `needs-owner` | State the one question only the owner can settle. |
| `needs-rfc` | A design decision is required before implementation. |
| `rfc` | The issue tracks a specific RFC; link both ways. |
| `needs-proof` | A kernel function owes a Lean theorem. Remove when the claim is recorded as proved, not when a test passes. |
| `rendering-defect` | Something is drawn wrong. Closed only with a fixture that reproduces it. |
| `parallel` | Can be worked at the same time as the other `parallel` issues of its group; the milestone says which. |

Use one type label (`bug`, `enhancement` or `documentation`), an `area/*` label, and a size
(`size/S` one focused PR, `size/M`, `size/L` consider splitting). `priority/first` marks the
first work packet in its milestone.

## Milestones

Accepted work goes to a release milestone (`0.1.0`, `0.2.0`, ...), to `Showcase` or `Upkeep`
(no version: they run beside the releases), or to `Later`. The pinned roadmap issue gives the
order across milestones and repeats no status. An issue with no
milestone has not been triaged. No due dates. A milestone description is the plan: the goal in
one sentence, "Start here, in order" with issue numbers and the groups that can run at once,
"Exit" as an observable finish line, and what is deliberately not in it.

## Writing an issue

An issue should be executable by someone who has only the issue and the repository. It states:
the outcome; the owning crate and files; the interfaces it consumes and provides; acceptance
checks that can be run; what it depends on; its size; and its proof obligations where relevant.
Two issues that can run at once must not own the same file.

## Definition of done

The agreed outcome is on `main` and gated; docs, the diagnostics catalogue, CHANGELOG and RFC
state are updated in the same change; a change to what is drawn shows before and after renders;
a rendering defect has its fixture.

## Closure

Use `Refs #N` for partial work and `Closes #N` only when the agreed outcome lands on `main`.
Accepting an RFC is a decision, not delivery. Never close an issue to make a count.

## Where decisions live

Direction in [AGENTS.md](AGENTS.md); the short list of decisions in
[docs/spec/decisions.md](docs/spec/decisions.md); a design in an [RFC](docs/rfcs/README.md); what
is proved in [docs/spec/kernel.md](docs/spec/kernel.md); work in issues in milestones;
user-visible change in [CHANGELOG.md](CHANGELOG.md).
