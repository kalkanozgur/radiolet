# Radiolet keşfi (web, Android, Windows)

Kurallar üç platformda aynı (`web/app/suggest.js`, `net.js` ↔ `Taste.kt`, `Suggest.kt`, `Explore.kt` ↔ `taste.rs`, `suggest.rs`, `explore.rs`, `discover.rs`). Android ve Windows'ta farklı olanlar ile üçünde ortak yeni kurallar:

- "Sevdiğin tarzlar": listede 24 tarz vardır, en çok altısı seçilir (`Taste.STYLES`, `taste.rs` ve `suggest.js`; Android ve Windows sıra numarası sakladığı için yenisi sona eklenir, sıra `suggest.test.mjs` ile karşılaştırılır). Seçilen her tarz en iyi istasyonuyla listeye girer, kalan yerler puan sırasıyla dolar; ev/dış ülke dengesi burada uygulanmaz (`best`, `chosen`). Seçim "Tercihlerim" önceliğini açar ve dinleme kaydı kapalıyken de öneri verir; hepsi kaldırılınca Akıllı'ya döner.
- "Beğenmedim, geç": listede olmayan istasyon çalarken çıkar. İstasyon adresi ve adıyla saklanır (Windows'ta `unwanted.txt`), öneri havuzundan listedeki istasyonlar gibi elenir. Ayarlar > Keşif > Önerilmeyenler geri alır.
- Akıllı Next uygulama penceresine bağlı değildir: Android'de bildirim, kulaklık ve kumanda, Windows'ta kulaklık ve tepsi tıklaması da önerilerde ilerler. Ayarlar > Keşif altındadır.
- "Sanatçı türleri (MusicBrainz)" (Windows'ta "Şarkıcıyı MusicBrainz'e sor") açıksa istasyon profiline önce o türler karışır (%60), sonra aşağıdaki kurallar uygulanır.
- Şarkı türü üç platformda da MusicBrainz'den gelir (sanatçıya en çok verilen tür, ADR-0011); "Rap/Hip Hop" gibi adlar dizinin yazımına çevrilir.

## Deneyimleme

1. Önerileri açıp aramayı boş bırak. İlk öneriler kayıtlı istasyon etiketlerinden gelir.
2. İstasyon aramasına bir tür veya sanatçı yazıp Enter’a bas. Örneğin Porcupine Tree → rock ifadesi tür benzerliğini gösterir. O anda çalan sanatçıyı doğrulamaz.
3. Şarkı geçmişi ve şarkı bilgileri açıkken tür bilgisi görünen bir parçayı favorilere al. Önerilenler sayfasını tekrar aç. Aynı sanatçının iki farklı şarkısı da favori gerekmeden profile katılır.
4. Pusula listedeki istasyonları değiştirmeden bir öneri çalar. Ayarlardan Akıllı Next açılırsa Sonraki, medya tuşu ve ChannelUp aynı sırayı izler. Öneri çıkmazsa Sonraki listedeki sırayla sürer. Önceki kayıtlı listede kalır.

## Beklemeden karşılaştırma

Öneriler açıkken Ayarlar → Öneri önceliği → Tercihlerim yolundan indie rock seçip Kaydet’e bas. “Radyo istasyonu ara” alanını aç ve boş bırak. Her satırda eşleşen etiketi kontrol et. Akıllı seçeneğine dönüp aynı listeyi yeniden aç. İstasyonlar ülkeye ve dizinin o anki içeriğine göre değişebilir.

| Öncelik | Seçim ölçütü |
|---|---|
| Akıllı | İstasyon süreleri, şarkı geçmişi ve açık tercihlerden hesaplanan profil |
| Sanatçı | Çalan şarkının yerel türü, yoksa aynı sanatçının tür bilgisi. Bu katkı %75 ile sınırlı. Bilgi yoksa Akıllı kullanılır. |
| Tarz | Geçerli istasyonun ilk üç müzik etiketi. Bilgi yoksa Akıllı kullanılır. |
| Tercihlerim | Seçili türler eşit ağırlıkla başlar. Favori sanatçı desteği açıksa tür profilinin %20’si favorilerden gelir. Seçim yoksa Akıllı kullanılır. |

- Tercihler yerelde hemen kaydedilir. Tekrarı azalt açıkken son üç keşif istasyonu sıralamada 0,50 puan kaybeder. Kapalıyken hızlı geçiş ve aynı istasyonu art arda çalmama kuralları korunur.
- Elle seçimde en fazla altı tür için ülke kısıtı olmadan aday istenir. Diğer modlarda ilk üç tür kullanılır. Son sıralamada dil, ülke ve yayın kalitesi süzgeçleri geçerlidir.
- İstasyon satırındaki eşleşme bir tür etiketidir. Sanatçının o yayında çalma olasılığı ölçülmez.

## Sinyaller

| Kaynak | Davranış |
|---|---|
| İstasyon | Son 90 gün, 30 günlük yarı ömür. Günlük 30 dakika üzerindeki katkı √(30 × dakika). Aynı istasyondaki favoriler tek 30 dakika oyu verir. |
| Başlangıç | 30 dakika dolmadıysa veya dinlenenlerin türü yoksa listedeki istasyonlar eşit ağırlıkla başlar. |
| Şarkı geçmişi | Sanatçı ve başlık ayrılabilmeli. Geçerli türü olan farklı şarkıların her biri 1 puanla başlar. 30 günde yarıya iner, 90 günde çıkar. |
| Favoriler | Kaldırılana kadar şarkı başına 3 puan. Aynı şarkı geçmişten ikinci kez sayılmaz. |
| Sanatçı | En az iki farklı parça veya bir favori gerekir. Bir sanatçı en fazla 3 puan getirir. Tür payı istasyon profili varken en fazla %35, toplam puan 2 altındaysa orantılı olarak daha azdır. |
| Keşfet | Son üç seçimi geri plana alır. Kesintisiz çalarken 3 saniye dahil, 20 saniye hariç elle geçilen öneriyi son sekiz seçim boyunca erteler. Her beşinci seçimde son iki öneriden farklı etiket arar. Az aday varsa önce normal tekrar kısıtı gevşer. |

## Veri akışı ve sınırlar

- Otomatik öğrenme için ayrı sanatçı sorgusu yoktur. Yerel geçmiş ve favorilerin mevcut tür alanı kullanılır. Şarkı bilgisi kapalıysa eski türler kalabilir. Metadata eksik veya hatalı olabilir.
- Radio Browser seçili önceliğin türleriyle sorgulanır. Aynı ülke ve türlerde aday havuzu en fazla altı saat tutulur. Yeni keşifte ağırlıklar ve sıralama tekrar hesaplanır. Listede olan yayınlar elenir. En fazla yedi sonuç döner.
- Ad yazarken Radio Browser sorgulanır. Enter ile tam tür eşleşmeleri de aranır. Doğrudan tür sonuçları 40 adede ulaşmadıysa önce yerel sanatçı eşleşmesi denenir. Gerektiğinde sorgu iTunes ve MusicBrainz’e gider. “Kapak, şarkı ve sanatçı bilgisi” ayarı kapalıysa gitmez. Aynı adlı sanatçıların çelişkili türleri birleştirilmez.
- Geçmiş ve favori listeleri cihazda kalır. Öneri izni kapatılınca dinleme dakikaları, geçici seçimler ve aday havuzu temizlenir. Şarkı geçmişi ve favoriler ayrı yönetilir.
- İşlevler web/app/suggest.js, net.js, player.js ve app.js içindedir. WebAssembly çekirdeğini web/build.sh ile derledikten sonra depo kökünde `node --test web/app/*.test.mjs` çalıştır.
