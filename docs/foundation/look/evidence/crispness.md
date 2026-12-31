# Crispness: a 1.5-unit connector line and a box border, measured in the pixels

Figure: `work/figs/sparse.toml`. Coverage is the share of ink in a device pixel, in linear light, across the stroke. A crisp stroke has only 1.00 values. `SVG in Chromium` is headless Chromium (build 1255) showing the SVG as an image at the device scale factor given.

| Source | Scale | Edge line 1.5u: partial px | full px | width, units | coverage across (device px) | Box border top: outer-edge coverage ramp |
|---|---|---|---|---|---|---|
| Tympan PNG | 1x | 0 | 2 | 2.00 | 1.00 1.00 | 1.00 |
| Tympan PNG | 2x | 0 | 3 | 1.50 | 1.00 1.00 1.00 | 1.00 1.00 1.00 |
| Tympan PNG | 3x | 0 | 5 | 1.67 | 1.00 1.00 1.00 1.00 1.00 | 1.00 1.00 1.00 1.00 |
| SVG in Chromium | 1x | 2 | 0 | 1.69 | 0.85 0.85 | 1.00 |
| SVG in Chromium | 1.25x | 1 | 1 | 1.48 | 1.00 0.85 | 0.34 1.00 |
| SVG in Chromium | 1.5x | 2 | 1 | 1.66 | 0.85 1.00 0.64 | 0.34 1.00 |
| SVG in Chromium | 2x | 2 | 2 | 1.64 | 0.64 1.00 1.00 0.64 | 1.00 1.00 1.00 |
| SVG in Chromium | 3x | 2 | 4 | 1.57 | 0.35 1.00 1.00 1.00 1.00 0.35 | 1.00 1.00 1.00 1.00 |
| SVG --snap-width in Chromium | 1x | 0 | 2 | 2.00 | 1.00 1.00 | 1.00 |
| SVG --snap-width in Chromium | 1.25x | 1 | 2 | 2.11 | 0.64 1.00 1.00 | 0.34 1.00 |
| SVG --snap-width in Chromium | 1.5x | 2 | 2 | 2.13 | 0.35 1.00 1.00 0.85 | 0.34 1.00 |
| SVG --snap-width in Chromium | 2x | 0 | 4 | 2.00 | 1.00 1.00 1.00 1.00 | 1.00 1.00 1.00 |
| SVG --snap-width in Chromium | 3x | 0 | 6 | 2.00 | 1.00 1.00 1.00 1.00 1.00 1.00 | 1.00 1.00 1.00 1.00 |

## A figure shown narrower than it was made (85% of its width, as in a page column)

| What is shown | device px per unit | edge line: partial px | full px | coverage across |
|---|---|---|---|---|
| SVG at 85% width, 1x screen | 0.85 | 1 | 1 | 1.00 0.35 |
| 2x PNG at 85% width, 1x screen | 0.85 | 3 | 0 | 0.21 0.93 0.57 |
| SVG at 85% width, 2x screen | 1.7 | 1 | 2 | 0.64 1.00 1.00 |
| 2x PNG at 85% width, 2x screen | 1.7 | 2 | 2 | 0.19 1.00 1.00 0.50 |

## Lettering: Tympan's PNG against a browser (label 14/600, light theme)

`area` is ink in square units (linear light); `sharp` is the share of inked pixels that are fully inked. Files: Tympan PNG, Tympan SVG shown by Chromium, the same words set by Chromium as text.

