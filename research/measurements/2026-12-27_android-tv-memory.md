# Android TV çubuğunda bellek (0.3.1'in yeni ekranı)
- Cihaz: Xiaomi MiTV-AYFR0, Android 14. İmzalı deneme derlemesi `4be8416`, koyu tema.
- Yöntem: `dumpsys meminfo io.github.kalkanozgur.radiolet`, `TOTAL PSS`. Ekran açık ve çalarken bir kez; ana ekrana geçtikten 12 sn sonra bir kez. İstasyon: Radio Bergamo.
- Sonuç: ekranda 36 MB, arka planda 33 MB; sınır 60 MB.
- Sınırlılık: durum başına tek okuma; uzun süre izlenmedi.
