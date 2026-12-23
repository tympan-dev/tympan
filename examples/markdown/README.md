# The tool shed

A small example of figures kept in a Markdown page. Each comment below that starts with
`tympan:` names a figure; `tympan md render` writes the images beside the figure and the markup
after the comment, and `tympan md check` says when either is out of date.

```console
$ tympan md render examples/markdown/README.md
$ tympan md check examples/markdown/README.md
```

## Borrowing

Ask at the door, or leave a note the day before.

<!-- tympan: borrow.toml -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="borrow.dark.svg">
  <img alt="A member asks for a tool, collects it and returns it. A returned tool goes back on the shelf, ready to be asked for again." src="borrow.light.svg">
</picture>

<!-- /tympan -->

## When something breaks

Say so when you bring it back. Nobody is charged for wear.

<!-- tympan: repair.toml -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="repair.dark.svg">
  <img alt="A damaged tool is looked at. It is mended on the bench, or, past mending, stripped for parts." src="repair.light.svg">
</picture>

<!-- /tympan -->

Parts are kept in the drawers under the bench.
