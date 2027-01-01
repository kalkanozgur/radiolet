# Ses dengesi: kısma sonrası fark, `SetVolume` ve HLS

- **Sorular:** Bir kez ölçülen kısma, istasyonun sonraki yayınında da tutuyor mu? Windows'ta `MediaPlayer.Volume` kaç dB'dir? HLS yayın nasıl ölçülür?
- **Düzenek:** Windows 11, ffmpeg 9.1 `ebur128`. Saat 17:00 dolayındaki 24 istasyonluk ölçümden ([ilk ölçüm](2027-01-01_station-loudness.md)) bulunan kısma, aynı istasyonların yaklaşık iki saat sonraki 45 sn'lik yayınına hesapla uygulandı. Veri: aynı adlı `.csv`.

## Sonuç
| Hedefin üstündeki 22 istasyon | En sessiz – en yüksek | Ortadaki %80 |
|---|---|---|
| Önce | −18,0 … −6,9 (11,1 LU) | 9,4 LU |
| Kısma sonrası | −19,4 … −14,0 (**5,4 LU**) | 3,4 LU |

- Ölçüldüğü anda fark 0'dır; sonradan kalan fark programın değişmesinden gelir. En çok kayanlar: Radio Caprice Nu Metal (4,0 LU), Radyo Eksen (3,2), CGTN (2,3), ROCK FM (2,2).
- Plandaki ≤ 3 LU sınırı iki saat sonra **tutmuyor**. Kalanı kullanıcı istasyon başına ince ayarla düzeltir; 45 sn'den uzun ölçmek veya arada yeniden ölçmek denenmedi.

## Windows
- `MediaPlayer.Volume` doğrusal genliktir: 0,5 → −5,9 dB, 0,25 → −11,8 dB, 0,3 → −10,2 dB (beklenen −6,0, −12,0, −10,5). Duyulmayan −50 dBFS tonla, ses aygıtının tepe ölçeriyle okundu. Deneme: `research/experiments/2027-01-01_windows-volume/`.
- HLS: parçalar ayrıca indirilir ve Media Foundation'a verilir. AAC (Radyo Eksen) ve taşıma akışı (BBC 6 Music, RTL, CCTV) ffmpeg ile aynı çıktı (fark 0,0 LU). MP4 parçalı HLS ölçülmez.

## Android
- TV emülatörü (Android 9): Rock Antenne Classic 10. sn'de −11,4, 45. sn'de −10,2 LUFS; bellek 45,7 MB (sınır 60).

## Web
- Yerleşik tarayıcıda canlı: Radyo Eksen −14,7, Rock Antenne −9,5, Radio Paradise −8,7 ve −13,5. SomaFM 403 verdi, ölçülmedi.

## Ölçülmeyen
- Windows uygulamasının içinde, çalarken işlemci ve bellek (canlı test kullanıcıyı bekliyor). Denemede 45 sn'lik ses başına 47–188 ms işlemci, en çok 5 MB.
- Gerçek telefon ve TV.
