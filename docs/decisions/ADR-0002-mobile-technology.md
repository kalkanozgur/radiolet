# ADR-0002: Mobil teknoloji
- Tarih: 2026-12-23
- Durum: Kabul
## Bağlam
Android ve iOS sürümü isteniyor; Android sürümü televizyonlara ve TV çubuklarına da (Mi Stick) kurulabilmeli. Ana gereksinim hafiflik. Windows kodunun çoğu Windows API'sine bağlı; taşınabilir kısım istasyon satırı ayrıştırma ve şarkı adı çözme kadar. Geliştirme makinesi Windows, Mac yok.
## Seçenekler
| Seçenek | Artı | Eksi |
|---|---|---|
| Yerel: Kotlin + Media3, Swift + AVPlayer | Arka planda çalma, kilit ekranı, HLS platformdan gelir; ek çalışma ortamı yok | Arayüz iki kez yazılır |
| Flutter | Arayüz tek | Kendi çizim motorunu taşır; ses için üçüncü taraf eklenti |
| Ortak Rust çekirdek + yerel arayüz | Liste mantığı ortak | Bağlama katmanı ve karmaşık derleme; paylaşılan kod çok az |
## Karar
- İki ayrı yerel uygulama: `android/` (Kotlin, Android'in kendi görünümleri, Media3) ve sonra `ios/` (Swift, AVPlayer).
- Önce Android. iOS, Mac veya macOS CI ile derleme ve imzalama yolu belli olunca başlar.
- Android bağımlılığı yalnız Media3 (`exoplayer`, `exoplayer-hls`, `session`); Compose ve AppCompat yok. Test için JUnit 4.
- Hedef API 37. Uygulama kimliği `io.github.kalkanozgur.radiolet`.
- İstasyon satırı biçimi Windows ile aynı: `İsim | adres`.

Aşağıdakiler konseye soruldu (2 Claude Sonnet + 1 Gemini Neon, birbirini görmeden); altısı da oy birliği:
| Konu | Karar | Gerekçe |
|---|---|---|
| TV paketi | Tek APK, aynı ekranlar; manifest, afiş ve `values-television` | İki basit liste kumandayla gezilir; ayrı ekran veya APK bakım yükü |
| En düşük sürüm | Android 6.0 (API 23, Media3'ün sınırı) | Eski televizyonlar; bedeli yalnız yedek simge |
| Önceki/sonraki istasyon | Oynatıcıda tek istasyon; sarmalayıcı komşusunu yükler | Kuyruk olsaydı yayın kapanınca başka istasyona geçerdi |
| TV'de düzenleme menüsü | OK'e uzun basma, varsa MENU | Satır içinde odaklanan düğme listenin tıklamasını bozar |
| TV'de Ana ekran tuşu | Çalmaya devam | Telefonla aynı; sistem çalan yayını gösterir |
| Dağıtım | İmzalı APK, GitHub Releases; uygulama içi güncelleme yok | İlk sürüm için en az izin ve iş |
## Sonuçlar
- (+) Kopunca tampon çalarken yeniden bağlanma, ses odağı, kulaklık ve kilit ekranı düğmeleri Media3'ten gelir; kendi yayın okuyucumuz gerekmez.
- (−) İstasyon temizliği, şarkı adı ayrıştırma ve varsayılan liste Kotlin'de tekrar yazılır; biri değişince diğeri de değişir (`AGENTS.md` tablosu).
- (−) Android 7.0 ve öncesi ISRG Root X1 kökünü tanımaz: orada istasyon arama ve bazı https yayınlar çalışmaz (beklenen, denenmedi).
- (−) Google geliştirici doğrulaması yayılınca kayıtsız APK'nın kurulumu zorlaşacak; TV'leri ne zaman kapsadığı doğrulanmadı. Yayından önce bakılacak.
- (−) Uygulama kimliği mağazaya çıktıktan sonra değiştirilemez.
