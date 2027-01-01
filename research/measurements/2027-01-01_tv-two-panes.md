# TV'de iki bölmeli istasyon ekranı

- **Soru:** Solda gruplar, sağda istasyonlar; 1 GB bellekli eski bir TV'de kumandayla rahat ve hızlı mı?
- **Düzenek:** Android 9 TV emülatörü (`android-28;android-tv;x86`), 1 GB bellek, 2 çekirdek, yazılımla çizim, 1080p. `main` 2fd7fda, küçültülmüş yayın derlemesi. 15 deneme grubu, biri 500 istasyonlu. Tuşlar `input keyevent`, kareler `dumpsys gfxinfo`. Veri: aynı adlı `.csv`. Yama ve görüntüler: `research/experiments/2027-01-01_tv-two-panes/`.

## Sonuç
| | Bugünkü ekran | İki bölme |
|---|---|---|
| Açılış (tek okuma) | 992 ms | 1087 ms |
| Bellek, liste açık (PSS, tek okuma) | 33 MB | 42 MB |
| Bellek, 500 istasyonlu grup (tek okuma) | – | 37 MB |
| APK (imzasız) | 1.286.548 bayt | 1.289.448 bayt |
| Çökme | 0 | 0 |

- Isındıktan sonra karelerin yarısı 11–17 ms, %90'ı 22 ms altında. Hemen açılışta ilk gezinmede yavaş: %90'ı 30–48 ms.
- Bugünkü ekranın kare sonuçları turdan tura çok değişti (15–28 ms); iki ekran arasında hız farkı var denemez.
- `←` en soldaki istasyondan gruplara, `→` grupta kalınan istasyona götürür. Grup değişince sağ taraf hemen yenilenir.
- Bulunan kusur: gruplara dönünce sol liste zıplıyordu; `setSelectionFromTop` ile düzeldi.

## Sınırlar
- Emülatör işlemcisi gerçek TV çubuğundan hızlı; bellek sınırı gerçekçi, hız değil. Gerçek TV'de denenmedi.
- Çalma sırasında, koyu temada, TalkBack ile denenmedi. Bellek okumaları tek.

## Karar
İki bölme yapılabilir, yeni bağımlılık gerekmez. Asıl sürümde eklenecekler:
- Grupta OK, `→` gibi sağa geçsin.
- Basılı OK menüsü seçili grubun istasyonuna uygulansın (denemede ana listeye bağlı kaldı).
- Alttaki ipucu satırı gruplardayken değişsin.
