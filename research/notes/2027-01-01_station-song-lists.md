# Radyonun çaldığı şarkıların listesi

**Soru:** Radyo Eksen ve diğer istasyonların son çaldığı şarkılar uygulamada gösterilebilir mi? Kaynaklar 2027-01-01'de canlı denendi; görüş: Sonnet, Gemini Hydrogen, DeepSeek.

| İstasyon | Kaynak | Ne verir | Web okuyabilir mi |
|---|---|---|---|
| Radyo Eksen | `radioeksen.com/umbraco/api/EksenApi/GetLast10Songs` | Son 10 şarkı, saatiyle | Hayır (CORS yok) |
| Metro FM, Joy FM, Joy Türk, JoyTürk Rock, Süper FM, Joy Jazz | Triton `np.tritondigital.com/public/nowplaying` | 50'ye kadar, süresiyle | Evet |
| SomaFM | `somafm.com/songs/<kanal>.json` | 15–20 | Evet |
| Radio Paradise | `api.radioparadise.com/api/nowplaying_list` | 50 | Görülmedi |
| Türk Rock FM | `yayin5.radyohizmeti.com/8090/played.html` | 20, HTML sayfa | Hayır |
| Kral | çalan, önceki, sonraki | 3 | Evet |
| ROCK FM, CGTN | yalnız çalan şarkı | — | — |
| ODTÜ, Power | kapalı veya özel | — | — |

## Yollar
| | Doğrudan sorma (öneri) | Kendi toplayıcımız (GitHub Action → Pages) |
|---|---|---|
| Nasıl | Liste açılınca uygulama istasyonun kaynağına sorar | Zamanlanmış iş listeleri toplar, uygulamalar bizden okur |
| Artı | Anlık, bakım az, veri bizde durmaz | Web'de Eksen de çalışır, ayrıştırma tek yerde |
| Eksi | Web'de Eksen olmaz; kaynak değişirse sürüm gerekir | 5–15 dk gecikme, başkasının verisini yayımlama riski |

## Karar (konsey, 2027-01-01; kullanıcı kararı konseye bıraktı)
Codex, Gemini Hydrogen ve DeepSeek oybirliğiyle **doğrudan sorma**; web'de Radyo Eksen için istasyonun sayfasına bağlantı ve burada duyulan şarkılar. İlk turda Hydrogen ve DeepSeek toplayıcı demişti.

- Geçmiş sayfasında üçüncü sekme: "Radyoda". Hangi listenin göründüğü üstünde yazar.
- Yalnız sekme açılınca sorulur; arka planda istek yok, kendiliğinden yenilenmez.
- Kaynaklar: Triton, SomaFM, Radyo Eksen. Ortak örnekler: `testdata/station-songs.txt`.
- **Radio Paradise çıkarıldı** (konsey istemişti): listesi yayının sırası değil. 3–5 dakikalık şarkılar 20–40 sn arayla görünüyor; yayında çalan şarkı listede beşinci sıradaydı.
- **Türk Rock FM ertelendi:** HTML sayfa ayrıştırmak kırılgan.
- Bilinen karşı görüş: kaynak biçimi değişirse eski sürümlerde liste gelmez; o zaman burada duyulanlar görünür.

**Doğrulanmadı:** Radyo Eksen'in kullanım şartları, laut.fm, onlineradiobox.
