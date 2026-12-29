# Sequence diagrams

Who takes part, left to right, and what is said, top to bottom, one message to a line. Tympan
measures every distance, derives the activation bars and checks the result. There is no grid: no
`areas`, no `[[edge]]` and nothing to place. A `[figure]` table with a `title` comes first.

## A request flow

```toml flow.toml
[figure]
title = "Booking a climbing lane"
alt = "A climber asks for a lane, the desk looks for a free one and takes payment."

[sequence]
lifelines = ["climber", "desk", "rota", "till"]
steps = '''
climber -> desk: a lane on Friday?
loop for each lane
  desk -> rota: is it free?
  rota --> desk: taken or free
end
desk -> desk: pick the quietest
alt a lane is free
  desk -> till: charge the fee
  till --> desk: paid
  desk --> climber: lane 3 is yours
else none is free
  desk --> climber: try Saturday
end
note over climber, desk: Lanes are held for ten minutes
'''

[box.climber]
label = "Climber"
color = "iris"

[box.desk]
label = "Front desk"
color = "blue"

[box.rota]
label = "Lane rota"
color = "jade"

[box.till]
label = "Till"
color = "orange"
```

```console
$ tympan check flow.toml --format text
flow.toml: ok, 0 error(s), 0 warning(s), canvas 545 x 702
contrast, light: text on a fill Lc 88.8 at the least ('note.lanes-are-held-for-ten-minutes'; needs Lc 75), text on the paper Lc 100.1 ('climber>desk.a-lane-on-friday'; needs Lc 75), lines Lc 56.3 ('rota'; needs Lc 30)
contrast, dark: text on a fill Lc 86 at the least ('loop.for-each-lane'; needs Lc 77.5), text on the paper Lc 89.6 ('climber>desk.a-lane-on-friday'; needs Lc 75), lines Lc 37.8 ('climber'; needs Lc 30)
reading:
  4 lifelines, left to right: Climber, Front desk, Lane rota, Till; 8 messages; frames: loop, alt
$ tympan render flow.toml -o flow.png
```

Then **open the PNG**. The desk has a bar from the climber's request to the answer, and the rota
and the till have one while they are asked.

## The lines

Write `steps` between `'''`, so that `\n` breaks a line of words. Indentation and blank lines
mean nothing; a line starting `#` is a comment. The first `:` ends the names.

| Line | Draws |
|---|---|
| `a -> b: words` | A message: a solid line |
| `b --> a: words` | A reply: a dashed line with an open head |
| `a -> a: words` | A message to oneself: a small loop |
| `loop words`, `opt words` | A frame, up to its `end` |
| `alt words`, `else words` | A frame of branches, up to its `end` |
| `note over a: words`, `note over a, b: words` | A note over one lifeline, or from `a` to `b` |
| `gap: words` | Time passing: the lifelines are dotted |

Groups nest, four deep at most. There are no numbered steps: write `1. ask` in the words. No
parallel branches. At most 32 participants and 400 lines.

## Participants

`lifelines` names them, left to right: lower case, digits, `_` and `-`. That is enough; a name is
then its own label. A `[box.<name>]` table may give it `label`, `note`, `color`, `shape` and
`symbol`, as for any box. Give each a `color`: its arrows and bars take it. Put participants that
talk most next to each other.

## Activation bars

You write nothing. A reply `b --> a` closes the latest unanswered `a -> b`, and `b` gets a bar
between the two. So **answer a call with `-->`** and the bars are right. A message with no reply
has none.

Under `alt`, each branch may answer the same call: the bar ends at each reply and starts again at
the top of the next branch, since only one branch happens.

Where that pairing is wrong, mark both ends: `a ->+ b: x` opens a bar on `b`, and
`b -->- a: y` closes it. Marked arrows are not paired. Each `+` needs its `-`, and one opened
inside a group closes inside it.

## When it is refused

```toml broken.toml
[figure]
title = "Saving a draft"

[sequence]
lifelines = ["app", "store"]
steps = '''
app ->> store: save
store -->> app: saved
'''
```

```console
$ tympan check broken.toml --format text
broken.toml: failed, 2 error(s), 0 warning(s)

error S025 bad-step at broken.toml:7:1
  `->>` is Mermaid's spelling of a message: write `app -> store: save`.
  fix: Write -> for ->> (line 7): tried, 1 error(s) left

error S025 bad-step at broken.toml:8:1
  `-->>` is Mermaid's spelling of a reply: write `store --> app: saved`.
  fix: Write --> for -->> (line 8): tried, 1 error(s) left
```

Mermaid's other habits are refused the same way, each with what to write: `participant`,
`activate`, `Note over`, `<br>`, `%%`, `autonumber`. `S026` is a group or a marked bar that does
not close; `S012` a name that is not in `lifelines`.

## Size

A wide sequence shown narrow has small words. State the page, `target = { width_px = 830 }` under
`[figure]`, and heed W014: shorten or break the words with `\n`, or take out a participant. The
lifelines move apart to hold the words; nothing is squeezed. `[figure]` also takes `title`, `alt`,
`theme`, `kit` and `math` (math between `$`: `tympan guide math`); `[colors]` works as in any
figure. A kit spaces a sequence in its `[sequence]` table (`tympan guide kit`).

## Refining and showing

`tympan check flow.toml --before old.toml --format text` says which steps came, went or moved.
`tympan render flow.toml -o flow.gif` draws one message at a time. `--theme dark`,
`--themes light,dark` and `md render` work as for any figure.
