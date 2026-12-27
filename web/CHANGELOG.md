# Changelog — Web
Adres: https://kalkanozgur.github.io/radiolet/. `main`e giren kendiliğinden yayımlanır, etiketi yoktur (ADR-0008). 0.3.0 ve öncesi: kökteki `CHANGELOG.md`.

## [0.3.1] - 2026-12-28
- "Sevdiğin tarzlar": aramada Önerilen sekmesinde veya Ayarlar > Keşif'te 24 tarzdan en çok altısı seçilir; öneriler onlardan gelir, dinleme kaydı gerekmez.
- "Beğendim, ekle" ve "Beğenmedim, geç": listede olmayan bir istasyon çalarken çıkar. Beğenilmeyen bir daha önerilmez; Ayarlar > Keşif > Önerilmeyenler geri alır.
- Paylaş penceresinde kapaklı bir resim: kapak (yoksa istasyonun logosu), şarkı, sanatçı, istasyon. Adlar ve bağlantıyla birlikte gönderilir veya kopyalanır.
- Paylaşılan bağlantı önce uygulamayı açar: Windows'ta Chrome ve Edge RadioLet'i sorar (Windows'un 0.3.1'i gerekir), Android'de bağlantıyı tarayıcı tuttuysa "Uygulamada aç" çıkar. Uygulama yoksa web'de kalır; onaylamadan bir şey çalmaz.
- Kapak, tarz ve yıl artık MusicBrainz ve Cover Art Archive'dan gelir (iTunes ve Deezer yerine); servis yoğunken birkaç saniye sonra gelebilir.
- Düzeltme: RadioLet'i ilk kez paylaşılan bir bağlantıyla açan kişi, bağlantının sorusu yerine tanıtım sayfasını görüyordu.
- "Yenilikler ve kullanım" sayfası: ilk açılışta ve metni yenilenince bir kez kendiliğinden açılır, sonra Hakkında'da durur.
- Hakkında: "RadioLet'i paylaş" uygulamanın adresini verir; "Hata bildir veya öner" formu açar, göndermek sana kalır.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki istasyonun adresi, türü ve logosu aranırken dışarı gönderilmez; yalnız adıyla sorulur.
