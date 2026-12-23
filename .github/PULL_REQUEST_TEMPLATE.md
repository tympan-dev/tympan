## what
<!-- One paragraph: the change as an author of a figure would observe it. -->

## why
<!-- `Refs #N` for partial work, `Closes #N` only if this finishes it. Link the governing RFC. -->

## how
<!-- Key decisions; anything a reviewer would trip on. Which crate and files. -->

## renders
<!-- Required when the change alters what is drawn. For every affected fixture: before and after,
     at 1x and at 2x. Say how they were produced and in which viewer you looked.
     Write "no drawn output changes" if that is the case. -->

| fixture | before 1x | after 1x | before 2x | after 2x |
|---|---|---|---|---|
|  |  |  |  |  |

## evidence
<!-- Output from the real binary, before and after, in a fenced block. State what you did NOT run. -->

## checklist
- [ ] `scripts/gate` run; actual result stated above
- [ ] drawn output changed? before/after renders at 1x and 2x attached, goldens updated on purpose
- [ ] kernel changed? stays in the translatable subset; proof obligations named; `docs/spec/kernel.md` still true
- [ ] rendering defect fixed? the fixture that reproduces it is in this PR
- [ ] new or changed diagnostic? catalogue entry and fixture included; no code reused
- [ ] docs, CHANGELOG and the RFC `implementation` field + index row updated where affected
- [ ] new font, symbol or dependency? licence file and `NOTICE.md` line included
- [ ] examples are invented and neutral; no personal details or local paths
