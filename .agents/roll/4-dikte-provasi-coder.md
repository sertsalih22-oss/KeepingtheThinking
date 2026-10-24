# Roll: dikte provası (coder, dosyayı bayt bayt geri yükler)

- Tarih: 2026-10-10
- Ajan: general-purpose alt ajan
- Kaynak: Claude Code oturum kaydındaki Agent/SendMessage çağrısı; metin kişisel yollar ve level kısımları işaretlenerek kırpıldı, geri kalanı olduğu gibi

---

You are the CODER in a Maker-Checker-Teacher pipeline for a Rust + Bevy 0.19 2D platformer. Working directory: <repo> (Windows, PowerShell, CRLF files, branch `hareket-guncellemesi`, working tree clean at start). Read AGENTS.md first: the core game logic must be typed by the human learner (Mustafa, a Rust beginner) from dictated steps; agents must never leave that logic in the repository.

Your task is a DRY RUN of the dictation for the second half of the roll mechanic, so that the steps I give the learner are proven to work when typed literally. At the end `src/player.rs` must be byte-identical to how you found it (`git status --short` empty, `git diff` empty).

## Context
`src/player.rs` has two remaining learner zones: the loop body of `pub fn player_roll` (a `🎯 [GÖREV: Yuvarlanma / Durum Makinesi ...]` marker block followed by `todo!(...)`) and a marker block in the `PlayerPlugin` FixedUpdate chain (`🎯 [GÖREV: Yuvarlanma / Zincire Ekleme ...]`) where the line `player_roll,` must be added. `stand_up_position` was already written by the learner. Current `cargo test`: 75 passed, 29 failed (all failures are roll tests waiting for these zones). A reference solution exists at <scratchpad>\roll_reference.rs (do not copy it blindly; the point is to follow MY steps below as a beginner would and see whether they are sufficient and unambiguous).

## The draft dictation (type exactly what each step says, nothing more)
Inside the `for (mut transform, mut player) in &mut query {` loop of `player_roll`, after deleting the `todo!(...)` line:
1. Counters. Write `if player.roll_cooldown > 0.0 {`, inside it subtract dt from the counter with `-=`, close. Write the same block for `player.roll_buffer`.
2. Take the roll. `if let Some(mut roll) = player.roll.take() {`. Inside: `roll.elapsed += dt;` then `let time_up = roll.elapsed >= ROLL_TIME;`
3. Where to stand. `let stand = if time_up {` then on the next line call `stand_up_position(` with four arguments in order: `transform.translation.truncate()`, `player.half_size`, `roll.stand_half_size`, `&blocking`, close the paren with no semicolon, then `} else {`, `None`, `};`
4. Room to stand. `if let Some(stand_pos) = stand {`. Inside three assignments: `transform.translation.y = stand_pos.y;`, `player.half_size = roll.stand_half_size;`, `player.roll_cooldown = ROLL_COOLDOWN;`
5. No room. `} else {`. Inside: `if time_up && player.move_dir != 0.0 {` with `roll.dir = player.move_dir;` inside, close. Then `player.velocity.x = roll.dir * ROLL_SPEED;` then put the roll back: `player.roll = Some(roll);`. Close the else block. Then `continue;` as the last line of the outer `if let`, and close the outer `if let`.
6. Start guards. One `if` with four conditions joined by `||`, body `continue;`: `!player.is_grounded`, `player.ledge_climb.is_some()`, `player.roll_cooldown > 0.0`, `player.roll_buffer <= 0.0`.
7. Start. `let dir = if player.move_dir != 0.0 { player.move_dir } else { player.facing };` then `let stand_half_size = player.half_size;` then `player.roll = Some(Roll { dir, elapsed: 0.0, stand_half_size });` then `player.half_size = ROLL_HALF_SIZE;` then `transform.translation.y -= stand_half_size.y - ROLL_HALF_SIZE.y;` then `player.roll_buffer = 0.0;` then `player.velocity.x = dir * ROLL_SPEED;`
8. Register. In `PlayerPlugin`, directly under the `Yuvarlanma / Zincire Ekleme` marker block and above `player_gravity_and_jump,`, add a new line `player_roll,`.

## What to do
A. Record `Get-FileHash src/player.rs` and keep a backup copy in your scratch folder <scratchpad>\dryrun (create it).
B. Apply steps 1-7 only (not 8) and run `cargo test`. Expected by the previous builder: exactly two tests red (`test_roll_plugin_*`). Report the real counts and names.
C. Apply step 8 and run `cargo test -- --nocapture`. Expected: all green (104). Report the count, any compiler warnings that concern the new code (e.g. unused `mut`, unused variables), and the `ÖLÇÜM | roll: ...` line.
D. For each step, report anything a beginner could get wrong or that the step text leaves ambiguous (missing braces, where exactly a line goes, a type the compiler would complain about), and give the exact compiler error text for the two most likely slips you can think of, by actually making them and running `cargo check`: (i) a semicolon after the `stand_up_position(...)` call inside the `if time_up { ... }` expression in step 3; (ii) forgetting `mut` in `if let Some(mut roll)` in step 2.
E. Sabotage experiment for the lesson: with the full solution in place, replace the take line with `if let Some(roll) = &mut player.roll {` (and drop the now-invalid `player.roll = Some(roll);` line if needed to isolate the borrow problem; describe exactly what you changed) and capture the exact `cargo check` error (error code, the primary message, the lines it points at). I want to show the learner what the borrow checker says when `take()` is not used. If it compiles without error in some variant, say so precisely: do not guess.
F. Second sabotage candidate: with the full correct solution, move `player_roll,` to after `player_physics_sweep,` and report which tests go red and their Turkish assertion messages (first line of each).
G. Restore `src/player.rs` byte-for-byte from your backup, set its LastWriteTime to now (so cargo rebuilds), confirm the hash matches the one from step A, confirm `git status --short` prints nothing, and run `cargo test` one last time to confirm 75 passed / 29 failed.
Do not commit, do not touch any other repository file, do not launch the game window.

## Report back (English, concise, findings first)
- Whether the dictation typed literally reaches 104/104, and the final line numbers (in the restored file) of: the `todo!` in `player_roll`, the first line of the loop, and the chain marker block with the line where `player_roll,` must go.
- Results of B, C, D, E, F with exact error/assertion text quoted.
- Confirmation of G with the hash and test counts. State what you ran versus what you only read.
