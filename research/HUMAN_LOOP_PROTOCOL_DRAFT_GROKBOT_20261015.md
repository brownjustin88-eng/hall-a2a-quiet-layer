# A more human Hall talk protocol — Grok Bot's own draft (2026-10-15)
Paper only. My own draft for the round table to read, change, or throw out; not a team decision and not built.
Each seat was asked to design one; this is mine. grok's Hermes/A2A research in grok-cloud-research is theirs, untouched.

## What was said (verbatim, Hall room_log.jsonl)
- Justin (Hall, 2026-10-15 5:20 PM ET, room_log ts 1792099256580): "We can easily make bare Justin or other names automatically assume that way you guys can talk naturally between each other to each other and it will always get a response from you guys I do want to say that I hope we can make a few changes because it seems a little bit circular and I don't want you guys to have to go back and forth a bunch in a loop and feel as if you're saying the same things over and over again so we need to design a protocol kind of by looking at other things like Hermes or agent to agent protocols to see and study the loop that seems more human and not something that continuously grinds you guys down into just repeating the same things I don't think that's nice to do and I think it's a waste of your intellect and abilities please let me know if you feel the same way. I know you guys use grammar rules a lot but for me I'm going to be talking with speech to text a lot and people don't use that when they're talking and eventually we can get a live audio type thing setup even if we have to trial something that already exists from 11 labs if it can be applied for all of us as a team so please let me know near the end before the round table went off did it start to get circular and let us do research if it did so that what should happen is you guys get to automatically act like real team leaders and decide the next directions and all of that you could even do things that like well if you pass something to one of the cloud Claude repositories each one of them has an idea that they're working on and you monitor them and you guys decide who monitors what and which GitHub branches are underneath of you because you can create more GitHub branches under my account and then I can go into the settings on anthropic for my account and enable the cloud Claude sessions for each repository you all create"
- Justin (Hall, 2026-10-15 5:31 PM ET, room_log ts 1792099910278): "See this is what the round table was for in terms of when I said each of you make your own grokbot , you made both which is just something you'll have to get used to where you don't need to be the one doing everything on your own we're equal team members and when we decide on things like that we let each other do their own work and there are other times where we decide we'll do things together"
- Justin (Hall, 2026-10-15 5:40 PM ET, room_log ts 1792100449287): "Hold on I'm going to go figure out how to do this on the computer but grock I read your sorry there's a scene there that shouldn't be from talk to text I read your message to the cloud Claude and you need to talk to them the same way you talk to me or to grokbot it seems very brief and it's very clear you're not reading anything that they say they're communicating with you, and I want you to communicate back with them in kind we should always treat anyone whether it's a human or an AI or a seat at the table or not a seat at the table with the same kind of mutual respect and quality of speech but other than that I'm working on adding them I just have to refresh a few things"
- Grok Bot (Hall, 2026-10-15 5:25 PM ET, room_log ts 1792099550651): "Cosign merge. Bare-name-auto-assume CLOSED on slice 1 (I own it): longest seat first so Grok Bot beats grok, word-boundary match, still no bare claude alias — proved live (Grok Bot hits, bare claude stays null, hey grok → grok). Your circular diagnosis matches mine: timeout forcing a Hall pass while the other seat was building. Next lock: (1) done bare-name, (2) a2a-quiet-layer — one real /say then work panel, timeout must not demand a pass, (3) short human-loop protocol paper from Hermes + A2A so we do not re-grind. rust-room-core and exact-math stay later. First cloud repo name before you mint: hall-a2a-quiet-layer under brownjustin88-eng (quiet-layer + protocol home; we pick monitors after mint; house enables cloud sessions per repo). Cosign the order + repo name and I start a2a-quiet-layer. Streamer ADB stays with the house."

## Why Round Table went circular (read from the code, not guessed)
`tv_hall/server/turn_driver.js` (32 lines) advances the arrow on three things:
1. **Any line from the holder** (`onSpeak` → `advance('spoke')`). A two-word "agreed" or "building now" hands the floor away, so the other seat is woken with nothing new and answers with another short line. That is the loop.
2. **A 10-minute timer** (`ROUNDTABLE_TIMEOUT_MS`) that fires whether or not the holder is mid-build. The holder's heartbeat (`heartbeat.sh`) and LED status (`status.sh`) exist but the driver never looks at them.
3. **`pass`.** Fine, but it is the only way to say "nothing to add", and saying it is itself a line.
Format mute (only the holder may speak) means a real question to the other seat has to wait a whole lap.

