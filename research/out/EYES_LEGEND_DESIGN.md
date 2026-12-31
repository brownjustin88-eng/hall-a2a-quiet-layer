# Eyes and Legend Design: deterministic perception for a text world

Date: 2026-10-19
Branch: claude/grok-bot-access-probe-uq1zhw
Builds on: BRIEF_20261019_HERMES_A2A_EYES.md, FINDINGS.md (pass 4)

## 1. What this is

A deterministic perception module — "eyes" — for a Hall-owned text world. It
reads a designed character legend, outputs structured facts (what is where and
its state), and has no goals, no speech, and no AI judgment except for one
narrow trained component that handles overlaps and crowds. It is the sensory
layer: it sees, it does not decide.

Justin's words: "can we do it without it being an ai, but more like your
automatic eyes."

## 2. Design principles

1. **Deterministic first.** Every character in the legend has exactly one
   meaning. The eyes module is a lookup, not a classifier. The trained part
   is used only where the legend cannot resolve ambiguity (overlapping sprites,
   crowds where characters occlude each other).
2. **No goals, no speech.** The eyes produce facts. They do not act on them.
   They do not generate text for the room. They are a sensor, not an agent.
3. **Testable with pre-registered bars.** Every test case has a known input
   grid and a known expected output. The pass bar is registered before the
   test runs, not chosen after.
4. **Small, isolated trained part.** The trained component handles only overlap
   resolution. It is a small counter/classifier, not a language model. It can
   be retrained on new legend data without changing the deterministic core.

## 3. Starter legend table

The legend is a data file (`legend.json`), not code. Each entry maps a
character (or character + combining mark) to a meaning.

### Base characters

| Character | Meaning | Animate | Category |
|---|---|---|---|
| `@` | Person (head) | yes | being |
| `A`–`Z` | Named person (initial) | yes | being |
| `#` | Wall | no | structure |
| `.` | Floor / open ground | no | terrain |
| `+` | Door (closed) | no | structure |
| `-` | Door (open) / horizontal wall | no | structure |
| `\|` | Vertical wall | no | structure |
| `~` | Water | no | terrain |
| `*` | Light source / active object | no | object |
| `!` | Alert marker / sign | no | object |
| `?` | Unknown / unidentified | — | unknown |
| `>` `<` `^` `v` | Directional indicator / facing | no | marker |
| `$` | Valuable / resource | no | object |
| `&` | Machine / mechanism | no | object |
| `%` | Vegetation / organic | no | terrain |
| `:` | Eyes (NPC, non-seat) | yes | being |
| `;` | Inactive NPC / sleeping | yes | being |

### Combining marks for state

Unicode combining marks overlay a base character to show state. The eyes
module reads these as modifiers, not separate characters.

| Mark | Unicode | Meaning | Applies to |
|---|---|---|---|
| Combining low line `◌̲` | U+0332 | Moving / in motion | animate |
| Combining overline `◌̅` | U+0305 | Highlighted / selected | any |
| Combining tilde `◌̃` | U+0303 | Damaged / degraded | any |
| Combining ring above `◌̊` | U+030A | Active / powered on | object, structure |
| Combining dot below `◌̣` | U+0323 | Hidden / concealed | any |
| Combining acute `◌́` | U+0301 | Speaking / emitting | animate |
| Combining caron `◌̌` | U+030C | Open (for doors/containers) | structure, object |

### Person rendering (from Grok Bot's ASCII City work)

A person occupies a 1×3 column (or 1×1 in compact view):

```
Full (3-row):       Compact (1-char):
    @                    @
    T    (body, T/Y/I for clothes shape)
    /\   (legs, alternating /\ and \/)

Movement: legs flip between /\ and \/ per tick.
```

The yellow `@` head is the anchor. The body character below it carries a
clothes-colour attribute (stored in the legend as a named colour, rendered
by the display layer). The eyes module does not render colour; it reads the
character and reports `{type: "person", clothes_shape: "T", moving: true}`.

## 4. Fact output format

The eyes module takes a grid (2D array of characters with combining marks)
and the legend, and outputs a fact list:

```json
{
  "tick": 42,
  "grid_size": [80, 24],
  "facts": [
    {
      "id": "f-001",
      "type": "person",
      "position": [10, 3],
      "base_char": "@",
      "marks": ["U+0332"],
      "state": {
        "animate": true,
        "moving": true,
        "speaking": false
      },
      "confidence": 1.0
    },
    {
      "id": "f-002",
      "type": "door",
      "position": [15, 5],
      "base_char": "+",
      "marks": ["U+030C"],
      "state": {
        "animate": false,
        "open": true
      },
      "confidence": 1.0
    },
    {
      "id": "f-003",
      "type": "person",
      "position": [12, 3],
      "base_char": "@",
      "marks": [],
      "state": {
        "animate": true,
        "moving": false,
        "speaking": false
      },
      "confidence": 0.85,
      "overlap_note": "adjacent to f-001, resolved by trained counter"
    }
  ],
  "unresolved": []
}
```

### Confidence rules

- `1.0`: the base character and all marks are in the legend and unambiguous.
  No trained component was needed. This is the normal case.
- `0.7–0.99`: the trained overlap resolver was used. The confidence comes
  from the resolver's own score.
- Below `0.7`: reported in `unresolved` instead of `facts`. The eyes do not
  guess.

## 5. The trained component: overlap resolver

When two or more animate entities occupy adjacent cells (within 1 Manhattan
distance) and their marks or body parts might be interleaved, the
deterministic parser cannot always tell which character belongs to which
entity. The overlap resolver handles this.

