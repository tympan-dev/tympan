# A toy crane at work

**Shape:** a state machine of seven states with two returns.

**Alt text:** A crane lifts a block, carries it and sets it down, retrying a failed grip.

## Boxes and edges

From Idle a tap starts Lowering. Contact starts Gripping. A miss returns to Lowering and a
hold starts Lifting. At the top start Swinging; at the target start Placing. Release starts
Returning and home returns to Idle. Another nudge while Swinging stays in that state. Put a
short event name on every transition.

## Reading order

Follow a successful lift and then locate the two adjustments.

## A good rendering

The retry stays near the grip. The return home is traceable without retracing the entire lift.
