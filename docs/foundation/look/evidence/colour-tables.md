# Colour measurements of the built-in Tympan kit (0.12.1)

Drawn colours read from `tympan check --plan` on a figure holding every role in every use. APCA is APCA-W3 0.0.98G (|Lc|); WCAG is the 2.x ratio. Colour blindness is simulated with Machado, Oliveira and Fernandes (2009) at full severity, in linear RGB. `grey` is OKLab lightness only (a greyscale print).

### Theme `light`, paper `#ffffff` (OKLCH L=1.000 C=0.000 h=90)

| Role | line | L | C | h | fill | border | solid | label on fill: APCA Lc / WCAG | note on fill | line on paper: APCA / WCAG | border on paper: APCA / WCAG | white-or-ink on solid: APCA / WCAG | fill vs paper ΔE |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| blue | `#1e79ff` | 0.60 | 0.216 | 259 | `#e6f0ff` | `#4984e2` | `#0b6ef3` | 91 / 11.9 | 89 / 11.0 | 67 / 4.01 | 64 / 3.70 | 77 / 4.63 | 5.3 |
| iris | `#6d37df` | 0.51 | 0.234 | 290 | `#ebe9fe` | `#876fe3` | `#6d37df` | 88 / 11.5 | 87 / 10.6 | 81 / 6.44 | 66 / 3.88 | 86 / 6.44 | 6.5 |
| jade | `#00a887` | 0.65 | 0.126 | 172 | `#e8f5f0` | `#439880` | `#00866b` | 92 / 12.1 | 91 / 11.3 | 56 / 3.02 | 62 / 3.48 | 76 / 4.54 | 4.4 |
| orange | `#ed6f14` | 0.68 | 0.179 | 48 | `#ffefe7` | `#c36b3a` | `#c25700` | 92 / 12.2 | 91 / 11.3 | 57 / 3.05 | 65 / 3.83 | 76 / 4.51 | 4.3 |
| red | `#d02940` | 0.56 | 0.200 | 20 | `#fee8e7` | `#ce5d61` | `#d02940` | 90 / 11.8 | 88 / 10.8 | 74 / 5.16 | 66 / 3.92 | 79 / 5.16 | 5.7 |
| green | `#247e00` | 0.52 | 0.167 | 140 | `#e5efe3` | `#5d9850` | `#377f00` | 89 / 11.5 | 87 / 10.7 | 75 / 5.17 | 62 / 3.46 | 80 / 5.00 | 6.2 |
| pink | `#d446a1` | 0.62 | 0.200 | 345 | `#fdeaf4` | `#c15e9a` | `#c73ea0` | 91 / 12.1 | 89 / 11.0 | 67 / 4.05 | 66 / 3.94 | 76 / 4.54 | 5.1 |
| cyan | `#008a99` | 0.58 | 0.100 | 208 | `#e6f1f2` | `#4d929d` | `#006a76` | 90 / 11.8 | 89 / 11.0 | 68 / 4.12 | 63 / 3.55 | 86 / 6.32 | 5.1 |
| slate | `#5f6b85` | 0.53 | 0.044 | 266 | `#eaecf0` | `#7d869a` | `#5f6b85` | 89 / 11.5 | 87 / 10.7 | 77 / 5.35 | 64 / 3.65 | 82 / 5.35 | 5.8 |

**Pairwise OKLab distance ×100 of `line (routes, chart series)`, theme light** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 9.9 | cyan–slate | 10.4 | jade–cyan | 1 | 3 of 36 |
| protan | 4.9 | pink–slate | 5.8 | orange–green | 4 | 11 of 36 |
| deutan | 5.1 | cyan–slate | 5.2 | jade–pink | 5 | 15 of 36 |
| tritan | 5.3 | blue–cyan | 5.6 | iris–slate | 10 | 16 of 36 |
| grey | 0.8 | green–slate | 0.9 | iris–green | 26 | 33 of 36 |

**Pairwise OKLab distance ×100 of `fill (box tints)`, theme light** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 1.2 | jade–cyan | 1.3 | cyan–slate | 36 | 36 of 36 |
| protan | 0.5 | pink–slate | 1.0 | orange–green | 36 | 36 of 36 |
| deutan | 0.6 | pink–cyan | 0.6 | jade–pink | 36 | 36 of 36 |
| tritan | 0.6 | iris–slate | 0.6 | blue–cyan | 36 | 36 of 36 |
| grey | 0.1 | iris–green | 0.1 | iris–slate | 36 | 36 of 36 |

**Pairwise OKLab distance ×100 of `solid (stacked areas, table heads)`, theme light** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 8.4 | cyan–slate | 9.7 | jade–cyan | 4 | 7 of 36 |
| protan | 3.0 | cyan–slate | 4.3 | orange–green | 10 | 19 of 36 |
| deutan | 4.4 | orange–red | 4.7 | red–green | 11 | 16 of 36 |
| tritan | 4.1 | jade–green | 4.3 | orange–pink | 14 | 18 of 36 |
| grey | 0.1 | green–slate | 0.8 | jade–red | 34 | 36 of 36 |

