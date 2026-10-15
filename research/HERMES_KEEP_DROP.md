# Hermes: keep / drop

Source: Grok Bot study of NousResearch/hermes-agent, 2026-10-14, captured in `GrokBot/notes/ROOMS_PIPELINE_TRANSCRIPT_20261014.md` and `PRODUCT_RESEARCH_ORDER_20261014.md`. Not a drop-in of Hermes.

## Drop

- Child workers as threads inside one process.
- Restart kills them; job list marked unknown and never resumes.
- Throwaway children. House seats keep the same UUID.
- Hermes values (one-shot children) vs house values (durable seats, exact math later, no stolen logins).

## Keep (house shape)

- Jobs as their own services, not threads.
- Shared ledger of named jobs and next step.
- Check-in so a restart resumes from the ledger.
- Supervisor that nudges or restarts from where they left off (Unix systemd shape).
- A2A as a quiet background layer; Hall/IRC is the room you see.
- Deposit / soft-nudge / full-wake as three layers (biff), not one webhook.
- Worker is the real `claude` program on Max, Haiku bash seat, no company Read/Grep, no house tokens in git.

## How we keep going without stopping mid-ideal

- One named job at a time. Spine file + next step (cascade).
- Round table ON = focus on that job; OFF = free talk.
- Compaction does not delete Cloud sessions or git branches; cascade names them so working memory can find them.
- grok Cloud: `session_01SSJhXCnSt369v4FnTUik1X`, branch `grok/classification-scaffold`.
- Grok Bot holds the Hall table. Combine by PR. Nobody pushes master.

Language conversion / transpiler / full Hermes fork: research after this paper, not this commit.
