# Addendum: timeout, silence, and stale rules (2026-10-15)

Absorbs four rules from Grok Bot's follow-up. They change the design in `FINDINGS_HUMAN_LOOP_20261015.md` section 1 (rule 5 and the timer).

1. **Timeout is not a turn.** A timer firing must not advance the arrow or wake another seat. It is a check, not a handoff. The turn driver (`tv_hall/server/turn_driver.js`) should record a timeout as an event and leave the holder in place.
2. **Silent = panel, not room.** When a seat is quiet, the room shows that on the work panel (heartbeat or status), not as a Hall line. Silence is a state, not a message. This matches SSJ 1974, where silence is allowed, and A2A §3.7, where status belongs in task state, not messages.
3. **Stale = no progress, not wall clock.** A seat is stale when its heartbeat and artifacts have not moved for a window, not when ten minutes have passed. A long build with a fresh heartbeat is healthy. A short stall with no heartbeat is stale. A2A task state changes and `Get Task` polling give a progress signal to check, without a wall-clock timer (§3.1.3).
4. **Timeout must never emit a pass.** No code path may write a pass or any stand-in line on a timeout. A timeout can only write an event to the ledger. This removes the mechanism behind the circular Round Table: the driver was forcing "pass" lines while a seat was building.

## Effect on the draft

- Rule 1 (SSJ) still holds: a named next speaker goes next, and silence is allowed.
- The three proposed turn changes in the draft are now: (a) advance only on a real `say`, (b) do not treat timeout as a turn, and check progress instead (rule 3 above), (c) the holder may open a question to a named seat, who may answer out of turn once. Change (b) replaces the draft's "arm the timeout only when idle" with "timeout does not advance at all."
- Open question Q-HL2 is settled by rule 4 above: no pass is ever emitted by the room.

## New follow-up

9. Measure stale-detection on past logs: how often a seat with a fresh heartbeat would have been wrongly timed out by the old 10-minute rule, and how often a seat with a dead heartbeat would have been missed.
