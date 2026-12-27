# Windows 0.3.1, 20 dakika kesintisiz çalma (2026-12-28 00:46–01:07)
- **Düzenek:** Sürüm derlemesinin (863.744 bayt) test kopyası, kendi veri klasörüyle; Radio Paradise Rock 192 kbit MP3, şarkı adı ve kapak açık, pencere hiç açılmadı. Ses yalnız ses karıştırıcısında kısıldı, uygulama normal çaldı. 30 saniyede bir okundu, 39 satırın hepsinde ses sinyali vardı.
- **Cihaz:** Geliştirme bilgisayarı, Windows 11.

| | İlk 5 dk ort. | Son 5 dk ort. | En çok |
|---|---|---|---|
| Özel bellek (MB) | 10,6 | 13,2 | 13,5 |
| CPU (tek çekirdeğin %'si) | 1,5 | 1,7 | 2,2 |
| Handle | 833 | 837 | 870 |
| İş parçacığı | 17 | 15 | 22 |

- **Sonuç:** Çökme ve kesinti yok, bellek 30 MB sınırının altında. Ama bellek yeni şarkılarla basamak basamak arttı ve 20 dakikada düzleşmedi: artışın durduğu **gösterilmedi**.
- **Karşılaştırma:** Kullanıcının 9,5 saattir açık kopyası (daha eski derleme, pencereleri de kullanılmış) 19,8 MB özel bellek, 1317 handle.
- **Karar:** 0.3.1 etiketinden önce 8 saatlik `soak.ps1` gerekli; bellekle birlikte handle sayısına da bakılacak.
