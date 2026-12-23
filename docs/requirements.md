# Gereksinimler

## Amaç
Traydio'nun temel işini (tepsiden radyo dinlemek) çok daha az bellek ve diskle yapmak.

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

Kapsam dışı (Traydio'da var, istenmedi): cihaza yansıtma, Last.fm, yerel müzik, beyaz gürültü, mini oynatıcı, çoklu dil.

## Çevre
Windows 11 x64'te denendi. Windows 10 ve ARM64: doğrulanmadı.

## Kabul kriterleri
| Ölçüt | Sınır |
|---|---|
| Çalarken özel bellek | ≤ 30 MB |
| Exe boyutu | ≤ 1 MB |
| Çalarken işlemci | bir çekirdeğin ≤ %3'ü |
| `software/tests/e2e.ps1` | 0 hata |
