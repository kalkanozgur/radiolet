# Gereksinimler

## Amaç
Tepsiden radyo dinlemek; çok az bellek ve disk kullanmak.

## Fonksiyonel gereksinimler
| # | Gereksinim | Durum |
|---|---|---|
| F1 | Tepsi simgesi: sol tık panel, sağ tık son istasyonu çal/durdur | Var |
| F2 | İstasyon listesi düz metin dosyasında | Var |
| F3 | Ses düzeyi; son istasyon ve ses hatırlanır | Var |
| F4 | Yayın kopunca yeniden bağlanma | Var |
| F5 | radio-browser.info üzerinden arama ve ekleme | Var |
| F6 | Çalan şarkı adı (ICY gönderen istasyonlarda) | Var |
| F7 | Ses gelmiyorken simge yeşil-turuncu yanıp söner | Var |
| F8 | Android ve iOS sürümü | TBD |
| F9 | Kesintisiz çalma için ayarlanabilir tampon (0,5–8 sn) | Var (MP3 ve AAC; HLS'te Windows'un tamponu) |
| F10 | Her istasyonun kendi ses düzeyi | Var |
| F11 | Ayarlar ve hakkında sayfası | Var |
| F12 | Şarkı değişince bildirim, şarkıyı müzik servisinde arama | Var |
| F13 | GitHub'dan güncelleme (doğrulanmış indirme, kullanıcı onayıyla) | Var |

Kapsam dışı: cihaza yansıtma, Last.fm, yerel müzik, beyaz gürültü, mini oynatıcı, çoklu dil.

## Çevre
Windows 11 x64'te denendi. Windows 10 ve ARM64: doğrulanmadı.

## Kabul kriterleri
| Ölçüt | Sınır |
|---|---|
| Çalarken özel bellek | ≤ 30 MB |
| Exe boyutu | ≤ 1 MB |
| Çalarken işlemci | bir çekirdeğin ≤ %3'ü |
| MP3/AAC yayında çalarken kesinti (60 sn) | 0 |
| `software/tests/e2e.ps1` | 0 hata |
