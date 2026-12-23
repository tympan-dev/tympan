# Changelog

User-visible changes only; each entry links its issue. Format: Keep a Changelog. Tympan is
pre-release and Linux x86_64 only.

## [Unreleased]

Nothing a user can run yet: the workspace, the accepted designs and the plan.

### Added

- The figure format is read: `tympan-source` turns TOML into the figure model, or into the
  source diagnostics S001 to S017, all found in one run
  ([#10](https://github.com/tympan-dev/tympan/issues/10)).
- The `tympan.report/v1` JSON encoding, its schema (`schema/report-v1.json`), the catalogue of
  diagnostic codes (`diagnostics.toml`) and the messages for the geometry findings G001 to G009
  and A001 ([#14](https://github.com/tympan-dev/tympan/issues/14)).
