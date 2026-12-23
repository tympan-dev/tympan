---
rfc: "YYYY-MM-DD-kebab-title"
title: "Short descriptive title"
status: draft
implementation: not-started
authors:
  - handle
created: YYYY-MM-DD
updated: YYYY-MM-DD
issue: null
milestone: null
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Short descriptive title

Copy this file to `YYYY-MM-DD-kebab-title.md`, fill in the tracking issue URL and other metadata,
and add the draft to the [index](README.md). Replace the prompts with answers.

## Summary and motivation

State the decision, the problem it solves, the evidence that the problem exists, and what is
outside the decision. Why is an issue alone not enough?

## Observable behaviour

Show it from an author's point of view: source, commands, report, rendered output, exit status.
For anything visible, include a render or say which fixture will show it.

## Proof obligations

For a kernel decision: the Rust function, the Lean theorems over its translation (by name, with
their statements), the mutants that must break each one, and what stays tested or trusted. If no
proved behaviour changes, say why.

## Design and boundaries

Name the owning crates, tiers and layers, the direction of dependencies, and the contract types
in `tympan-model` that change. For a persisted shape (the report, the source format, the kit
format), say how it is versioned.

## Compatibility and reversibility

What does an existing figure, kit, scripted invocation or JSON consumer observe? Do output bytes
change? Explain the cost of undoing this decision.

## Alternatives

Compare the strongest alternative, including leaving the behaviour unchanged. What evidence would
change the choice?

## Evidence and rollout

List the proof, fixture, golden or pixel assertion that would establish each claim. Describe
independently safe implementation steps and the observable finish line. Link the issues for split
work; do not guess a release date.

## Unresolved questions

List the questions that must be answered before acceptance. Reflect blockers in `blocked_on`.

## Decision log

Record dated decisions, who made them (the owner, or an agent under the owner's delegation),
rationale and material amendments. On implementation, note any differences from the accepted
design and update the front matter and index.
