# Contributing to Tympan

Thank you for your interest! We're not accepting pull requests for now. Bug reports and ideas are
very welcome as issues.

**Found a fault?** This is a personal project with one maintainer and user. Report any fault,
including one that breaks a stated guarantee, as an ordinary issue with the input that triggers
it. Never paste a real secret into an issue; use an invented value.

## I want to...

| I want to... | Do this |
|---|---|
| Report something drawn wrong | A [rendering defect](https://github.com/tympan-dev/tympan/issues/new?template=rendering_defect.yml): source, output, what you expected, scale and viewer. It is closed only with a fixture |
| Report other broken behaviour | A [bug report](https://github.com/tympan-dev/tympan/issues/new?template=bug_report.yml) |
| Propose a capability or change a contract | A [proposal](https://github.com/tympan-dev/tympan/issues/new?template=feature_request.yml); if it touches a contract it needs an [RFC](docs/rfcs/README.md) |

## Before writing code

1. Search the [issues](https://github.com/tympan-dev/tympan/issues), the
   [RFC index](docs/rfcs/README.md) and the [decision log](docs/spec/decisions.md).
2. Describe a concrete outcome and wait for `accepted` before substantial work. A typo or broken
   link may go straight to a PR.
3. Read [AGENTS.md](AGENTS.md): the hard rules are short and they are enforced.

## Implement and qualify

Tympan targets Linux x86_64. Install Rust 1.98.0 (`rust-toolchain.toml`), Python 3.11+,
`cargo install cargo-deny --locked`, and either `tauten` 2.10 (`v2.10.0`) on `PATH` or Docker
(`scripts/tauten-check` runs `ghcr.io/tauten-dev/tauten-cli:v2.10.0` automatically).

```sh
scripts/gate
```

The gate runs offline: fetch crates (`cargo fetch --locked`) and the advisory database
(`cargo deny fetch db`) beforehand. It fails on the first problem and prints `GATE OK` at the
end. A third-party crate a component may use is named in its `external_deps` (`tauten.v2.toml`), and
any other is refused. A change that adds or updates one explains what the crate is for and what
it pulls in; adding a line to `Cargo.lock` is not a review.

The gate builds everything optimised (level 2, debug assertions and overflow checks on, line
tables only), because the tests draw figures and unoptimised drawing is some ten times slower. To
run one target as the gate does, set the same two variables as at the head of `scripts/gate`;
without them cargo builds again, and runs slower, but checks the same. The gate that
`scripts/release.py --publish` runs sets `TYMPAN_GATE_PLAIN` and leaves them out, so a release is
tested as cargo builds by default.

Kernel changes follow the kernel rules in AGENTS.md and name their proof obligations.

## Send the PR

- Title `feat:`, `fix:`, `chore:` or `kit:`; branch `<feat|fix|chore|kit>/<slug>`. Fill in the
  [PR template](.github/PULL_REQUEST_TEMPLATE.md).
- `Refs #N` in partial commits; `Closes #N` only in the change that lands the agreed outcome.
- If the change alters what is drawn, attach before and after renders at 1x and 2x of every
  affected fixture, and say which viewer you used.
- Show what you ran and what happened. Say what you did not run.
- Update the docs, the diagnostics catalogue and the [changelog](CHANGELOG.md) in the same change.
- Examples are invented and neutral. No real system names, personal details or local paths.
