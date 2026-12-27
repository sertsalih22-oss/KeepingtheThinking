# TechLead Devir Raporu: Değişken Zıplama (2026-12-26)

*Özel projenin çalışma kayıtlarından, bu depo için yazıldı. Çıkarılanlar: savaş ve level ayrıntıları, dal yönetimi.*

Önceki rapor: 23 Aralık (iki hareket düzeltmesi).

## Özet

- Kısa basış alçak, uzun basış tam zıplama veriyor. Yerden zıplamada da merdivenden atlamada da böyle.
- **İlk kez tasarım da Mustafa Salih'in.** Tasarım kararlarını 22 Aralık'ta verdi, mantığın tamamını kendi yazdı, katsayıyı oyunda (`cargo run`) deneyerek seçti. Yükseklikleri bir yapay zekâ asistanı hesapladı, durumu kapatan olayların bir kısmını da o listeledi; listeyi Mustafa Salih onayladı.
- Commit: `623aca5`. Oyunda `cargo test`: 551'den 573'e, hepsi yeşil. Bu modülde: 169'dan 189'a.

## Davranış tasarımı

| Olay | Ne olur |
|---|---|
| Yerden zıplama ya da merdivenden atlama | "Zıplıyor" durumu temiz açılır |
| Yükselirken tuş bırakılır | Yerçekimi 3 katına çıkar; hız birden kesilmez |
| Havada yeniden basılır | Değişmez; "bırakıldı" işareti geri alınmaz |
| Tepe, iniş, merdivene tutunma, kenara tırmanma | Durum kapanır |
| Düşüş | Eskisiyle aynı |

Space, W ve yukarı oktan biri basılı olduğu sürece tuş "basılı" sayılır.

## Ölçüler

64 Hz fizik adımıyla hesaplandı. Basış süresi arttıkça yükseklik (karo):

| Basış | Yükseklik |
|---|---|
| ~16 ms | 1,16 |
| ~47 ms | 1,61 |
| ~62 ms | 1,82 |
| ~94 ms | 2,18 |
| ~125 ms | 2,48 |
| Basılı tutulursa | 3,11 |

- **Katsayının seçimi:** 2,5 ile başlandı. Oyunda fark az geldi, 3,0 seçildi.
- **Sınır:** 3,16'nın üstünde en kısa dokunuş 1,11 karonun altına iner ve 1 karoluk bloğa çıkmak riske girer. İki test bu sınırı bilerek tutuyor.

## Mimari notlar ve değişmezler

1. **Durum, sayaç değil:** `Player.jump` isteğe bağlı bir alan; içinde yalnız "bırakıldı" işareti var. `roll` ve `ledge_climb` ile aynı kalıp.
2. **Olay değil hâl okunur:** "bu karede bırakıldı" yerine "şu an basılı mı" sorulur. Fizik adımı düşmeyen karede olay kaybolur, hâl kaybolmaz.
3. **Sıra:** tepe kontrolü yerçekiminden önce gelir; böylece tavana çarpan oyuncu bir adım bile ağır düşmez.
4. **Erken çıkış:** kenara tırmanmadaki kapanış `continue`'dan önce durur. 23 Aralık'taki hatanın dersi.
5. Sistem zincirinin sırası değişmedi.

## İki Judge

Bu işte testleri ve sonra Mustafa Salih'in kodunu iki farklı model inceledi: Opus ve Gemini. Birbirlerinin raporunu görmediler. Gemini yalnız okudu; istediği deneyleri TechLead ayrı bir kopyada koşturdu.

**Testlerin incelenmesi (kod yazılmadan önce):**

| Sorun | Bulan | Sonuç |
|---|---|---|
| İniş testi, doğru yazılmış bir çözümü de düşürüyor | ikisi | düzeltildi |
| Zıplama yokken durum açan yanlış sürüm bütün testlerden geçiyor | Opus | test eklendi |
| Katsayı değişince ilgisiz testler de düşüyor | Opus | düzeltildi |
| Hasarın zıplamayı kısaltması yakalanmıyor (yalnız oyunda) | Gemini | test sıkılaştırıldı |
| Durumun bir adım geç kapanması görülmüyor (iki yer) | Gemini | doğru ama oyunda görünmüyor; değiştirilmedi |
| Bir yazılışta kenar kapanışı sınanmıyor | Gemini | hata değil |

**Kodun incelenmesi:** ikisi de onayladı, zorunlu düzeltme çıkmadı.

- Opus, rastgele tuşlarla 180.000 fizik adımında kodu kurallardan ayrıca yazdığı bir modelle karşılaştırdı: 0 fark. Bu ölçüm katsayı 2,5 iken yapıldı.
- İkisi de ayrı ayrı aynı sadeleştirmeyi önerdi: hızı düşüren satır üç kez yazılmış, bire inebilir. Şimdilik böyle kaldı.
- "Yerdeyse durumu kapat" bloğu bugün hiçbir şeyi değiştirmiyor; silinince bütün testler yeşil kalıyor. Mustafa Salih kuralı açık söylediği için tutmaya karar verdi.

**Not:** İki gün önceki kör denemede ikinci Judge, önceden konan eşiği geçememişti (öbürünün bulmadığı en az 3 gerçek bulgu gerekiyordu, 2 getirdi). Mustafa Salih bu işte ikisini yine de birlikte koşturdu.

## Testler

- Oyunda 22 yeni test (`test_variable_jump_*`). Mantık yazılmadan önce 15'i kırmızıydı.
- Builder 30 yanlış sürüm denedi, sonunda 30'u da yakalandı. Bunların ikisi, Judge'lar bulana kadar testlerden geçiyordu.
- **Bu modülde 20'si var.** Biri hasar sistemini, biri oyundaki tuş mandalını gerektirdiği için gelmedi. Adımsız karede bırakmayı sınayan test, modülün test düzenine uyarlandı.
- Aktarımdan sonra modülde beş bilinçli bozma denendi (bu özellik ve 23 Aralık düzeltmeleri); beşi de yakalandı.

## Öğrenme notu (Mustafa Salih)

- **Rehberlik:** dikte yok. İşaretlerde kural listesi, bir akış şeması ve test adları vardı; satırları kendisi kurdu.
- **Durum ve yerçekimi:** kod ipucu almadan yazdı.
- **Tuşun bırakılması:** önce iki soruyu cevapladı, sonra yazdı.
- **Merdiven:** benzer iki satırı kendisi yerleştirdi.
- **Tahminler:** tepede durumu kapatmayı ve merdivenden atlarken açmayı unutmanın oyunda nasıl görüneceğini önceden doğru söyledi.
- **Tasarımdaki boşluk:** asistanın listesinde hasar da durumu kapatıyordu, Mustafa Salih de bunu onaylamıştı. Hasar dikey hıza dokunmadığı için bu, kısa zıplarken vurulan oyuncuyu daha yükseğe çıkarırdı. TechLead hesapla gösterdi; Mustafa Salih daha iyi bir kural getirdi: dikey hızı savrulma kendi yönetsin.

## Hâlâ bekleyenler

1. **Savrulma:** kendi dikey hızını yazmalı ve başlarken zıplama durumunu kapatmalı.
2. **Tuş mandalı bu modülde yok:** iki fizik adımı arasında basılıp bırakılan tuş kaçabilir. Oyunda çözüldü.
3. W basılıyken Space'e kısa dokunmak tam zıplama veriyor. Kuralın sonucu; rahatsız ederse kural değişir.
4. Yerçekimi satırının teke indirilmesi.