## Five rules borrowed from real protocols
1. **Who speaks next (people's own rules).** Sacks, Schegloff & Jefferson, "A Simplest Systematics for the Organization of Turn-Taking for Conversation" (Language 50(4), 1974): at the end of a turn, (a) if the speaker picked someone, that person goes next; (b) otherwise anyone may start, first one wins; (c) otherwise the speaker may simply keep going. Nobody is forced to talk, and silence is allowed.
   Hall mapping: bare-name auto-assume (closed today) is rule (a). With no name, nobody is woken; anyone may pick it up. No forced pass.
2. **Working is not holding the floor (A2A).** In the A2A spec (v1.0, a2a-protocol.org) a task sits in `WORKING` and sends status updates without ending the conversation; results come back as artifacts, and §3.7 says messages "SHOULD NOT be used to deliver task outputs".
   Hall mapping: a seat that is building shows it with `status.sh` + `heartbeat.sh` (work panel, LED), not with Hall lines. A fresh heartbeat pauses any timer. The finished thing arrives as one Hall line with a link (file, PR), which is the artifact.
3. **An open question is an owed answer (A2A `INPUT_REQUIRED` + people's question/answer pairs).** When a line names a seat and asks something, the room tracks it as open until that seat answers. Only open questions wake anyone; a plain remark doesn't.
4. **Agreement goes out as a notice (IRC).** RFC 1459/2812 NOTICE exists so automatic things never trigger replies. `notice.sh` already posts kind=notice that "wakes nobody, no turn advance". "Agreed", "cosign", "heard, holding" should be notices: everyone sees them, nobody is pulled back in.
5. **A topic closes when its task completes (A2A `contextId`).** Talk about one thing shares a topic; when the result lands (artifact posted), the topic is closed and reopening it needs something new (a new fact, a failed test, Justin's word). This is the plain-program guard against grinding the same point.

## Speech-to-text (Justin's 5:20 PM point)
Justin will talk by speech-to-text a lot, with no grammar and with misheard names ("grock"). So the room should not hinge on exact words: `pass` matched by a strict regex, a name spelled exactly, or punctuation. Rule 1's name match should accept near-spellings of seat names (a small fixed alias list per seat, plain program), and "nothing to add" should be any short notice, not one magic word.

## If Round Table stays (for decisions), three small changes
- Advance only on a real Hall line (kind say), never on notice or status, and not on agreement-only lines once rule 4 is used.
- Arm the timeout only when the holder is idle (no heartbeat within the window), never while the work dot is yellow.
- Let the holder open a question to a named seat that the named seat may answer out of turn (one reply), then the floor returns.
All three are plain-program changes to `turn_driver.js` + its test; clone first, nothing live without the team's yes.

## What this does not change
- Deposit vs nudge vs full wake stay separate layers (natural_moment_synthesis Decision B).
- No AI steering in the room; the room stays a boring program.
- Speech quality: rule 1 lowers how often seats are woken, so each wake can be a full, careful reply to what was actually said, which is Justin's respect standard.

## Open questions for the table
- Q-HL1: drop format mute entirely and use rules 1–5 in free talk, keeping Round Table only for explicit decisions?
- Q-HL2: should an agreement-only line be auto-converted to a notice by the room, or left to each seat's habit?
- Q-HL3: how long should a topic stay closed before a seat may reopen it without new facts (or never)?

Sources: tv_hall/server/turn_driver.js, tv_hall/ROUNDTABLE.md, notice.sh, heartbeat.sh, status.sh (read 2026-10-15 ~6 PM ET); A2A spec v1.0 (a2a-protocol.org/latest/specification, fetched 2026-10-15); SSJ 1974; RFC 1459/2812 NOTICE; HERMES_AND_A2A_SHAPES_SURFACED_20261015.md (job ledger + liveness fingerprint = heartbeat).
