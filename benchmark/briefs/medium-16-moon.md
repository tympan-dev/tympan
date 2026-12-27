# Night at the moon garden

**Shape:** a state machine with eight states.

**Alt text:** The garden opens after dusk, pauses in rain and closes after the last tour.

## Boxes and edges

Closed becomes Preparing at dusk. A passed inspection leads to Open, a failed one to Repairs;
a repair leads back to Preparing. Open goes to Touring when guests arrive. A shower moves
Touring to Sheltered; clearing returns to Touring. Another group keeps Touring active. The
last departure moves Touring to Sweeping, then to Locked when tidy and to Closed at dawn.
Label each transition with its trigger.

## Reading order

Follow a dry night before exploring the interruptions.

## A good rendering

The rain exchange, the repeat and the nightly cycle are three different paths.
