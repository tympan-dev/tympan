# Security policy

## Supported versions

Tympan is pre-release. Only the `main` branch receives fixes.

## Reporting a fault

This is a personal project with one maintainer and user. Report any fault, including one that
breaks a stated guarantee, as an ordinary
[issue](https://github.com/tympan-dev/tympan/issues/new/choose). Include the commit, the input
that triggers it, and the expected and actual result. Never paste a real secret into an issue;
use an invented value.

## Scope

Tympan compiles files to files. In scope:

- any way to make `tympan` open a network connection, run another program, or read or write a
  file other than the source, the kit and the named output;
- a figure or kit that makes the output carry script, an external reference or anything that
  executes in a viewer (SVG injection through a label, an id or a symbol);
- a panic or unbounded time or memory on an input file;
- a report that says `ok` for a figure with an undeclared overlap, clipped item or label outside
  its slot. That is the guarantee the project exists for, and a wrong `ok` is the most
  serious kind of fault.
