# Windows 0.3.1, bellek neden artıyordu (2026-12-28 12:05–12:26)
- **Soru:** Kullanıcının açık radyosunda (0.3.1, 863.744 bayt) özel bellek 100 dakikada 12,8'den 23,3 MB'a çıktı. Ne artırıyor?
- **Düzenek:** Yerel sunucu gerçek hızında MP3 çalar, şarkı adını istenen sıklıkta değiştirir. Uygulamanın sessiz kopyaları yan yana, her biri kendi veri klasörüyle; bildirimler kapalı, pencere açılmadı. Okumalar 3 saniyede bir; tabloda süre sekize bölündü, her bölümün ortalaması var (hepsi aynı adlı `.csv`'de).
- **Cihaz:** Geliştirme bilgisayarı, Windows 11.

| Koşu | Özel bellek, ilk → son bölüm (MB) |
|---|---|
| Eski, ad hiç değişmiyor | 7,7 → 7,6 |
| Eski, ad saniyede bir değişiyor, kapak aranmıyor | 7,7 → 7,7 |
| Eski, 6 saniyede bir yeni şarkı, kapak aranıyor | 9,3 → 19,9 |
| Yan yana, 5 saniyede bir yeni şarkı: **eski** | 10,5 → 18,3 |
| Yan yana, 5 saniyede bir yeni şarkı: **düzeltilmiş** | 9,9 → 11,6 |
| Düzeltilmiş, 30 şarkı iki kez, 6 dakika | 10,2 → 13,1 |

Yan yana koşuda ikisi de 14 kapak indirdi: kapak başına eskide yaklaşık 0,56 MB, düzeltilmişte 0,12 MB.

## Parçalar tek tek (hata ayıklama derlemesi, her biri ayrı süreçte)
| Döngü | Başta → sonda (MB) |
|---|---|
| Aynı dosya 60 kez, her seferinde yeni `HttpClient` | 5,2 → 5,3 |
| 30 ayrı kapak, `HttpClient` | 6,3 → 14,2 |
| 24 ayrı kapak, tek ortak `HttpClient` | 5,8 → 13,7 |
| 24 ayrı kapak, `HttpClient` her seferinde kapatılıyor | 5,9 → 13,2 |
| 24 ayrı kapak, WinHTTP | 3,2 → 4,7 |
| 636 kB'lık MusicBrainz yanıtı 240 kez ayrıştırma | en çok 10,5; `HeapOptimizeResources` sonrası 1,7 |

- **Sonuç:** Artış şarkı değişmesinden değil, kapak aramasından. `HttpClient` her yeni sunucuya bağlanınca yaklaşık 0,3 MB ayırıp geri vermiyor, kapaklar ise archive.org'un çok sayıda sunucusundan geliyor. Ayrıca uzun yanıtın ayrıştırılması yığında boş yer bırakıyor.
- **Karar:** Küçük dosyalar WinHTTP ile iner, uzun yanıttan sonra yığın toparlanır (`net.rs`).
- **Sınırlar:** Son koşunun ikinci yarısında aynı şarkılar tekrar etti; düzleşme oradan da gelebilir. Bildirimler açıkken ölçülmedi. "Düzeltilmiş" satırlarındaki derlemede adresin "?" sonrası henüz düzeltilmemişti; bellekle ilgisi yok. Kesin sonuç gerçek yayınla 8 saatlik ölçümde.
