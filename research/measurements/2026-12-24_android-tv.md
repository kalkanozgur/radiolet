# Android TV: bellek ve işlemci
- **Cihaz:** Vestel Android TV, Android 14, armeabi-v7a, 1,4 GB RAM, 1920x1080 arayüz, Wi-Fi.
- **Derleme:** küçültülmüş sürüm derlemesi, deneme anahtarıyla imzalı.
- **Düzenek:** Uygulama çalarken `dumpsys meminfo` ve 20 sn arayla `/proc/<pid>/stat` farkı.
- **Sonuç:** Bellek 47–53 MB PSS (36 MB özel; 5–7 MB'ı ekran çizim belleği). Taze açılışta arka planda 48 MB. İşlemci bir çekirdeğin %6'sı.
- **Karşılaştırma:** Aynı ölçüm telefonda (Galaxy M21, Android 12) 19 MB idi; 40 MB sınırı o ölçüme göre konmuştu. TV bu sınırı aşıyor. Farkın nedeni ayrıntılı incelenmedi.
- **Karar:** TV için ayrı sınır: 60 MB (konsey önerdi, kullanıcı onayladı, 2026-12-24).
- **Sınır:** Tek TV, tek ölçüm. Ses kapalıydı.
