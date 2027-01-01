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

Gemini Hydrogen ve DeepSeek toplayıcıyı önerdi. Denetmen doğrudan sormayı öneriyor: toplayıcı başkasının listesini kendi adımıza yeniden yayımlar; Radyo Eksen'in kullanım şartı bulunamadı.

## Önerilen ilk sürüm
- Çalan istasyonun kartından "Çalan şarkılar": son 10–20 şarkı, saati, dokununca ara / beğen / kopyala.
- Yalnız sayfa açılınca sorulur; arka planda istek yok.
- Kaynaklar: Triton, SomaFM, Radyo Eksen (Windows ve Android). Kaynağı olmayan istasyonda bu cihazda duyulan şarkılar gösterilir.
- TV'de düz liste; TV arayüzü 0.3.2'den sonra.

**Doğrulanmadı:** Radyo Eksen'in kullanım şartları, laut.fm, onlineradiobox.
