# Android telefon: arka planda bellek neden 40 MB'ı aşıyor
- **Cihaz:** Samsung Galaxy M21 (SM-M215F), Android 12, Wi-Fi, pil %17. **Derleme:** `dev`, 5354e1a, asıl anahtarla imzalı.
- **Hipotez:** Fark çalmadan değil, bir kez açılmış arayüzden geliyor.
- **Düzenek:** `dumpsys meminfo`, TOTAL PSS (kB / 1000), her durumda tek örnek. (1) Uygulama açılır, çalar, ana ekrana dönülür. (2) Görev kapatılır, süreç bitirilir, medya tuşuyla ekran açılmadan çalınır.
- **Sonuç:** Ekransız 18,6 MB; 2026-12-23'teki 19,1 MB ile aynı. Ekran bir kez açılınca arka planda 45–46 MB; aynı gün başka oturumlarda 43–55 MB. Fark başlıca yerel yığın (10 MB), çizim belleği (6 MB), kitaplık ve ART sayfaları.
- **Yorum:** Özellikler çalma belleğini büyütmemiş; eski ölçüm büyük olasılıkla ekransız alınmış (o gün yazılmamış).
- **Karar (kullanıcı, 2026-12-27):** Sınır ekran açılmadan 40 MB, açıldıktan sonra 60 MB.
- **Denenmedi:** Arka planda ekranı kapatmanın (activity bitirme) ne kadar kazandıracağı.
- **Sınır:** Tek cihaz, tek örnek; istasyonlar aynı olmayabilir.
