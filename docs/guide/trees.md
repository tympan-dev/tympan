# Trees and decisions

Write `to` (or `from`) as a list of box ids, or write one bare edge from the box to each of its
children. A list expands to one edge per id in the order written, copying every other key (except
`id` and `label`, which need separate `[[edge]]` tables). Where all the children stand on one side
of the box and start in one row (or column), the lines leave as one stem and part. There is no key
for it. The stem says that one thing goes to several places, or that one of several ways is taken.

So the edges fork when they carry no labels, or are all of one colour, or leave a `diamond`.
Labelled edges in different colours are different things, and each leaves by itself. Labels of a
fork stand on the branches' drops. Branches of different colours share a grey stem.

They also stay apart where a child is in another row or inside another container, where their
styles or heads differ, and where the figure could not be drawn with the stem: a whole fork, never
one branch. A `from_port`, `to_port`, `lane`, `via` or `trunk` takes its edge out, and the others
still fork. A box tall or wide enough to reach every child with a straight line
keeps those lines. `--geometry` names the `stem` each route shares.

## A tree

```toml figure.toml
[figure]
areas = """
.     library  .
veg   herbs    flowers
"""

[box.library]
label = "Seed library"

[box.veg]
label = "Vegetables"

[box.herbs]
label = "Herbs"

[box.flowers]
label = "Flowers"

[[edge]]
from = "library"
to = ["veg", "herbs", "flowers"]
```

## A decision

```toml figure.toml
[figure]
areas = """
shelf  shelf
hand   wait
"""

[box.shelf]
label = "On the shelf?"
shape = "diamond"

[box.hand]
label = "Hand it over"
color = "jade"

[box.wait]
label = "Join the waiting list"
color = "pink"

[[edge]]
from = "shelf"
to = "hand"
label = "yes"

[[edge]]
from = "shelf"
to = "wait"
label = "no"
```