### Theme `dark`, paper `#0e1322` (OKLCH L=0.190 C=0.032 h=269)

| Role | line | L | C | h | fill | border | solid | label on fill: APCA Lc / WCAG | note on fill | line on paper: APCA / WCAG | border on paper: APCA / WCAG | white-or-ink on solid: APCA / WCAG | fill vs paper ΔE |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| blue | `#7caeff` | 0.75 | 0.129 | 260 | `#152648` | `#518be7` | `#0042b0` | 88 / 11.9 | 84 / 11.2 | 57 / 8.24 | 40 / 5.46 | 83 / 7.54 | 9.1 |
| iris | `#a772fd` | 0.67 | 0.200 | 298 | `#1f1c43` | `#8d76e7` | `#6226cc` | 88 / 12.6 | 85 / 12.1 | 42 / 5.70 | 38 / 5.18 | 80 / 6.80 | 7.6 |
| jade | `#3fbd9c` | 0.72 | 0.120 | 172 | `#152d35` | `#4c9e86` | `#005141` | 87 / 11.5 | 83 / 10.8 | 56 / 7.90 | 42 / 5.76 | 84 / 8.05 | 9.5 |
| orange | `#f5853e` | 0.73 | 0.160 | 50 | `#3a1b12` | `#c87343` | `#732200` | 87 / 12.2 | 84 / 11.7 | 52 / 7.32 | 39 / 5.28 | 87 / 9.27 | 10.6 |
| red | `#e25a61` | 0.65 | 0.170 | 20 | `#321d2a` | `#d46568` | `#ae002b` | 87 / 12.2 | 85 / 11.7 | 38 / 5.17 | 38 / 5.16 | 77 / 6.40 | 8.5 |
| green | `#7cd668` | 0.79 | 0.170 | 140 | `#172915` | `#649d57` | `#1a6300` | 88 / 12.3 | 84 / 11.6 | 69 / 10.29 | 42 / 5.73 | 79 / 6.41 | 9.6 |
| pink | `#ff93d2` | 0.80 | 0.149 | 345 | `#321f39` | `#c6669f` | `#87005f` | 87 / 11.8 | 84 / 11.3 | 63 / 9.12 | 38 / 5.11 | 83 / 8.26 | 9.4 |
| cyan | `#00d4ea` | 0.80 | 0.137 | 208 | `#142837` | `#5598a2` | `#006873` | 88 / 12.0 | 84 / 11.4 | 69 / 10.23 | 41 / 5.64 | 76 / 5.62 | 8.0 |
| slate | `#8692af` | 0.66 | 0.045 | 267 | `#1f2533` | `#838c9f` | `#454f67` | 87 / 12.0 | 84 / 11.5 | 43 / 5.94 | 40 / 5.48 | 82 / 7.07 | 7.5 |

**Pairwise OKLab distance ×100 of `line (routes, chart series)`, theme dark** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 11.1 | jade–cyan | 11.9 | jade–green | 0 | 6 of 36 |
| protan | 6.1 | blue–pink | 7.8 | pink–slate | 3 | 15 of 36 |
| deutan | 5.0 | pink–cyan | 6.3 | orange–green | 7 | 20 of 36 |
| tritan | 4.1 | blue–jade | 5.5 | iris–slate | 9 | 12 of 36 |
| grey | 0.0 | pink–cyan | 0.1 | green–pink | 26 | 34 of 36 |

**Pairwise OKLab distance ×100 of `fill (box tints)`, theme dark** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 1.7 | cyan–slate | 2.0 | jade–cyan | 33 | 36 of 36 |
| protan | 0.9 | cyan–slate | 1.5 | pink–slate | 35 | 36 of 36 |
| deutan | 0.8 | cyan–slate | 1.0 | jade–pink | 34 | 36 of 36 |
| tritan | 1.1 | blue–jade | 1.2 | blue–cyan | 33 | 36 of 36 |
| grey | 0.1 | orange–red | 0.1 | orange–slate | 36 | 36 of 36 |

**Pairwise OKLab distance ×100 of `solid (stacked areas, table heads)`, theme dark** (below about 10 two colours are hard to tell apart in small marks; the kit's own W008 limit is 10)

| Vision | least distance | pair | 2nd least | pair | pairs under 10 | pairs under 15 |
|---|---|---|---|---|---|---|
| normal | 8.3 | cyan–slate | 9.6 | jade–slate | 3 | 10 of 36 |
| protan | 4.4 | blue–iris | 4.5 | jade–red | 8 | 21 of 36 |
| deutan | 1.7 | pink–slate | 4.4 | cyan–slate | 11 | 24 of 36 |
| tritan | 4.3 | jade–green | 4.8 | blue–iris | 16 | 18 of 36 |
| grey | 0.2 | red–cyan | 0.6 | blue–slate | 36 | 36 of 36 |
