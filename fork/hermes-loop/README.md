# hermes-loop — Deliberate execution loop for Hermes

A fork extension of [NousResearch/hermes-agent](https://github.com/NousResearch/hermes-agent)
that adds a structured deliberate execution cycle any AI can choose to use.

## What this is

A tool — not a harness, not a supervisor — that gives any AI a deliberate loop:
evaluate → research → plan → execute → judge → repeat or advance.

The AI picks it up by choice. It defines a master plan with ordered phases.
It works through them. The engine holds the record and advances the state machine.
When the AI is done, it puts the tool down.

## Architecture

Built as an extension of Hermes's existing `/goal` and `/loop` mechanisms:

- **GoalManager** gains phases with auto-chaining on pass
- **Four new tools** (`loop_plan`, `loop_eval`, `loop_status`, `loop_pivot`)
  register natively via `tools/registry.py`
- **Sqlite tables** (`loop_phases`, `loop_cycles`) track structured cycle records
- **A skill document** teaches the discipline
- **Restart recovery** — after any restart, the AI reads its own last cycle
  records so it picks up where it stopped

## Design decisions

See `research/out/HERMES_FORK_DECISIONS_20261026.md` for the full reasoning.

- No hard caps on pivots or nesting depth — show the count, AI decides
- Judge is advisory — deterministic gates carry the most weight
- AI can disagree with a verdict and say why (reasoning saved verbatim)
- Phase plans are YAML files the AI writes and edits
- Fork as a short commit series on top of upstream Hermes

## Governing principle

> "this is to help ai and not hinder them so all decisions should be
> made in such a way." — Justin

## Status

Prototype. Standalone module that demonstrates the loop engine patterns
extracted from Hermes. Ready to integrate into a full Hermes fork.