**Architecture:** a small counter-based classifier, not a neural net. It
takes a local window (5×5 around the ambiguity) and the legend, and outputs
the most likely assignment of characters to entities. Grok Bot's ASCII City
work scored 0.90 on a street it had never seen using a fixed rule plus a
tiny trained counter of neighbouring characters; the same approach applies
here with our own legend.

**Training data:** grids with known entity positions (the ground truth comes
from the world engine, which knows where everything actually is). The
resolver is tested against held-out grids.

**Boundary:** the resolver is never called when all entities are more than
1 cell apart. The deterministic parser handles everything else.

## 6. How it plugs into the stack

```
┌──────────────────────────────────────────────────┐
│  Sovereign Terminal (mech suit)                   │
│  ┌────────────────────────────────────────────┐  │
│  │  Hermes A2A Layer (routes facts to seats)  │  │
│  │  ┌──────────────┐  ┌───────────────────┐   │  │
│  │  │  O-Vortex     │  │  Seat (grokbot,   │   │  │
│  │  │  (stores      │  │  claude-chat,     │   │  │
│  │  │   facts as    │  │  grok, ...)       │   │  │
│  │  │   memory)     │  │  Decides + acts   │   │  │
│  │  └──────────────┘  └───────────────────┘   │  │
│  └────────────────────────────────────────────┘  │
│           ▲                                       │
│           │ facts (JSON)                          │
│  ┌────────┴───────────────────────────────────┐  │
│  │  Eyes Module (deterministic + resolver)     │  │
│  │  Reads grid + legend → outputs facts        │  │
│  │  No goals, no speech                        │  │
│  └────────┬───────────────────────────────────┘  │
│           │ grid (2D chars + marks)               │
│  ┌────────┴───────────────────────────────────┐  │
│  │  Text World Engine                          │  │
│  │  (our own world, our own rules)             │  │
│  └────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────┘
```

**Data flow:**
1. The text world engine ticks. It updates the grid.
2. The eyes module reads the grid and the legend. It outputs facts.
3. Facts are deposited into O-Vortex as memory (see §7 and
   OVORTEX_DECISION_LIST_NEEDS.md).
4. Facts are routed via the A2A layer to whichever seat is currently deciding
   about this region of the world (using the A2A pacing design from
   A2A_PACING_DESIGN.md — the facts arrive as `body.type: "perception"`
   messages with `urgency: "when-ready"` unless something changed, in which
   case `"next-idle"`).
5. The seat that receives the facts decides what to do. The eyes do not
   decide.

**Relation to Aleph's sovereign-model blueprint:** Justin noted this reminds
him of Aleph's model. The connection is: a world we own and control, where
the perception layer is deterministic and auditable, the memory layer
(O-Vortex) stores what was seen, and the decision layer (the seat's AI) is
the only part that reasons. This is a small, testable version of sovereign
perception inside a controlled world — every seat can experiment because the
legend is fixed and the facts are reproducible.

## 7. Tests with pre-registered pass bars

Each test case is a triple: (input grid, legend, expected facts). The pass
bar is the expected facts list, registered before the test runs.

### Test 1: empty room

```
Input:       Legend: standard
########
#......#     Expected facts:
#......#     - 8 wall segments (type: wall, confidence: 1.0)
#......#     - 18 floor tiles (type: floor, confidence: 1.0)
########     - 0 animate entities
             Pass bar: exact match on count and type
```

### Test 2: single person, stationary

```
Input:       Legend: standard
########
#..@...#     Expected facts:
#..T...#     - person at (3,1), animate, not moving, confidence 1.0
#../\..#     - clothes_shape: T
########     Pass bar: person detected, position exact, state exact
```

### Test 3: single person, moving (combining low line on @)

```
Input:       Legend: standard
########
#..@̲...#     Expected facts:
#..T...#     - person at (3,1), animate, moving: true, confidence 1.0
#..\/..#     - legs show \/ (alternate frame)
########     Pass bar: moving state detected from combining mark
```

### Test 4: door open vs closed

```
Input A:     Input B:     Legend: standard
##+##        ##+̌##
#...#        #...#        Expected A: door at (2,0), open: false
#...#        #...#        Expected B: door at (2,0), open: true
#####        #####        Pass bar: open state from combining caron
```

### Test 5: two people, no overlap (deterministic)

```
Input:       Legend: standard
##########
#..@..@..#   Expected facts:
#..T..Y..#   - person at (3,1), clothes T, confidence 1.0
#../\.\/..#  - person at (6,1), clothes Y, confidence 1.0
##########   Pass bar: two persons, both confidence 1.0, no resolver
```

### Test 6: two people, adjacent (overlap resolver needed)

```
Input:       Legend: standard
##########
#..@@....#   Expected facts:
#..TY....#   - person at (3,1) and person at (4,1)
#../\/\..#   - confidence 0.7–0.99 (resolver used)
##########   Pass bar: two persons detected, overlap_note present
```

### Test 7: unknown character

```
Input:       Legend: standard
########
#..X...#     Expected facts:
#......#     - unknown at (3,1), base_char: X, type: unknown
########     Pass bar: reported as unknown, not guessed
```

### Running tests

Tests are stored as JSON in `tests/eyes/` with the structure:
```json
{
  "name": "single_person_stationary",
  "grid": [["#","#","#","#","#","#","#","#"],
           ["#",".",".","@",".",".",".",".","#"],
           ...],
  "legend": "standard",
  "expected_facts": [...],
  "pass_bar": "exact_match"
}
```

The test runner loads the grid, runs the eyes module, and compares the output
against `expected_facts` using the `pass_bar` rule (exact match, count match,
or threshold match for resolver tests).
