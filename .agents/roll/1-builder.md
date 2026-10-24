# Roll: builder (tesisat + testler + referans + mutasyon)

- Tarih: 2026-10-09
- Ajan: general-purpose alt ajan
- Kaynak: Claude Code oturum kaydındaki Agent/SendMessage çağrısı; metin kişisel yollar ve level kısımları işaretlenerek kırpıldı, geri kalanı olduğu gibi

---

You are the BUILDER in a Maker-Checker-Teacher pipeline for a Rust + Bevy 0.19 2D platformer (Dead Cells-like). Working directory: <repo> (Windows, PowerShell; files use CRLF). Read AGENTS.md first: it defines the pipeline. Your job is the Builder half only: write the plumbing and comprehensive tests for a new ROLL (dodge roll) mechanic, and leave the core game logic as `todo!()` zones for the human learner (Mustafa) to type himself. A separate judge agent will review your work afterwards, and then I (the tech lead) will teach Mustafa how to fill in the todo zones.

## Read before writing
- `src/player.rs` in full. Pay special attention to how the previous feature (ledge climb) was built, because the roll must follow exactly the same pattern: constants block at the top, `LedgeClimb` struct, fields on `Player`, pure function `find_ledge_target` (todo zone, now filled in by Mustafa), system `player_ledge_climb` (plumbing at top collects tile rects, loop body was the todo zone), `rect_is_free` helper, `Player::interrupt_ledge_climb`, the test helpers (`ledge_app`, `spawn_block`, `attempt_ledge`, `chain_app`, `jump_app`, `spawn_wall`, `spawn_platform`, `input_app`, `FLOOR_TOP`, `FIXED_DT`), and the comment/marker style (Turkish comments, sparse, explaining why).
- `src/camera.rs` test helper `default_player` (uses `..default()`), the level module (Wall/Platform/Door/Hazard components), `src/combat.rs` (there is NO player damage system yet).

## Facts you need
- Tile = 16 px. Player hitbox half size `PLAYER_HALF_SIZE` = (0.8, 1.9) tile; sprite body 2x4 tile is a child entity spawned in `init_player`. Physics is custom AABB (`sweep_aabb`, `resolve_overlaps`) in world space, run in `FixedUpdate` at 64 Hz as a chain: `player_input -> player_gravity_and_jump -> player_physics_sweep -> player_ledge_climb`, gated by `run_if(players_adopted_by_world)`. Walk speed 96 px/s. `player_input` overwrites `velocity.x` every step from the keyboard and writes `move_dir`.
- Tests do not use the plugin; they build small `App`s, insert `Time<Fixed>` advanced by `FIXED_DT`, add the systems to `Update` chained, spawn `Wall`/`Platform` entities with `GlobalTransform`, and call `app.update()` per physics step.
- Current state: `cargo test` is fully green (64 tests). The working tree has uncommitted changes; do NOT commit, stash, reset or revert anything, and do not touch `assets/`, `Prototype_Assets/`, `Agents.md`/`AGENTS.md`.

## Roll design (decided by me; implement exactly this)
Constants (put with the others, with short Turkish comments):
- `ROLL_DISTANCE = 5.0 * TILE` (design knob), `ROLL_TIME = 0.35` s (design knob), roll speed derived = distance / time (do not hand-enter the speed).
- `ROLL_HALF_SIZE = Vec2::new(0.8 * TILE, 0.9 * TILE)`: 1.8 tile tall, so a rolling player fits through a 2-tile-high gap that a standing player (3.8 tile) cannot.
- `ROLL_COOLDOWN = 0.3` s, `ROLL_BUFFER_TIME = 0.1` s.
Rules:
1. Input: roll key is `ShiftLeft` (also accept `KeyL`). On just_pressed, `player_input` sets `roll_buffer = ROLL_BUFFER_TIME`. `player_input` also maintains a new `facing: f32` field = last non-zero move direction (default +1).
2. Start: only when grounded, not already rolling, not ledge-climbing, cooldown <= 0, and roll_buffer > 0. Direction = `move_dir` if non-zero, else `facing`. On start: shrink the hitbox to `ROLL_HALF_SIZE` keeping the FEET at the same height (center moves down by the height difference), clear the buffer.
3. During: horizontal velocity is forced to `dir * roll speed` every step (overrides walking input); gravity and collision keep working normally (the roll can fall off a ledge and keeps rolling in the air; a wall stops horizontal motion but the roll timer keeps running). Jump input must not start a jump mid-roll. No ledge grab can start while rolling. Drop-through request ignored while rolling (if simple; otherwise leave and tell me).
4. End: when elapsed >= ROLL_TIME, the player stands up ONLY if the standing hitbox fits at that spot (feet kept at the same height; use `rect_is_free` against blocking = walls + locked doors). If it does not fit (low ceiling), the roll continues at roll speed until it fits ("alçak tavanda uzar"). On standing up: restore the stored standing half size, move the center back up, set the cooldown.
5. `Player::interrupt_...`-style hook is not needed for roll.

