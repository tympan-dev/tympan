# Math

A figure with `math = true` in `[figure]` sets what stands between `$` in any of its texts as math,
from a subset of LaTeX. Quote such a text with `'`, so that a backslash stays one.

```toml figure.toml
[figure]
title = 'A $60\,^\circ\mathrm{C}$ cup cooling'
math = true
areas = "law fit"

[box.law]
label = 'Rate $\dot{T} = -k\,(T - T_\infty)$'

[box.fit]
label = 'Fit'
note = '$\hat{k} = \sqrt{\sum_{i=1}^{n} r_i^2}$, costs \$5'

[[edge]]
from = "law"
to = "fit"
```

```console
$ tympan check figure.toml --format text
figure.toml: ok, 0 error(s), 0 warning(s), canvas 520 x 179
contrast, light: text on a fill Lc 79.7 at the least ('fit.note'; needs Lc 75), text on the paper Lc 103.3 ('figure.title'; needs Lc 57.5), lines Lc 76.6 ('law'; needs Lc 30)
contrast, dark: text on a fill Lc 78 at the least ('fit.note'; needs Lc 75), text on the paper Lc 96.1 ('figure.title'; needs Lc 57.5), lines Lc 42.8 ('law'; needs Lc 30)
reading:
  row 1, left to right: Rate $\dot{T} = -k\,(T - T_\infty)$, Fit
  Rate $\dot{T} = -k\,(T - T_\infty)$ -> Fit, straight
  1 of 1 lines run right or down; 0 cross
```

## What can be written

| Kind | Write |
|---|---|
| Scripts | `x_i`, `x^2`, `x_i^{n+1}` |
| Letters and signs | `\alpha`, `\Delta`, `\infty`, `\pm`, `\le`, `\to`, `\in`, `\cdot`, `\int` |
| Fractions and roots | `\frac{a}{b}`, `\dfrac`, `\tfrac`, `\sqrt{x}`, `\sqrt[3]{x}` |
| Sums and limits | `\sum_{i=1}^{n}`, `\prod`, `\lim_{n \to \infty}`, `\displaystyle` |
| Growing delimiters | `\left( ... \right)`, `\left\{`, `\left\|` |
| Accents | `\hat{k}`, `\bar{e}`, `\vec{v}`, `\dot{T}`, `\overline{x_n}` |
| Upright and other letters | `\mathrm{m\,s^{-1}}`, `\mathbf{v}`, `\mathbb{R}`, `\text{if}` |
| A dollar sign | `\$` |

In a chart the title, subtitle, axis title and unit, series names and the labels and notes of
lines, bands and marks take math; data does not, and `{x}` and `{y}` are filled outside math only.

## What is said when it cannot be set

Matrices and environments are not in the subset. An unknown command (T002), one outside the subset
(T003), a malformed formula (T004), a dollar sign without its partner (T005) and a line break
between dollars (T006) are refused, with a tried fix where there is one; nothing is half drawn.
Three or more plain letters in a row are a product of variables (W012): write a word as
`\mathrm{...}`. A figure that writes math without `math = true` is told so (W013). A tall formula
takes its room from its box; a fixed size that cannot hold it is refused.
