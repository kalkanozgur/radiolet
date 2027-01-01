# ADR-0015 — Eşitleme kullanıcının kendi Google Drive'ındaki gizli klasörle

- **Durum** Öneri. Kabulü iki istemcinin (ör. Windows ve TV) aynı klasörü gördüğü denemeye bağlı; görmezse taşıma yolu yeniden seçilir, birleştirme biçimi aynı kalır.
- **Karar** Google ile giriş isteğe bağlı, kapsam yalnız `drive.appdata`. Cihaz başına bir dosya, birleştirme cihazda ([veri biçimi](../data-format.md) §3). Eşitlenenler: favoriler, şarkı listeleri, ayrı izinle geçmiş, istasyonların ölçülen ses düzeyi.
- **Neden** Sunucu işletilmez, dinleme verisi bizde durmaz. Konsey: Drive 4, kendi sunucumuz 2.
- **Sonuçları** F15 ve F16'daki "yalnız bilgisayarda" sözü, geçmiş eşitlemesini açan için değişir; metinler Aşama 6'da güncellenir. Gizlilik politikası sayfası gerekir. Web'de oturum yaklaşık saatte bir yenilenir.
- **Elenen** Cloudflare sunucusu (işletme ve veri sorumluluğu); istasyon listesinin ilk sürümde eşitlenmesi (elle düzenlenen dosya ve sıra çakışmaları, konseyde 3'e 1).
