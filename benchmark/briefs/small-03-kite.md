# A kite in the wind

**Shape:** a state machine with four states.

**Alt text:** A kite can climb, cruise, descend and fly again without touching the ground.

## Boxes and edges

The kite starts Grounded. Launch takes it to Climbing and a steady wind to Cruising. A gust
sends it back to Climbing; letting out string keeps it Cruising. Reel in to Descending, then
land to Grounded or catch wind to Climbing. Put the event on each arrow.

## Reading order

Show the ordinary flight first, then the alternatives.

## A good rendering

The loop stays with its state and the two directions between climb and cruise read as a pair.
