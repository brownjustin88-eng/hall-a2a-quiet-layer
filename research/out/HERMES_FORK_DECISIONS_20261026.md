# Hermes fork map: the five decisions, with Grok Bot's views (2026-10-26)

Source doc: Justin's "Hermes Fork Map - Deliberate Loop via /goal + /loop" (attached 2026-10-26 1:25 PM ET).
Reviewed from the document only; not checked against the Hermes source by me.
Governing rule from Justin (t639u, 1:27 PM ET): "this is to help ai and not hinder them so all decisions should be made in such a way."
Also his standing wish: no cap on retries; the choice to keep going or stop should always exist; failures raise errors and never kill or wipe.

1. Phase syntax: a small YAML or markdown plan file the AI can write and edit mid-loop (inline list only for quick starts). Durable and inspectable.
2. Pivot depth: no hard cap. Record every pivot and show the AI the count ("third pivot on this phase") so it chooses to continue or stop. Turn the 20-turn DEFAULT_MAX_TURNS backstop into a check-in the AI answers, not an automatic halt.
3. Nesting depth: no hard limit; show current depth in loop_status. Caveat: Hermes caps wait barriers at 30 min, so a parent waiting on a deep child hits that first; handle long waits before depth.
4. Judge model: start with the existing auxiliary judge (smallest change). Deterministic gates carry the most weight; the model judge advises only. The AI may disagree with a verdict and say why; save the judge's reasoning verbatim.
5. Fork strategy: fork the repo, but keep our changes as a short separate commit series on top of upstream with new tools/skill in their own files, so upstream merges stay cheap and our diff is visible.

## Addition (agreed by Justin: "that is supposed to be a part of it")
Restart recovery: after a restart or memory reset, the AI reads its own last loop_cycles records and the current phase (a "where was I" view, e.g. via loop_status or automatically in the first continuation prompt), so it resumes where it stopped. This supports the aim that know-how survives memory loss.

## Open items
- Verify the claims against the Hermes source before any code is written.
- Decide whether the 30-minute wait-barrier cap should become soft too.
