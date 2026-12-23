# Security policy

## Supported versions

Tympan is pre-release. Only the `main` branch receives fixes.

## Reporting a vulnerability

Report privately through GitHub's
[security advisory form](https://github.com/tympan-dev/tympan/security/advisories/new). Please do
not open a public issue. Include the commit, the input that triggers the problem and what an
attacker gains. You will get an acknowledgement within a week.

## Scope

Tympan compiles files to files. In scope:

- any way to make `tympan` open a network connection, run another program, or read or write a
  file other than the source, the kit and the named output;
- a figure or kit that makes the output carry script, an external reference or anything that
  executes in a viewer (SVG injection through a label, an id or a symbol);
- a panic or unbounded time or memory on an input file;
- a report that says `ok` for a figure with an undeclared overlap, clipped item or label outside
  its slot. That is the guarantee the project exists for, and breaking it is treated as a
  security bug.
