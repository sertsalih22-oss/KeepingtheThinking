# Merdiven: judge bulguları builder'a (SendMessage)

- Tarih: 2026-10-13
- Ajan: aynı builder ajanına devam
- Kaynak: Claude Code oturum kaydındaki Agent/SendMessage çağrısı; metin kişisel yollar ve level kısımları işaretlenerek kırpıldı, geri kalanı olduğu gibi

---

Judge review of the ladder stage is back (APPROVE WITH FIXES); please apply the fixes below, keeping the same procedure (restore reference, change, verify green, mutation-check the new/changed rules, re-strip, update `ladder_reference_solution.md`). Same constraints as before: nothing under `assets/`, no git writes, no reformatting, game must stay runnable.

1. Top-out dead zone (B6). `find_ladder` loses contact once feet are within 0.1 px of the top (the `rect_is_free` skin), so a climber landing in `[top-0.1, top)` takes B4, drops, re-grabs and overshoots (about 6.7% of start heights). Change the B6 condition to `ayak + LADDER_CLIMB_SPEED * dt >= contact.top - 0.1` in the marker and the reference, using a named constant for the skin (share it with `rect_is_free` if that can be done without changing its behaviour or touching Mustafa's existing lines beyond swapping the literal; otherwise a separate constant with a comment tying the two together). Add a plugin test that sweeps many start heights and asserts exactly one on_ladder → off flip and max feet < top + 0.05.

2. Chain-insertion marker must say it is done LAST: adding `player_ladder` to the chain before its body and the four guards exist panics the game on `todo!()`. Add that sentence in Turkish, and add a "Sıra: n/8" line to all eight markers in the order find_ladder → ladder_top_tiles → state machine → four guards → chain insertion.

3. State-machine marker wording: introduce `contact` explicitly (B4: if `find_ladder` is Some, keep the result as `contact`; B6 and C2 use it), and reword B3 so it is not an item in the "first matching condition leaves the ladder" list but a note between B2 and B4.

4. [vitrin: oyunun level dosyasına ait kısım çıkarıldı] (merdivenin iki yanında duvar olmamasını haritada denetleyen seviye kuralı testi)

Report back: what changed, new line numbers for all eight markers, final `cargo check` / `cargo test` summary with the list of red tests and the mutation results for the changed rules.
