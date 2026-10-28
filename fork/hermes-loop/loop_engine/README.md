# loop_engine — archival prototype

This directory holds the original loop-engine prototype: the first draft of
phased execution before the code moved to `hermes_ext/`.

It is kept as a record, not as running code. The active implementation lives
in `hermes_ext/goal_phases.py`, `hermes_ext/tools.py`, and
`hermes_ext/schema.py`.

## Why no parent/child

The prototype explored sub-plans and parent/child goal hierarchies.
That pattern was dropped after deliberation. Justin's words:

> "I don't like the parent child thing at all to be honest. In the eventual
> future this is all a record of the individual."

One individual, one continuous history. No offshoots, no supervision trees.
The tool is for the AI that chooses to use it.
