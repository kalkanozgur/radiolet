# ADR-0017 — Ses farkı istasyon başına sabit kısmayla giderilir

- **Durum** Kabul (0.3.2 yol haritası, kullanıcı, 2027-01-01). Kod Aşama 3'te.
- **Karar** İstasyonun algılanan düzeyi (LUFS, BS.1770) çalarken ölçülür; −18 LUFS'un üstündeyse sabit miktarda kısılır, altındaysa dokunulmaz. 10 sn'de geçici, 45 sn'de kesin değer, sonra hatırlanır. Windows'ta ölçüm Media Foundation ile, Android'de kendi ses yolunda.
- **Neden** 24 istasyon arasında 17 LU fark ölçüldü, 22'si hedefin üstünde ([ölçüm](../../research/measurements/2027-01-01_station-loudness.md)). Yalnız kısma bozulma yapmaz. Media Foundation ffmpeg'den en çok 0,1 LU ayrıldı, yeni bağımlılık yok.
- **Açık** Windows'ta HLS yayınlar; `SetVolume` değerinin dB karşılığı; uygulamanın içinde işlemci ve bellek.
- **Elenen** Sürekli değişen otomatik ses ve sıkıştırma (müziği dalgalandırır); sessizi yükseltme (bozulma).