```
Member 14/600
   sparse@1.png           {'area': 276.1, 'maxcov': 1.0, 'full': 195, 'part': 151, 'bbox': (np.float64(49.0), np.float64(83.0), np.float64(105.0), np.float64(94.0)), 'sharp': 0.56}
   sparse.chrome@1.png    {'area': 279.7, 'maxcov': 1.0, 'full': 160, 'part': 218, 'bbox': (np.float64(48.0), np.float64(82.0), np.float64(104.0), np.float64(94.0)), 'sharp': 0.42}
   text.chrome@1.png      {'area': 294.5, 'maxcov': 1.0, 'full': 182, 'part': 238, 'bbox': (np.float64(48.0), np.float64(82.0), np.float64(105.0), np.float64(94.0)), 'sharp': 0.43}
   sparse@2.png           {'area': 249.1, 'maxcov': 1.0, 'full': 802, 'part': 322, 'bbox': (np.float64(49.0), np.float64(83.0), np.float64(104.5), np.float64(93.5)), 'sharp': 0.71}
   sparse.chrome@2.png    {'area': 254.1, 'maxcov': 1.0, 'full': 798, 'part': 428, 'bbox': (np.float64(48.5), np.float64(82.5), np.float64(104.0), np.float64(93.5)), 'sharp': 0.65}
   text.chrome@2.png      {'area': 261.6, 'maxcov': 1.0, 'full': 823, 'part': 499, 'bbox': (np.float64(48.5), np.float64(82.5), np.float64(104.5), np.float64(93.5)), 'sharp': 0.62}
Repair bench 14/600
   sparse@1.png           {'area': 416.1, 'maxcov': 1.0, 'full': 266, 'part': 279, 'bbox': (np.float64(226.0), np.float64(82.0), np.float64(314.0), np.float64(96.0)), 'sharp': 0.49}
   sparse.chrome@1.png    {'area': 413.8, 'maxcov': 1.0, 'full': 265, 'part': 272, 'bbox': (np.float64(226.0), np.float64(82.0), np.float64(314.0), np.float64(96.0)), 'sharp': 0.49}
   text.chrome@1.png      {'area': 436.9, 'maxcov': 1.0, 'full': 278, 'part': 346, 'bbox': (np.float64(225.0), np.float64(82.0), np.float64(315.0), np.float64(96.0)), 'sharp': 0.45}
   sparse@2.png           {'area': 370.1, 'maxcov': 1.0, 'full': 1186, 'part': 527, 'bbox': (np.float64(226.5), np.float64(82.5), np.float64(314.0), np.float64(96.0)), 'sharp': 0.69}
   sparse.chrome@2.png    {'area': 377.1, 'maxcov': 1.0, 'full': 1186, 'part': 613, 'bbox': (np.float64(226.0), np.float64(82.0), np.float64(314.0), np.float64(96.0)), 'sharp': 0.66}
   text.chrome@2.png      {'area': 388.8, 'maxcov': 1.0, 'full': 1208, 'part': 726, 'bbox': (np.float64(225.5), np.float64(82.0), np.float64(313.0), np.float64(96.0)), 'sharp': 0.62}
```

Dark theme, 'Member' 14/600: Tympan PNG 1x area 241.2 (sharp 0.39); SVG in Chromium 1x 203.6 (0.38); PNG 2x 231.1 (0.61); SVG in Chromium 2x 224.1 (0.67). The PNG is 18% heavier than the SVG at 1x and 3% at 2x.

## GIF

`gallery/showcase/renders/kiln.light.gif`: 36 frames, 255 colours; its last frame differs from the PNG by at most 9 of 255 in any channel (mean 0.04), in 3,457 of 148,584 pixels.

## Direction A's kit (strokes of 1 unit), the same figure

Kit values only: `mocks/kits/register`. The 0.13 in the border column is the box's tint, not a soft edge.

| Source | Scale | connector: partial px | full px | coverage across | box border, left side, across |
|---|---|---|---|---|---|
| PNG | 1x | 0 | 1 | 1.00 | 1.00 0.13 |
| PNG | 2x | 0 | 2 | 1.00 1.00 | 1.00 1.00 0.13 |
| SVG in Chromium | 1x | 2 | 0 | 0.64 0.65 | 1.00 0.13 |
| SVG in Chromium | 1.25x | 2 | 0 | 0.85 0.65 | 1.00 0.44 |
| SVG in Chromium | 1.5x | 1 | 1 | 1.00 0.65 | 1.00 0.68 |
| SVG in Chromium | 2x | 0 | 2 | 1.00 1.00 | 1.00 1.00 0.13 |
| SVG in Chromium | 3x | 2 | 2 | 0.65 1.00 1.00 0.65 | 1.00 1.00 1.00 0.13 |

So the kit alone makes the PNG its true weight and the SVG crisp at 2x. At 1x the SVG's connector is still two half pixels, because Tympan centres it on a whole unit.

## Where a stroke must be centred (a hand-written SVG, `work/crisp/reg/half.svg`, in Chromium)

| Stroke in the SVG | Scale | partial px | full px | coverage across |
|---|---|---|---|---|
| 1 unit, centred on a whole unit | 1x | 2 | 0 | 0.64 0.65 |
| 1 unit, centred on a half unit | 1x | 0 | 1 | 1.00 |
| 2 units, centred on a whole unit | 1x | 0 | 2 | 1.00 1.00 |
| 1 unit, centred on a whole unit | 2x | 0 | 2 | 1.00 1.00 |
| 1 unit, centred on a half unit | 2x | 0 | 2 | 1.00 1.00 |
| 2 units, centred on a whole unit | 2x | 0 | 4 | 1.00 1.00 1.00 1.00 |
| 1 unit, centred on a whole unit | 3x | 2 | 2 | 0.65 1.00 1.00 0.65 |
| 1 unit, centred on a half unit | 3x | 0 | 3 | 1.00 1.00 1.00 |
| 2 units, centred on a whole unit | 3x | 0 | 6 | 1.00 1.00 1.00 1.00 1.00 1.00 |
| any of the three | 1.25x, 1.5x | 1 or 2 | | soft |

A stroke of odd width centred on a half unit, or of even width centred on a whole unit, is crisp at 1x, 2x and 3x from one file.
