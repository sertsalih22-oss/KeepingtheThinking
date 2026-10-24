# TechLead Handover Report: Roll Cancel (2026-10-12)

*Sanitized version of a handover report from the private project. Removed: level edits and room names, branch details. Turkish original: [2026-10-12-roll-cancel.tr.md](2026-10-12-roll-cancel.tr.md).*

Previous report: Oct 10 (movement update). This one adds two things: the roll can now be cancelled, and the horizontal reach measurement now includes ledge grabbing.

## Summary

- The roll can be cancelled. Mustafa Salih wrote the logic himself, tried it in the game (`cargo run`) and approved it. `cargo test`: 108/108 green.
- Commit: `b2139f8`.

## Horizontal reach correction

The first version of the Oct 10 report said a 5-tile gap could no longer be crossed. That was wrong: it had not accounted for ledge grabbing. That report was corrected in place.

| Case | Widest gap crossed |
|---|---|
| Jump only | 75 px (4.69 tiles) |
| Jump + grab the far ledge | 86 px (5.38 tiles) |

- 4 tiles: an easy jump. 5 tiles: only if the far corner can be grabbed. 6 tiles: cannot be crossed.

## Roll cancel: design

While rolling, either of two commands ends the roll, and the command is handled in the same physics step:

1. **Opposite direction key:** the roll ends and the player starts walking the other way in the same step.
2. **Jump (on the ground):** the roll ends and a full jump starts in the same step.

Limits:

- **No cancel under a low ceiling.** If there is no room to stand, the command is ignored.
- **A jump in mid-air does not cancel the roll.**
- **A cancelled roll still starts the 0.3 s cooldown,** so roll → cancel → roll cannot chain into an endless roll.
- **Shift + Space together:** the roll wins; a pending jump request is cleared when the roll starts.

## Architecture notes

- Cancelling is not a new state. It widens the guard on the existing exit: the condition for `stand` changed from `time_up` to `time_up || cancel`.
- "Same step" comes from the system order: `player_input` reads the key, `player_roll` ends the roll, and `player_gravity_and_jump` jumps in the same step. That makes the chain order even more important.
- The opposite-direction condition is `move_dir * roll.dir < 0.0`. Written with `!=`, a roll with no key held (`move_dir = 0`) ends after one step. Shown through deliberate breaking: 11 tests went red at once.

## Tests

- From 104 to 108. New: `test_roll_cancel_*` (5 tests) and `test_roll_start_clears_jump_pressed_on_the_same_step`.
- Two old tests were removed because the behavior changed on purpose.
- Seven deliberate mutations were tried; every one was caught by at least one test.

## Learning note (Mustafa Salih)

- The dictation was thinned in this task: he built both conditions (`wants_jump`, `cancel`) from the rule himself. He made one mistake (`roll_buffer` instead of `is_grounded`) and fixed it by asking why. He then opened the distinction between intent and ability himself, by asking "how do we know the intent from just being on the ground?"
- He predicted the result of a sabotage before running it. The direction was right, the field was wrong (`move_dir` gets reset, not `roll.dir`).
- Suggestion: he designs the next small task (for example variable jump height) from scratch, and TechLead only judges.

## Still open

1. Risk of missed key presses.
2. One helper for `half_size` + center.
3. Variable jump height.
4. Player damage and the `interrupt_ledge_climb()` hook.
