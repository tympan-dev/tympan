# Recipes

Four things that are easy to think missing: swimlanes, a box that stands out, a heading that keeps
its case, and an animated GIF.

## Swimlanes: a lane for each actor

A lane is a container, and the lanes stand one above the other. Each has one row of `areas`; a `.`
leaves a place empty, so read across to see the order. Lines run from lane to lane.

```toml lanes.toml
[figure]
title = "A loaf, from order to shelf"
alt = "The shop takes an order, the bakery mixes and bakes, the van loads, the shop shelves."
areas = """
shop
bakery
van
"""

[box]
shop = { label = "Shop", color = "blue", heading = "nw", areas = "order . . shelf" }
bakery = { label = "Bakery", color = "orange", heading = "nw", areas = ". mix bake ." }
van = { label = "Van", color = "jade", heading = "nw", areas = ". . . load" }
order = { label = "Take the order" }
mix = { label = "Mix" }
bake = { label = "Bake" }
load = { label = "Load", offset = [-12, 0] }   # a W017 fix: it brings the line into its middle
shelf = { label = "Shelve" }

[[edge]]
from = "order"
to = "mix"
[[edge]]
from = "mix"
to = "bake"
[[edge]]
from = "bake"
to = "load"
[[edge]]
from = "load"
to = "shelf"
```

```console
$ tympan check lanes.toml --format text
lanes.toml: ok, 0 error(s), 0 warning(s), canvas 526 x 527
contrast, light: text on a fill 8.64 to 1 at the least ('van.label'; needs 4.5), text on the paper 16.48 to 1 ('figure.title'; needs 3)
contrast, dark: text on a fill 9.55 to 1 at the least ('bakery.label'; needs 4.5), text on the paper 15.98 to 1 ('figure.title'; needs 3)
$ tympan render lanes.toml -o lanes.png
```

Each lane sizes its own places. For places that line up from lane to lane, give every lane the
same `columns`, such as `columns = [160, 96, 96, 96]`.

## A box that stands out

Colour is the first step: `color = "red"`. For a heavier border too, a kit defines a box style,
and the box takes it with `style`. A new style states `radius`, `stroke` and `padding`. `kit = "house"`
names the directory `house/` beside the figure.

```toml house/kit.toml
kit = 1
name = "house"
extends = "tympan"

[box.loud]
radius = 8
stroke = 3
padding = [12, 20]
```

```toml loud.toml
[figure]
title = "When there is smoke"
alt = "A sensor tells the hub, which sounds the siren."
kit = "house"
areas = "sensor hub siren"

[box]
sensor = { label = "Smoke sensor" }
hub = { label = "Hub" }
siren = { label = "Siren", color = "red", style = "loud" }

[[edge]]
from = "sensor"
to = "hub"

[[edge]]
from = "hub"
to = "siren"
```

```console
$ tympan check loud.toml --format text
loud.toml: ok, 0 error(s), 0 warning(s), canvas 474 x 161
contrast, light: text on a fill 8.98 to 1 at the least ('sensor.label'; needs 4.5), text on the paper 16.48 to 1 ('figure.title'; needs 3)
contrast, dark: text on a fill 9.58 to 1 at the least ('sensor.label'; needs 4.5), text on the paper 15.98 to 1 ('figure.title'; needs 3)
```

## A heading that keeps its case

The built-in kit sets a container's heading in capitals, which spoils a name such as iOS. A kit
turns that off:

```toml names/kit.toml
kit = 1
name = "names"
extends = "tympan"

[text.group]
uppercase = false
```

```toml case.toml
[figure]
title = "Two builds of one app"
alt = "The same source builds for iOS and macOS."
kit = "names"
areas = "source apple"

[box]
source = { label = "Source" }
apple = { label = "iOS and macOS", heading = "nw", areas = "ios mac" }
ios = { label = "iPhone app" }
mac = { label = "Mac app" }

[[edge]]
from = "source"
to = "apple"
```

```console
$ tympan check case.toml --format text
case.toml: ok, 0 error(s), 0 warning(s), canvas 542 x 223
contrast, light: text on a fill 5.62 to 1 at the least ('apple.label'; needs 4.5), text on the paper 16.48 to 1 ('figure.title'; needs 3)
contrast, dark: text on a fill 7.46 to 1 at the least ('apple.label'; needs 4.5), text on the paper 15.98 to 1 ('figure.title'; needs 3)
```

More of what a kit can say: `tympan guide kit`.

## An animated GIF

Name the output `.gif`. A diagram's edges are traced one after another, in the order they are
written; a sequence draws one message at a time; a chart is a still. The GIF opens on the whole
figure and loops.

```console
$ tympan render lanes.toml -o lanes.gif
```
