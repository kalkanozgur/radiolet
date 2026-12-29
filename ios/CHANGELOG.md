# Changelog — iOS
Etiketi ve yayını yok: imzasız `radiolet.ipa`, `ios` iş akışının artifact'ıdır, Sideloadly ile kurulur (ADR-0004). Öbür platformlarla karşılaştırma: `docs/parity.md`.

## [0.3.1] - 2026-12-29
Öbür platformlarda olanların hepsi. Simülatörde denendi, gerçek iPhone'da henüz denenmedi.
- **İstasyon arama:** yazdıkça bulur; klavyenin ara tuşu türe ve sanatçıya da bakar. Dokun: dinle, `+`: listene ekle. Popüler istasyonlar, ülke süzgeci, adresle ekleme.
- **Öneriler ve Keşfet:** 24 tarzdan en çok altısı seçilir veya dinlediklerin izinle kullanılır. "Beğendim, ekle" ve "Beğenmedim, geç"; istenirse Sonraki de öneriye geçer (Akıllı Next).
- **Geçmiş ve favoriler:** son 200 şarkı, kapağı, tarzı ve yılıyla. Şarkıya dokununca seçtiğin müzik servisinde açılır. Favoriler web uygulamasıyla Spotify'a aktarılır.
- **Paylaşma:** şarkı veya istasyon kapaklı bir resim ve bağlantıyla. `radiolet:` bağlantıları uygulamada açılır.
- **Liste dosyası:** öbür platformların `stations.txt` dosyasını yazar ve okur.
- Çalan kartında ve kilit ekranında şarkının kapağı, yoksa istasyonun logosu. Uyku zamanlayıcısı, "Açılınca çal", istasyonu düzenleme ve sıralama.
- Türkçe ve İngilizce, sistemin diline göre. Uygulama simgesi. Görünen ad "RadioLet".
- Şarkı adlarını okuyan bağlantı koparsa yeniden kurulur; eskiden ad güncellenmez olurdu.

## [0.3.0] - 2026-12-28
İlk denenebilir sürüm. Gerçek iPhone'da henüz denenmedi.
- İstasyon listesi: 9 istasyonla gelir (öbür platformlarla aynı). `+` ile ad ve adres yazılarak eklenir, sola kaydırınca silinir.
- Arka planda ve ekran kilitliyken çalma.
- Çalan şarkının adı, istasyon gönderiyorsa.
- Kilit ekranı ve kulaklık düğmeleri: çal, durdur, önceki ve sonraki istasyon.
- Yayın koparsa kendiliğinden yeniden bağlanır, 30 dakika sonra vazgeçer. Uygulama arka plandaysa iOS bu süreyi kısaltır; kalanı uygulama açılınca denenir.
- Telefon görüşmesi bitince yayın sürer; kulaklık çıkarılınca durur.
- Arayüz yalnız Türkçe, uygulama simgesi yok.
