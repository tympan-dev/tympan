# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. Tympan is
pre-release and Linux x86_64 only.

## [Unreleased]

The first render: figures of boxes and containers, without edges.

### Added

- `tympan check` prints the JSON report of a figure and `tympan render -o FILE.svg` draws it,
  with `--theme`, `--kit`, `--format text`, `--geometry` and `--deny-warnings`; `tympan explain`
  prints a catalogue entry. Exit status is 0, 1 or 2, every failure is a report, and a failed
  run writes nothing. Edges, `align`, `offset` and `[figure.target]` are refused for now. An
  `[[allow]]` about an edge covers every leg and bend of it
  ([#17](https://github.com/tympan-dev/tympan/issues/17)).
- The figure format is read: `tympan-source` turns TOML into the figure model, or into the
  source diagnostics S001 to S017, all found in one run
  ([#10](https://github.com/tympan-dev/tympan/issues/10)).
- The `tympan.report/v1` JSON encoding, its schema (`schema/report-v1.json`), the catalogue of
  diagnostic codes (`diagnostics.toml`) and the messages for the geometry findings G001 to G009
  and A001 ([#14](https://github.com/tympan-dev/tympan/issues/14)).
