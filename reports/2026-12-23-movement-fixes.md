# TechLead Handover Report: Two Movement Fixes (2026-12-23)

*Sanitized version of a handover report from the private project. Removed: combat and level work, branch details, other open findings. Turkish original: [2026-12-23-movement-fixes.tr.md](2026-12-23-movement-fixes.tr.md).*

Scope: the night of Dec 4 (Builder and Judge ran unattended) and the fixes written between Dec 7 and Dec 23. The game stood at 531 tests before this; the combat and level work in between is not covered here.

## Summary

- Two movement bugs found by an agent's full code review are fixed. Mustafa Salih wrote both fixes.
- He tried them in the game (`cargo run`) and saw no problems.
- Commit: `2cebb12`. `cargo test` in the game: from 531 to 551, all green. In this module: from 149 to 169.

## Bug 1: no dropping through a platform while running

- **Symptom:** with A or D held, S + Space did not drop the player. They were back on top of the same platform 0.3 s later.
- **Cause:** on the first step of the drop the player is in the air with their feet just below the platform's top edge. Ledge grab saw the next platform tile as a ledge and pulled them back up.
- **The fix took three attempts:**

| Attempt | Result |
|---|---|
| No grab while the drop timer runs | The timer ends after 0.15 s; the player grabbed again on step 10 |
| No grab while overlapping a platform | Blocked normal grabs too; 10 tests broke |
| A `todown` state: opens when the drop starts, closes on landing | Worked |

- **Lesson:** how long a request lives is not how long the thing it started lasts. "Is it still happening?" is a question for a state, not a timer.

## Bug 2: timers froze while climbing

- **Symptom:** a jump pressed early in a ledge climb did not expire after 0.15 s. It fired by itself when the climb ended, 0.3 s later.
- **Cause:** `player_gravity_and_jump` skipped a climbing player with an early `continue`. The skipped part held the gravity code, but also the lines that count the timers down.
- **Fix:** both timers now count down at the top of the loop, before the early exits.
- **Lesson:** when adding an early exit, list what sits below it that must run in every case.

## Why the tests missed them

- Drop tests ran without ledge grab, and ledge tests ran without dropping. The new tests run both in the real `PlayerPlugin` chain.
- There was a ladder test, but it locked the bug in as correct behavior ("timers must not count down on a ladder"). Those two checks were removed.

## Tests

- 20 new tests: `test_drop_ledge_*` (10) and `test_frozen_timers_*` (10). 8 were red before the fixes; 12 guard behavior that must not change.
- The Judge found a wrong fix that passed every test: with `return` instead of `continue`, one dropping player also stopped every other player from grabbing. A test was added for it.

## Learning note (Mustafa Salih)

- **New lesson flow (his idea):** he sees only the symptom first and guesses the cause. Then a red test, the fix, and a lesson card.
- He guessed the cause correctly both times. In bug 2 he found the early `continue` and came up with the timer function himself. He later also saw where to call that function in a Claude Code suggestion.
- One item was added to the Judge's checklist: for every guard with an early exit, does the skipped code advance a timer?

## Still open

1. A player who drops through a platform, grabs a ladder and jumps off it cannot grab a ledge until they land. Whether that is wanted is undecided.
2. Variable jump height.
