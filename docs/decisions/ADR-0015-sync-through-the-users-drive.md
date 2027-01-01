# ADR-0015 — Eşitleme kullanıcının kendi Google Drive'ıyla

- **Durum** Öneri. Deneme olumlu ([sonuç](../../research/experiments/2027-01-01_drive-two-clients/README.md)); kullanıcının kabulünü bekliyor.
- **Karar** Google ile giriş isteğe bağlı, kapsam yalnız `drive.file`: uygulama yalnız kendi açtığı dosyaları görür. Cihaz başına bir dosya, birleştirme cihazda ([veri biçimi](../data-format.md) §3). Eşitlenenler: favoriler, şarkı listeleri, ayrı izinle geçmiş, istasyonların ölçülen ses düzeyi.
- **Neden** Sunucu işletilmez, dinleme verisi bizde durmaz. Konsey: Drive 4, kendi sunucumuz 2.
- **Sonuçları** F15 ve F16'daki "yalnız bilgisayarda" sözü, geçmiş eşitlemesini açan için değişir; metinler Aşama 6'da güncellenir. Gizlilik politikası sayfası gerekir. Web'de oturum yaklaşık saatte bir yenilenir.
- **Bedeli** Eşitleme dosyaları kullanıcının Drive'ında görünür; silinir veya değiştirilirse uygulama bozulmadan devam etmeli.
- **Elenen** Gizli uygulama klasörü (`drive.appdata`): Google, TV'deki kodla girişte bu izni reddediyor; Cloudflare sunucusu (işletme ve veri sorumluluğu); istasyon listesinin ilk sürümde eşitlenmesi (elle düzenlenen dosya ve sıra çakışmaları, konseyde 3'e 1).
