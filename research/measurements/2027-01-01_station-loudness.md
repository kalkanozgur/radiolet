# İstasyonların ses düzeyi ve Windows'ta ölçüm yolu

- **Soru:** İstasyonlar arası fark ne kadar, hedef −18 LUFS tutar mı? Windows'ta yeni bağımlılık olmadan ölçülebilir mi?
- **Düzenek:** Windows 11, ffmpeg 9.1 `ebur128=peak=true`. 24 istasyon (9 varsayılan, 15'i radio-browser'dan: pop, haber, caz, klasik, dans, konuşma, metal). Yayın yeniden kodlanmadan 45 sn kaydedildi, aynı anda. Tarih: 2027-01-01 akşamı (TSİ). Veri: aynı adlı `.csv`.
- **Sınır:** Tek an, 45 sn. Reklam, sessiz parça veya program değişimi sonucu oynatır.

## Düzeyler
- −5,9 (Dance Wave!) ile −22,7 LUFS (Radyo Sputnik) arası: **17 LU**. Varsayılan 9 istasyonda bile 15 LU.
- 24'ün 22'si −18'in üstünde. Yalnız kısmayla bu 22'si −18'e iner; kalan en büyük fark 4,7 LU (Sputnik).
- İlk 10 sn ile 45 sn arasında 20 istasyonda fark ≤ 1,2 LU; 4'ünde 2,7–3,4 LU (ROCK FM, 1310 The Ticket, Radyo Eksen, Türk Rock FM).

## Windows'ta ölçüm
- Deneme programı: `research/experiments/2027-01-01_windows-loudness/`. Sıkıştırılmış ses bellekten Media Foundation ile çözülür, BS.1770 düzeyi hesaplanır. Yalnız `windows` crate'i.
- 24 kaydın hepsi (MP3 ve AAC) çözüldü; ffmpeg ile **en büyük fark 0,1 LU** (sınır 0,5).
- 45 sn'lik ses başına 47–188 ms işlemci. Sürecin belleği 1,4 → en çok 5,0 MB.
- **Denenmedi:** uygulamanın içinde, çalarken; uygulamanın exe boyutuna etkisi; HLS yayında sesin nereden alınacağı (Windows kendisi açıyor); `SetVolume`'un dB karşılığı.

## Karar
- Hedef −18 LUFS, yalnız kısma.
- 10 sn'de geçici, 45 sn'de kesin değer.
- Windows'ta yol Media Foundation; ses yakalama (loopback) ve AudioGraph gerekmez.
