# TechLead Devir Raporu: Roll İptali (2026-10-12)

*Özel projenin devir raporundan arındırılmış sürüm. Çıkarılanlar: level düzenlemeleri ve oda adları, dal yönetimi ayrıntıları.*

Önceki rapor: 10 Ekim (hareket güncellemesi). Bu rapor iki şey ekliyor: roll artık bozulabiliyor ve yatay erişim ölçümü tutunmayı da kapsıyor.

## Özet

- Roll bozulabilir oldu. Mustafa Salih mantığı kendi yazdı, oyunda (`cargo run`) deneyip onayladı. `cargo test` 108/108 yeşil.
- Commit: `b2139f8`.

## Yatay erişim düzeltmesi

10 Ekim raporunun ilk hâli "5 tile artık geçilemiyor" diyordu. Bu yanlıştı; tutunma hesaba katılmamıştı. O rapor yerinde düzeltildi.

| Durum | Geçilebilen en geniş boşluk |
|---|---|
| Yalnız zıplama | 75 px (4,69 tile) |
| Zıplama + karşı kenara tutunma | 86 px (5,38 tile) |

- 4 tile rahat atlanır. 5 tile yalnız karşı köşe tutunulabilirse geçilir. 6 tile geçilemez.

## Roll iptali: tasarım

Yuvarlanırken şu iki komuttan biri roll'u keser ve komut aynı fizik adımında işlenir:

1. **Ters yön tuşu:** roll biter, oyuncu aynı adımda ters yöne yürümeye başlar.
2. **Zıplama (oyuncu yerdeyken):** roll biter, tam zıplama aynı adımda başlar.

Sınırlar:

- **Alçak tavanda bozulmaz.** Ayağa kalkacak yer yoksa komut yok sayılır.
- **Havada zıplama roll'u bozmaz.**
- **Bozulan roll da 0,3 sn bekleme başlatır.** Roll → boz → roll zinciriyle sürekli yuvarlanma engellenir.
- **Shift + Space aynı anda:** roll kazanır; bekleyen zıplama isteği roll başlarken silinir.

## Mimari notlar

- İptal yeni bir durum değil, mevcut çıkış okunun koruma şartının genişlemesi: `stand`'in hesaplandığı şart `time_up` yerine `time_up || cancel`.
- "Anında işlenme" sistem sırasından geliyor: `player_input` tuşu okur, `player_roll` roll'u bozar, aynı adımda `player_gravity_and_jump` zıplatır. Zincir sırası bu yüzden daha da önemli.
- Ters yön şartı `move_dir * roll.dir < 0.0`. `!=` ile yazılırsa tuşsuz (`move_dir = 0`) roll bir adımda biter; bilinçli bozma ile gösterildi (11 test birden kırmızı).

## Testler

- 104'ten 108'e çıktı. Yeni: `test_roll_cancel_*` (5 test) ve `test_roll_start_clears_jump_pressed_on_the_same_step`.
- Davranış bilerek değiştiği için iki eski test kalktı.
- Yedi yanlış yazım (mutasyon) denendi, hepsi en az bir testle yakalandı.

## Öğrenme notu (Mustafa Salih)

- Bu işte dikte seyreltildi: iki şartı (`wants_jump`, `cancel`) kuraldan kendisi kurdu. Bir hata yaptı (`is_grounded` yerine `roll_buffer`), sebebini sorarak çözdü; ardından "yalnız yerde olmaktan niyeti nasıl anlıyoruz" sorusuyla niyet / yapılabilirlik ayrımını kendisi açtırdı.
- Sabotajın sonucunu çalıştırmadan önce tahmin etti; tahmini yön olarak doğruydu, yanlış alandaydı (`roll.dir` yerine `move_dir` sıfırlanıyor).
- Öneri: bir sonraki küçük işi (örn. değişken zıplama) baştan kendisi tasarlasın, TechLead yargıç olsun.

## Hâlâ bekleyenler

1. Tuş kaçırma riski.
2. `half_size` + merkez için tek yardımcı fonksiyon.
3. Değişken zıplama.
4. Oyuncuya hasar sistemi ve `interrupt_ledge_climb()` bağlantısı.
