# Merdiven: judge

- Tarih: 2026-10-13
- Ajan: general-purpose alt ajan
- Kaynak: Claude Code oturum kaydındaki Agent/SendMessage çağrısı; metin kişisel yollar ve level kısımları işaretlenerek kırpıldı, geri kalanı olduğu gibi

---

You are the JUDGE agent: a strictly READ-ONLY reviewer. Do not edit, create or delete any file inside the repo, and run no git write operations. You may run `cargo check` and `cargo test` (they only write to `target/`). If cargo reports the target dir locked or the exe in use, wait and retry; do not kill processes.

Repo: `<repo>` (Rust, Bevy 0.19.1, Windows). Read `AGENTS.md` first. It defines a teaching protocol: agents write plumbing and tests; the core game logic is left as marked `🎯 [GÖREV: ... - MUSTAFA'NIN SAHASI]` zones that the human learner (Mustafa) types himself from dictated steps. A builder agent just delivered "Aşama 1: Ladder" in that state. Use `git diff` (read-only) to see exactly what changed in `src/player.rs` (and in the level module).

What the builder claims:
- [vitrin: oyunun level dosyasına ait kısım çıkarıldı]
- `src/player.rs`: constants `LADDER_CLIMB_SPEED`, `LADDER_FOOT_REACH`; `LadderContact`; helper `ladder_tile_above`; `Player` fields `climb_dir`, `on_ladder`; `player_input` now writes `climb_dir` (live code); `player_physics_sweep` gained a ladder query; new system `player_ladder` (body `todo!()`, NOT in the FixedUpdate chain); 64 tests prefixed `test_ladder_`.
- Eight task markers: `find_ladder` (todo), `ladder_top_tiles` (todo), the `player_ladder` state machine (todo), chain insertion (marker only), and four guard markers in `player_gravity_and_jump`, `player_physics_sweep`, `player_ledge_climb`, `player_roll` (marker only).
- `cargo check`: 0 errors. `cargo test`: 117 passed, 55 failed, every failure a `test_ladder_*` test, all 108 pre-existing tests green. With the reference solution restored: 172 green; 94/94 mutations killed.
- Reference solution kept outside the repo at `<scratchpad>\ladder_reference_solution.md` (same folder: `player_reference_full.rs`, `player_orig.rs`, `mutation_results.txt`).

Design intent that was given to the builder: grab a ladder when overlapping it with the centre x in its column and up held; climbing = no gravity, horizontal velocity 0, vertical velocity from input; wall collision stays ON while climbing; one-way platforms do not block a climber; jump without up held jumps off; down + jump lets go; reaching the floor, losing the ladder, or reaching the top ends climbing; the topmost ladder tile acts as a one-way platform for a non-climbing player; no roll or ledge grab while climbing; gravity system leaves a climber alone. The builder's deviations: down grabs only from standing above a ladder (2 px foot strip + fits-below check); grab sets velocity to `(0, climb_dir * SPEED)`; top-out writes the transform directly; `drop_through_timer > 0` blocks grabbing; jump requests are swallowed while up is held; chain order `player_input → player_ladder → player_roll → …`.

Review and report on:
1. Verify the claims yourself: run `cargo check` and `cargo test`, report the summary lines, confirm every failing test is a `test_ladder_*` test and that no pre-existing test was modified, weakened or deleted (compare against `git diff`).
2. Leak check: is any core logic that belongs to Mustafa already present in the repo (in code, in comments that amount to pasteable code, or in tests' helper functions that reimplement the solution)? Conversely, is anything left to him that is pure plumbing?
3. Is the running game unchanged and safe? Confirm no `todo!()` is reachable from the live app before the tasks are done. Check the live edits (`climb_dir` in `player_input`, the extra query in `player_physics_sweep`, level registration, gizmo) for behaviour changes or Bevy query conflicts (e.g. conflicting `&mut`/`&` access, missing `Without` filters) that only show up at runtime, not in unit tests.
4. Marker quality: for each of the eight markers, is the Turkish rule text precise, complete and unambiguous enough that someone can implement it without seeing the reference? Compare each against the reference solution: any rule the reference implements that the marker omits, or vice versa? Do they follow the house format in AGENTS.md and the existing markers in the file?
5. Test quality: do tests pin behaviour rather than implementation details? Any test that would pass with a wrong implementation, depends on float luck, or over-constrains so that a reasonable correct variant fails? Are the `cargo test <filter>` names in the markers correct and do they select the intended tests? Is the suggested task order (find_ladder → ladder_top_tiles → state machine → guards → chain insertion) workable, i.e. does each filter go fully green at its step without needing later tasks?
6. Design soundness of the reference solution: bugs, edge cases, or bad game feel (e.g. flicker between grab and release, getting stuck, falling through the ladder top, interaction with roll/ledge climb/drop-through/locked doors, the 1.6-tile-wide player in 2-tile shafts). Judge the builder's deviations: sound or not.
7. Style: does the new code match the surrounding code (Turkish comments, naming, comment density)? Any reformatting of untouched code?

Report format: a verdict line (APPROVE / APPROVE WITH FIXES / REJECT), then findings ordered by severity, each with file:line, what is wrong, and the concrete fix you recommend. Separate "must fix before handing to Mustafa" from "nice to have". Be specific and do not pad; if something is fine, one line is enough.
