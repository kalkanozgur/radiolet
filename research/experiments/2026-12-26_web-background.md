# Web'de arka plan çalma ve şarkı kartı
- Tarih: 2026-12-26
- Durum: Sürüyor

## Hipotez
Sunucusuz bir sayfa arka planda çalar ve medya kartındaki şarkı adını güncel tutar (Edge, Android Chrome, iPhone Safari ve ana ekrana eklenmiş hâli).

## Geçme ölçütü
Ekran kapalı veya sayfa arkada 10 dk: kesinti 0; şarkı değişince kart ≤ 30 sn içinde güncellenir.

## Düzenek
`web/spike/` (mantık testi: `node --test web/spike/logic.test.mjs`). Günlükte `[arka]` satırları sayfa görünmezken olanları gösterir.

## Sonuç
Yalnız ön planda, uygulama içi tarayıcıda (Chrome 156, `localhost`, ses kısık, istasyon başına 7 sn):

| İstasyon | Çalma | Şarkı adı |
|---|---|---|
| Metro, Virgin, Süper (https'e yükseltildi) | var | Triton |
| Alem FM, Kalp FM | var | yayından (ICY) |
| Fenomen | var | yok (CORS preflight) |
| Kral FM (`.m3u8`) | **yok** (ses hatası 4; `canPlayType` "maybe" dediği hâlde) | yok |

Ölçülmedi: arka plan, medya kartının görünüşü, bildirim, tam ekran, Edge, telefonlar (https adresi gerekir).

### 2. tur: kullanıcı, Edge 159 (Windows), 00:46–00:48
- Bildirim izni ve şarkı bildirimi çalıştı; Kral FM açılmadı (ses hatası 4).
- Medya tuşuyla duraklatınca web durdu, sonraki oynat tuşu Windows uygulamasını başlattı: duraklatma adresi boşaltıyordu, medya oturumu kapanıyordu. Düzeltildi, **yeniden denenmedi**.
- Arkada şarkı değişimi henüz ölçülmedi (arkada kalma en çok birkaç saniye).

### Kral FM (HLS)
Parçalar çıplak AAC. Yerel oynatma CSP'siz de başarısız; aynı parçalar `MediaSource` (`audio/aac`) ile çalıyor. Sayfaya bağımlılıksız küçük okuyucu eklendi: uygulama içi tarayıcıda (Chrome 156) 55 sn kesintisiz. MPEG-TS parçalı HLS kapsam dışı.

### 3. tur: kullanıcı, Edge 159, 00:53–01:01
- Kral FM kendi okuyucumuzla açıldı. İki kez arkada kaldı (3 dk 35 sn, 4 dk 3 sn): günlükte `waiting`, `stalled` veya okuma hatası yok. Sesin duyularak kesilmediği ayrıca sorulacak.
- Arkada şarkı adı/kart güncellemesi ölçülmedi: Kral FM ad vermiyor. Medya tuşu düzeltmesi günlükte görünmüyor.

### 4. tur: kullanıcı, Edge 159, 01:06–01:32
Kral FM arkada 25 dk 8 sn çaldı (kullanıcı odaya döndüğünde hâlâ çalıyordu); günlükte takılma veya hata yok. Geçme ölçütünün ses kısmı (10 dk, 0 kesinti) masaüstünde geçti; kart güncellemesi hâlâ ölçülmedi.

## Karar
Asıl uygulamaya geçildi (`web/app/`; deneme sayfası kaldırıldı). `hls.js` gerekmiyor. Arka planda kart güncellemesi ve medya tuşu doğrulanmadı.