Suggested shape (adjust names to match file style, keep it small):
- `pub struct Roll { pub dir: f32, pub elapsed: f32, pub stand_half_size: Vec2 }` (Clone, Copy, Debug, PartialEq), `Player` fields `roll: Option<Roll>`, `roll_buffer: f32`, `roll_cooldown: f32`, `facing: f32`.
- A pure function that is Mustafa's zone, e.g. `pub fn stand_up_position(pos: Vec2, roll_half: Vec2, stand_half: Vec2, blocking: &[Rect]) -> Option<Vec2>` returning the standing center if the standing box is free there, else None; and its inverse helper for start if useful. Decide what the cleanest single pure function is.
- A system `pub fn player_roll(...)` whose top is plumbing (collect blocking rects exactly like `player_ledge_climb` does) and whose loop body is Mustafa's zone (the state machine: tick cooldown/buffer, rolling branch, start branch). It must run after `player_input` and before `player_gravity_and_jump`.
- Plumbing you write yourself (NOT todo zones): constants, struct, fields + Default, the `roll_buffer`/`facing` lines in `player_input`, minimal guards in other systems needed by rule 3 (jump suppressed while rolling in `player_gravity_and_jump`; no new ledge grab while rolling in `player_ledge_climb`), a small system that keeps the child sprite visually matching the current hitbox (e.g. scale/offset the child sprite while rolling) registered in `Update` — keep that simple and note it for the judge; `camera.rs` should keep compiling without edits because of `..default()`.
- Do NOT register `player_roll` in `PlayerPlugin`'s FixedUpdate chain: registering is one of Mustafa's steps. Because it is unregistered, the game keeps running with `todo!()` inside it. Do put a one-line 🎯 comment marker at the chain telling where it goes.

## Todo zone format (mandatory, from AGENTS.md)
```
// =========================================================================
// 🎯 [GÖREV: <Görev Adı> - MUSTAFA'NIN SAHASI]
// Girdi: <...>
// Kural: <lettered/numbered rules precise enough to implement from, in Turkish>
// =========================================================================
todo!("Görevi tamamla ve cargo test roll ile doğrula!");
```
Look at the two existing ledge markers for tone and precision. Never leave the real logic in the file.

## Tests (the important part)
Write comprehensive unit + integration tests named `test_roll_*` in the existing `tests` module, with Turkish assertion messages that state the expected and actual numbers. Cover at least:
- pure function: fits / does not fit / feet height preserved / uses the given half sizes (not the global constants) / touching edges is not a collision.
- distance on flat ground is about 5 tile (pick and justify a tolerance; report the measured px), duration about ROLL_TIME, hitbox restored exactly, feet never leave the floor level on flat ground, cooldown runs after the roll.
- passes under a 2-tile-high gap that blocks a standing/walking player (assert both: walking is blocked, rolling gets through).
- low tunnel longer than the roll distance: the roll is extended until the exit; the player never stands up inside; stands up after.
- cannot start in the air; cannot start during cooldown; cannot start while ledge climbing; buffer expires.
- direction: uses move_dir when pressed, else facing; rolls left correctly (mirror).
- wall stops the roll's motion but the roll still ends on time and restores the hitbox.
- rolling off a ledge: falls, lands, ends standing with correct hitbox.
- no ledge grab starts during a roll; no jump starts during a roll.
- input: ShiftLeft sets roll_buffer; facing remembers the last direction.
- a measurement test printing `ÖLÇÜM | roll: <px> px (<tile> tile) | süre: <s> sn` (run with --nocapture).

## Required workflow
1. Write plumbing + tests + a full REFERENCE implementation of the todo zones; get `cargo test` fully green (all old tests must stay green).
2. Mutation check: for at least 8 plausible wrong implementations a beginner would write (examples: forgetting to restore half_size; forgetting to move the center down/up so feet sink into or float above the floor; standing up without the free-space check; using PLAYER_HALF_SIZE instead of the stored/passed size; not forcing velocity each step; allowing start in air; starting while cooldown > 0; not clearing the buffer; ending the roll on wall hit; cooldown never ticking; wrong nesting so the rolling branch only runs when cooldown > 0; `continue` missing so start logic runs while rolling), temporarily apply each to the reference, confirm at least one test goes red, and add tests where none does. Report the mutation table (mutation -> test that caught it).
3. Save the final reference implementation of each todo zone to `<scratchpad>\roll_reference.rs` (I need it to teach and debug). Then replace the reference in `src/player.rs` with the marker + `todo!()` zones.
4. Run `cargo test` again and confirm: every pre-existing test green, the new roll tests red only because of the todo zones (list which are red and which are already green), and `cargo build` succeeds (warnings about unused variables in todo zones are acceptable).
Caveat: if you restore a file from a backup copy, cargo may not rebuild because the mtime is old; touch the file (set LastWriteTime to now) before trusting test results. Do not launch the game window.

## Report back (concise, in English)
- Files/functions/fields/constants added, with line numbers after the final edit.
- Exact location (line numbers) and name of each todo zone and of the plugin chain line where `player_roll` must be registered.
- Any guard lines you added inside Mustafa's existing systems.
- Final test counts (green/red, names of red ones), measured roll distance and duration with the reference, the mutation table.
- Every design decision you made beyond this brief, and anything you could not do or are unsure about. Do not claim something is verified unless you ran it.
