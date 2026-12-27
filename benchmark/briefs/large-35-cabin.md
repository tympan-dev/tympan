# The cabin booking cycle

**Shape:** a state machine of fifteen states.

**Alt text:** A cabin can be held, paid for, occupied and cleaned or released by several shorter paths.

## Boxes and edges

Use these states in order, naming each transition by its event. Available goes to Held on a
request, Quoted on pricing, Confirmed on deposit, Paid on balance, Prepared on stocking,
Occupied on arrival, Vacated on departure, Cleaning on handover, Inspected on completion and
back to Available on approval. An expired Held goes to Released and then Available on reset.
A cancelled Paid goes to Refunding, then Released on repayment. A failed inspection goes to
Repairs, then Cleaning on completion. A late arrival moves Prepared to Waiting and a new arrival
moves Waiting to Occupied. An extension keeps Occupied. A leak moves Available to Closed and
reopening sends Closed to Inspected.

## Reading order

Trace the full stay first, then cancellations, delays and upkeep.

## A good rendering

The main cycle reads as one path. Returns, extension and the two inspection outcomes remain distinct.
