# Gereksinimler

## Amaç
Windows tepsisinden, Android telefondan ve televizyondan radyo dinlemek; çok az bellek ve disk kullanmak.

## Fonksiyonel gereksinimler (Windows)
| # | Gereksinim | Durum |
|---|---|---|
| F1 | Tepsi simgesi: sol tık panel, sağ tık son istasyonu çal/durdur | Var |
| F2 | İstasyon listesi düz metin dosyasında | Var |
| F3 | Ses düzeyi; son istasyon ve ses hatırlanır | Var |
| F4 | Yayın kopunca yeniden bağlanma | Var |
| F5 | radio-browser.info üzerinden arama ve ekleme | Var |
| F6 | Çalan şarkı adı (ICY gönderen istasyonlarda) | Var |
| F7 | Ses gelmiyorken simge yeşil-turuncu yanıp söner | Var |
| F8 | Android sürümü (aşağıda) ve iOS sürümü | Android yazıldı, cihazda denenmedi; iOS TBD |
| F9 | Kesintisiz çalma için ayarlanabilir tampon (0,5–8 sn) | Var (MP3 ve AAC; HLS'te Windows'un tamponu) |
| F10 | Her istasyonun kendi ses düzeyi | Var |
| F11 | Ayarlar ve hakkında sayfası | Var |
| F12 | Şarkı değişince bildirim, şarkıyı müzik servisinde arama | Var |
| F13 | GitHub'dan güncelleme (doğrulanmış indirme, kullanıcı onayıyla) | Var |

Kapsam dışı: cihaza yansıtma, Last.fm, yerel müzik, beyaz gürültü, mini oynatıcı, çoklu dil.

## Android gereksinimleri
| # | Gereksinim | Durum |
|---|---|---|
| A1 | İstasyon listesi: çal, durdur, ekle, düzenle, sırala, sil | Yazıldı, cihazda denenmedi |
| A2 | radio-browser.info araması | Yazıldı, cihazda denenmedi |
| A3 | Arka planda çalma; bildirim, kilit ekranı, kulaklık düğmeleri | Yazıldı, cihazda denenmedi |
| A4 | Çalan şarkı adı (ICY gönderen istasyonlarda) | Yazıldı, cihazda denenmedi |
| A5 | Kopunca kendiliğinden yeniden bağlanma | Yazıldı, cihazda denenmedi |
| A6 | Önceki/sonraki istasyon (bildirim, kulaklık, kumandada kanal +/−) | Yazıldı, cihazda denenmedi |
| A7 | Aynı APK Android TV / Google TV ve TV çubuklarında kumandayla kullanılır | Yazıldı, cihazda denenmedi |

Android'in ilk sürümünde yok: şarkıyı müzik servisinde arama, istasyon başına ses, tampon ayarı, uygulama içi güncelleme.

## Çevre
Android 6.0 (API 23) ve üstü hedeflenir; hiçbir cihazda denenmedi. Android 7.0 ve öncesinde istasyon arama ve Let's Encrypt sertifikalı https yayınların çalışmaması beklenir: ISRG Root X1 kökü o sürümlerde yok.

Windows 11 x64'te denendi. Windows 10 ve ARM64: doğrulanmadı.

## Kabul kriterleri
| Ölçüt | Sınır |
|---|---|
| Çalarken özel bellek | ≤ 30 MB |
| Exe boyutu | ≤ 1 MB |
| APK boyutu (sürüm derlemesi) | ≤ 2 MB |
| Android'de çalarken bellek | TBD (ilk ölçümden sonra) |
| Çalarken işlemci | bir çekirdeğin ≤ %3'ü |
| MP3/AAC yayında çalarken kesinti (60 sn) | 0 |
| `software/tests/e2e.ps1` | 0 hata |
