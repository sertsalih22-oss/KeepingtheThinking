# TechLead Devir Raporu: İki Hareket Düzeltmesi (2026-12-23)

*Özel projenin devir raporundan arındırılmış sürüm. Çıkarılanlar: savaş ve level işleri, dal yönetimi, başka açık bulgular.*

Kapsam: 4 Aralık gecesi (Builder ve Judge kimse izlemeden çalıştı) ve 7-23 Aralık arası düzeltmeler. Oyunun önceki test sayısı 531'di; aradaki savaş ve level işleri burada yok.

## Özet

- Bir ajanın baştan sona kod incelemesinden çıkan iki hareket hatası düzeltildi. İki düzeltmeyi de Mustafa Salih yazdı.
- Oyunda (`cargo run`) denedi, sorun görmedi.
- Commit: `2cebb12`. Oyunda `cargo test`: 531'den 551'e, hepsi yeşil. Bu modülde: 149'dan 169'a.

## Hata 1: koşarken platformdan inilemiyordu

- **Belirti:** A ya da D basılıyken S + Space basılınca oyuncu platformdan inmek yerine 0,3 sn sonra aynı platformun üstüne dönüyordu.
- **Sebep:** inmeye başlayan oyuncu ilk adımda havadadır ve ayakları platformun üst kenarının biraz altındadır. Kenara tutunma, önündeki platform karosunu "kenar" sayıp oyuncuyu geri çekiyordu.
- **Düzeltme üç denemede bulundu:**

| Deneme | Sonuç |
|---|---|
| İnme sayacı sürerken tutunma yok | Sayaç 0,15 sn'de bitiyor, oyuncu 10. adımda yine tutundu |
| Platformla çakışırken tutunma yok | Normal tutunmayı da kapattı, 10 test kırıldı |
| `todown` durumu: iniş başlarken açılır, yere basınca kapanır | Tuttu |

- **Ders:** bir isteğin süresi, yol açtığı durumun süresi değildir. "Hâlâ oluyor mu" sorusunu sayaç değil durum cevaplar.

## Hata 2: tırmanışta sayaçlar donuyordu

- **Belirti:** kenara tırmanmanın başında basılan zıplama 0,15 sn'de sönmüyor, tırmanış bitince (0,3 sn sonra) oyuncuyu kendiliğinden zıplatıyordu.
- **Sebep:** `player_gravity_and_jump`, tırmanan oyuncuyu döngünün başında `continue` ile atlıyordu. Atlanan kısımda yalnız yerçekimi değil, sayaçları azaltan satırlar da vardı.
- **Düzeltme:** iki sayaç döngünün başında, erken çıkışlardan önce azalıyor.
- **Ders:** erken çıkış eklerken altında kalan ve her durumda koşması gereken işleri say.

## Neden testler görmemişti

- İnme testleri tutunma olmadan, tutunma testleri inme olmadan koşuyordu. Yeni testler ikisini gerçek `PlayerPlugin` zincirinde birlikte koşturuyor.
- Merdiven için bir test vardı, ama hatayı doğru davranış diye sabitliyordu ("merdivende sayaçlar azalmamalı"). O iki kontrol kaldırıldı.

## Testler

- 20 yeni test: `test_drop_ledge_*` (10) ve `test_frozen_timers_*` (10). Düzeltmeden önce 8'i kırmızıydı; 12'si bozulmaması gereken davranışı koruyor.
- Judge, bütün testlerden geçen yanlış bir düzeltme buldu: `continue` yerine `return` yazılırsa inen oyuncu öbür oyuncuların tutunmasını da kapatıyordu. Bunun için test eklendi.

## Öğrenme notu (Mustafa Salih)

- **Yeni ders akışı (kendi fikri):** önce yalnız belirti gösterilir, sebebi tahmin eder. Sonra kırmızı test, düzeltme ve ders kartı.
- İki tahminde de sebep tuttu. Hata 2'de erken `continue`'yu ve sayaç fonksiyonu fikrini kendisi buldu. Fonksiyonun çağrılacağı yeri sonradan Claude Code'un bir önerisinde de gördü.
- Judge'ın listesine bir madde eklendi: erken çıkışlı her korumada, atlanan kodda ilerleyen bir sayaç var mı?

## Hâlâ bekleyenler

1. Platformdan inerken merdivene tutunup oradan zıplayan oyuncu, yere basana kadar kenara tutunamıyor. İstenen davranış mı, karar verilmedi.
2. Değişken zıplama.
