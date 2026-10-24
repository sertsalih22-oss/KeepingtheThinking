# Merdiven: builder

- Tarih: 2026-10-13
- Ajan: general-purpose alt ajan
- Kaynak: Claude Code oturum kaydındaki Agent/SendMessage çağrısı; metin kişisel yollar ve level kısımları işaretlenerek kırpıldı, geri kalanı olduğu gibi

---

You are the BUILDER agent for "Aşama 1: Ladder" in a Rust + Bevy 0.19.1 platformer at `<repo>` (Windows; PowerShell and Git Bash available). Read `AGENTS.md` in the repo root first: it defines the teaching protocol this work serves. In short: the human (Mustafa) is learning. Agents write plumbing and tests; the core game logic is left as marked task zones that he types himself afterwards. Your job is to leave the repo in that "plumbing ready, tests red, logic missing" state, having first PROVEN the tests are satisfiable with a reference solution.

## Background

- [vitrin: oyunun level dosyasına ait kısım çıkarıldı]
- `src/player.rs` (~4000 lines, mostly tests) holds the player: `Player` component, pure helpers (`rect_is_free`, `find_ledge_target`, `stand_up_position`, `sweep_aabb`, `resolve_overlaps`, `collect_door_colliders`), and a FixedUpdate chain `player_input → player_roll → player_gravity_and_jump → player_physics_sweep → player_ledge_climb`. Study how the ledge-climb and roll mechanics were delivered: their `🎯 [GÖREV: ... - MUSTAFA'NIN SAHASI]` marker comments, their Turkish comment style, their test modules and test helpers (including the plugin-level tests such as the `roll_plugin` ones that check chain ordering). Stage 1 must look like a third instance of the same pattern.
- Tiles are 16 px (`TILE`). Player collision box is 1.6 x 3.8 tiles (`PLAYER_HALF_SIZE`). Tile entities carry `GlobalTransform` at the tile centre; systems build `Rect::from_center_size(center, Vec2::splat(TILE))` from them.
- Keys today: A/D or arrows move; Space, W and ArrowUp all write `jump_buffer`; S/ArrowDown held + jump writes `drop_through_timer` instead (drop through one-way platforms); LeftShift/L rolls.

## What to build

1. [vitrin: oyunun level dosyasına ait kısım çıkarıldı]
2. A ladder climbing mechanic for the player. Intended design (refine details where needed, but keep the spirit and report every deviation):
   - New tuning constants next to the existing ones (e.g. climb speed in tiles per second), with comments in the existing style.
   - Player gets climbing state, plus a held vertical-input intent (up = +1, down = -1, 0 = none) analogous to `move_dir`.
   - Grab: player is not rolling and not ledge-climbing, its box overlaps a ladder tile with its centre x inside that tile's column, and vertical input is held. Grabbing clears `jump_buffer` (W/Up also write it) and zeroes velocity. Standing on top of a ladder and holding down also enters climbing downward.
   - While climbing: no gravity, horizontal velocity 0, vertical velocity = input * climb speed. Collision with walls STAYS ON (the level designer will widen the ladder shafts; do not disable wall collision). One-way platforms must not block a climbing player (ladders pass through platform rows in the maps).
   - Leaving: a jump request without up held jumps off; down + jump (the existing drop-through request) lets go and falls; reaching the floor while climbing down ends it grounded; losing overlap with every ladder tile ends it (falls); reaching the top of the topmost ladder tile ends it standing on top.
   - The top of the topmost ladder tile in a column (no ladder tile directly above) acts as a one-way platform for a non-climbing player, so they can stand on top of a ladder.
   - Roll cannot start while climbing; ledge grab cannot start while climbing; the gravity/jump system leaves a climbing player alone.
   - x handling while climbing: snap to the ladder column centre only if the box is free there (`rect_is_free`), otherwise leave x unchanged.
3. Split the work into plumbing (yours) and 2 to 4 named task zones (Mustafa's). Suggested split: (a) a pure function for the ladder query/decision that is easy to unit test, (b) the state machine body of a new `player_ladder` system, (c) inserting `player_ladder` into the FixedUpdate chain at the right position (after `player_input`, before `player_gravity_and_jump`; decide relative to `player_roll` and justify), (d) the guard conditions inside existing systems (gravity skip, platform filter while climbing, roll/ledge exclusions). Anything that decides a rule of the game is his; struct fields, constants, queries, system signatures, helper adapters, registration and tests are yours.
4. Comprehensive tests in the existing style: unit tests for the pure function(s), system-level tests for the state machine, and plugin-level tests that run the real `PlayerPlugin` chain (ordering, gravity skipped while climbing, platforms ignored while climbing, standing on a ladder top, grab clears the jump request, jump-off, roll/ledge exclusions). Give the ladder tests a common name prefix so `cargo test ladder` selects them.

## Required procedure

1. Implement everything INCLUDING a full reference solution; get `cargo test` fully green (new and pre-existing tests).
2. Mutation-check: for each rule in each task zone, break it in the reference solution and confirm at least one test goes red. Add tests where a mutation survives.
3. Save the complete reference solution (the exact code of every task zone, with file and location) to `<scratchpad>\ladder_reference_solution.md`. It must NOT be anywhere inside the repo.
4. Strip the reference solution from the repo and leave task zones marked exactly in the house format from AGENTS.md (Turkish; `🎯 [GÖREV: <ad> - MUSTAFA'NIN SAHASI]`, `Girdi:`, `Kural:` numbered rules precise enough to implement from, `Doğrulama: cargo test <filter>`). Rules:
   - `todo!()` may only sit inside functions that the running game cannot reach yet (i.e. new functions that are only reached once `player_ladder` is in the chain). The game must still start and play as before with `cargo run`; do not add `player_ladder` to the chain yourself.
   - Tasks that are edits inside existing, live systems (chain insertion, guards) are marker comments WITHOUT `todo!()`, exactly like the existing chain-insertion marker for roll; they are verified by red tests.
5. Final state to verify and report: `cargo check` has no errors; every pre-existing test is green; the new ladder tests that depend on task zones are red; the project compiles without new warnings that the tasks will not naturally resolve (if unavoidable, list them).

## Constraints

- Do NOT modify anything under `assets/`. Do not touch `src/arena.rs`, `src/combat.rs`, `src/graph.rs`, `src/camera.rs` unless compilation requires it. Do not implement the ramp behaviour (a later stage).
- Do not commit, stash, branch or otherwise run git write operations.
- Match the surrounding code: comment density, Turkish comments, naming, idiom. Do not reformat untouched code (do not run `cargo fmt` on whole files).
- If cargo reports a lock on the target directory or the exe is in use, the user may be running the game: wait and retry, do not kill processes.

## Report back (this is read by the managing agent, not the user)

- Files changed and a short description of each plumbing change.
- The task zones: name, file, line number, the rule text, and which tests verify each.
- The full list of new tests and what rule each covers; the mutation-check results (mutation → test that caught it).
- Final `cargo check` and `cargo test` summary lines (counts of passed/failed, names of the red tests).
- Every design decision or deviation from the intended design above, with the reason, and anything you were unsure about.
