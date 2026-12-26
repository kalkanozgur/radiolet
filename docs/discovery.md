# Radiolet web keşfi

## Deneyimleme

1. Önerileri açıp aramayı boş bırak. İlk öneriler kayıtlı istasyon etiketlerinden gelir.
2. İstasyon aramasına bir tür veya sanatçı yazıp Enter’a bas. Örneğin Porcupine Tree → rock ifadesi tür benzerliğini gösterir. O anda çalan sanatçıyı doğrulamaz.
3. Şarkı geçmişi ve şarkı bilgileri açıkken tür bilgisi görünen bir parçayı favorilere al. Önerilenler sayfasını tekrar aç. Aynı sanatçının iki farklı şarkısı da favori gerekmeden profile katılır.
4. Pusula listedeki istasyonları değiştirmeden bir öneri çalar. Ayarlardan Akıllı Next açılırsa Sonraki, medya tuşu ve ChannelUp aynı sırayı izler. Önceki kayıtlı listede kalır.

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
- En güçlü üç türle Radio Browser sorgulanır. Aynı ülke ve türlerde aday havuzu en fazla altı saat tutulur. Yeni keşifte ağırlıklar ve sıralama tekrar hesaplanır. Listede olan yayınlar elenir. En fazla yedi sonuç döner.
- Ad yazarken Radio Browser sorgulanır. Enter ile tam tür eşleşmeleri de aranır. Doğrudan tür sonuçları 40 adede ulaşmadıysa önce yerel sanatçı eşleşmesi denenir. Gerektiğinde sorgu iTunes ve MusicBrainz’e gider. Aynı adlı sanatçıların çelişkili türleri birleştirilmez.
- Geçmiş ve favori listeleri cihazda kalır. Öneri izni kapatılınca dinleme dakikaları, geçici seçimler ve aday havuzu temizlenir. Şarkı geçmişi ve favoriler ayrı yönetilir.
- İşlevler web/app/suggest.js, net.js, player.js ve app.js içindedir. WebAssembly çekirdeğini web/build.sh ile derledikten sonra depo kökünde `node --test web/app/*.test.mjs` çalıştır.
