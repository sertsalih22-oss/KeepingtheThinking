# TechLead Handover Report: Variable Jump Height (2026-12-26)

*Written for this repository from the private project's working notes. Removed: combat and level details, branch details. Turkish original: [2026-12-26-variable-jump.tr.md](2026-12-26-variable-jump.tr.md).*

Previous report: Dec 23 (two movement fixes).

## Summary

- A short press gives a low jump, a long press gives the full jump. This holds for jumping from the ground and for jumping off a ladder.
- **For the first time the design is Mustafa Salih's too.** He made the design decisions on Dec 22, wrote all of the logic, and picked the multiplier by playing the game (`cargo run`). An AI assistant simulated the heights and listed some of the events that close the state; he approved that list.
- Commit: `623aca5`. `cargo test` in the game: from 551 to 573, all green. In this module: from 169 to 189.

## Behavior design

| Event | What happens |
|---|---|
| Jump from the ground or off a ladder | A fresh "jumping" state opens |
| Key released while rising | Gravity becomes 3 times stronger; the speed is not cut |
| Key pressed again in mid-air | Nothing; the "released" mark is never taken back |
| Apex, landing, grabbing a ladder, climbing a ledge | The state closes |
| Falling | Same as before |

The key counts as held as long as any of Space, W or the up arrow is down.

## Measurements

Calculated with the 64 Hz physics step. Height in tiles, by how long the key is held:

| Press | Height |
|---|---|
| ~16 ms | 1.16 |
| ~47 ms | 1.61 |
| ~62 ms | 1.82 |
| ~94 ms | 2.18 |
| ~125 ms | 2.48 |
| Held | 3.11 |

- **Choosing the multiplier:** it started at 2.5. In the game the difference felt too small, so 3.0 was chosen.
- **Limit:** above 3.16 the shortest tap falls below 1.11 tiles, and getting onto a 1-tile block is at risk. Two tests hold that limit on purpose.

## Architecture notes and invariants

1. **A state, not a timer:** `Player.jump` is an optional field that holds only a "released" mark. Same pattern as `roll` and `ledge_climb`.
2. **Read the state of the key, not the event:** the code asks "is it down now?", not "was it released this frame?". In a frame with no physics step the event is lost; the state is not.
3. **Order:** the apex check comes before gravity, so a player who hits the ceiling does not fall heavy for even one step.
4. **Early exit:** the ledge-climb close sits before the `continue`. That is the lesson from the Dec 23 bug.
5. The system order did not change.

## Two Judges

Two different models, Opus and Gemini, reviewed the tests and later Mustafa Salih's code. Neither saw the other's report. Gemini only read; the TechLead ran the experiments it asked for in a separate copy.

**Reviewing the tests (before any logic was written):**

| Problem | Found by | Outcome |
|---|---|---|
| The landing test also failed a correct solution | both | fixed |
| A wrong version that opens the state without a jump passed every test | Opus | test added |
| Changing the multiplier broke unrelated tests | Opus | fixed |
| Damage shortening a jump went unnoticed (game only) | Gemini | test tightened |
| The state closing one step late goes unnoticed (two places) | Gemini | true, but invisible in play; left alone |
| One way of writing it leaves the ledge close untested | Gemini | not a bug |

**Reviewing the code:** both approved, with no required fixes.

- Opus compared the code with a model it wrote separately from the rules, over 180,000 physics steps of random input: 0 differences. The multiplier was still 2.5 for that run.
- Both independently suggested the same simplification: the line that lowers the speed is written three times and could be one. It stays as it is for now.
- The "close the state when grounded" block changes nothing today; with it removed, every test stays green. Mustafa Salih kept it because it states the rule.

**Note:** in a blind trial two days earlier the second Judge missed the bar set in advance (at least 3 real findings the other had missed; it brought 2). Mustafa Salih ran both on this feature anyway.

## Tests

- 22 new tests in the game (`test_variable_jump_*`). 15 were red before the logic was written.
- The Builder tried 30 wrong versions, and in the end all 30 were caught. Two of them had passed the tests until the Judges found them.
- **20 of the tests are in this module.** One needs the damage system and one needs the game's input latch, so they stayed behind. The test for releasing the key in a frame with no physics step was adapted to the module's test setup.
- After the move, five deliberate breaks were tried in the module (across this feature and the Dec 23 fixes); all five were caught.

## Learning note (Mustafa Salih)

- **Guidance:** no dictation. He had the rule list in the markers, a flow diagram and the test names, and built the lines himself.
- **State and gravity:** written without code hints.
- **Releasing the key:** he answered two questions first, then wrote it.
- **Ladder:** he placed the two matching lines himself.
- **Predictions:** he correctly said in advance what the player would see if the state were not closed at the apex, and if it were not opened when jumping off a ladder.
- **A gap in the design:** the assistant's list also closed the state on damage, and he had approved it. Damage does not touch vertical speed, so a player hit during a short jump would have gone higher. The TechLead showed it with numbers; Mustafa Salih came back with a better rule: knockback should own the vertical speed itself.

## Still open

1. **Knockback:** it must write its own vertical speed and close the jump state when it starts.
2. **This module has no input latch:** a key pressed and released between two physics steps can be missed. Solved in the game.
3. Tapping Space while W is held gives a full jump. It follows from the rule; if it bothers players, the rule changes.
4. Reducing the gravity line to one.
