# Changelog — iOS
Etiketi ve yayını yok: imzasız `radiolet.ipa`, `ios` iş akışının artifact'ıdır, Sideloadly ile kurulur (ADR-0004). Öbür platformlardaki 0.3.1 yeniliklerinin çoğu burada yok: `docs/parity.md`.

## [0.3.1] - 2026-12-28
İlk denenebilir sürüm. Gerçek iPhone'da henüz denenmedi.
- İstasyon listesi: 9 istasyonla gelir (öbür platformlarla aynı). `+` ile ad ve adres yazılarak eklenir, sola kaydırınca silinir.
- Arka planda ve ekran kilitliyken çalma.
- Çalan şarkının adı, istasyon gönderiyorsa.
- Kilit ekranı ve kulaklık düğmeleri: çal, durdur, önceki ve sonraki istasyon.
- Yayın koparsa kendiliğinden yeniden bağlanır, 30 dakika sonra vazgeçer. Uygulama arka plandaysa iOS bu süreyi kısaltır; kalanı uygulama açılınca denenir.
- Telefon görüşmesi bitince yayın sürer; kulaklık çıkarılınca durur.
- Arayüz yalnız Türkçe, uygulama simgesi yok.
