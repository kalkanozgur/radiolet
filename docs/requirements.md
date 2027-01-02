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
| F5 | radio-browser.info üzerinden yazarken arama, eklemeden dinleme, ekleme | Var |
| F15 | İsteğe bağlı istasyon önerisi; dinleme geçmişi yalnız bilgisayarda, kapatınca silinir | Var |
| F16 | Dinleme geçmişi (istasyon, şarkı): son 200 kayıt, cihazda; ayarlardan onayla silinir, kapatmak silmez. İzin verilirse eşitlenir (F24) | Var |
| F21 | Ses dengesi: yüksek istasyonlar ölçülüp −18 LUFS'a kısılır, istasyon başına ince ayar | Var |
| F22 | İstasyon grupları (`stations.txt`); önceki/sonraki çalan grupta kalır | Var |
| F23 | Favoriler'in yanında en çok 12 şarkı listesi (`lists.txt`) | Var |
| F24 | İsteğe bağlı Google girişi: favoriler, listeler ve ayrı izinle geçmiş, kullanıcının kendi Drive'ı üzerinden eşitlenir (ADR-0015) | Var, gerçek hesapla denenmedi |
| F25 | Aynı hesabın aynı ağdaki cihazlarını yönetme: çal, durdur, ses, istasyon; imzalı, sunucusuz, baştan kapalı (ADR-0016, ADR-0018) | Var; PC'den TV, telefondan TV ve PC yönetildi; telefonu yönetme denenmedi |
| F20 | İstasyonun son çaldığı şarkılar (Triton, SomaFM, Radyo Eksen), yalnız sekme açılınca sorulur | Var |
| F18 | Şarkı kapağı, tarzı ve yılı (Android'de MusicBrainz ve Cover Art Archive, Windows'ta Deezer, web'de iTunes; kapatılabilir); kartta kapak, yoksa istasyon logosu | Var |
| F19 | Favori şarkılar: karttan, bildirimden ve geçmişten ekleme, liste, önerilerde kullanım | Var |
| F17 | Koyu/açık/sistem teması (Windows ve web'de ayrıca AMOLED); Türkçe, İngilizce ve sistem dili | Var |
| F6 | Çalan şarkı adı (ICY gönderen istasyonlarda) | Var |
| F7 | Bağlanırken simgenin turuncu dalgaları dışa yayılır; bağlantı yokken kırmızı ve çarpılıdır | Var |
| F8 | Android sürümü (aşağıda) ve iOS sürümü | Android telefonda ve TV'de çalışıyor; iOS TBD |
| F9 | Kesintisiz çalma için ayarlanabilir tampon (0,5–8 sn) | Var (Windows'ta MP3 ve AAC, HLS'te Windows'un tamponu; Android'de hepsi) |
| F10 | Her istasyonun kendi ses düzeyi | Var |
| F11 | Ayarlar ve hakkında sayfası | Var |
| F12 | Şarkı değişince bildirim, şarkıyı müzik servisinde arama | Var |
| F13 | GitHub'dan güncelleme (doğrulanmış indirme, kullanıcı onayıyla) | Var |
| F14 | Önceki, oynat/duraklat, sonraki: panelde düğme, kulaklıkta ve klavyede tuş | Var |

Kapsam dışı: cihaza yansıtma, Last.fm, yerel müzik, beyaz gürültü, mini oynatıcı, Türkçe ve İngilizce dışındaki diller.

## Android gereksinimleri
| # | Gereksinim | Durum |
|---|---|---|
| A1 | İstasyon listesi: çal, durdur, ekle, düzenle, sırala, sil | Var |
| A2 | radio-browser.info araması | Var |
| A3 | Arka planda çalma; bildirim, kilit ekranı, kulaklık düğmeleri | Var |
| A4 | Çalan şarkı adı (ICY gönderen istasyonlarda) | Var |
| A5 | Kopunca kendiliğinden yeniden bağlanma | Var |
| A6 | Önceki/sonraki istasyon (bildirim, kulaklık, kumandada kanal +/−) | Var |
| A7 | Aynı APK Android TV / Google TV ve TV çubuklarında kumandayla kullanılır | Bir TV'de (Vestel) ve bir TV çubuğunda (Xiaomi MiTV-AYFR0) denendi, ikisi Android 14 |
| A8 | Uyku zamanlayıcısı (15/30/60 dk), bitiş saati ekranda | Var |
| A9 | Yanıt vermeyen yayını söyleme; 30 dk ses gelmezse durma | Var (30 dk durma cihazda denenmedi) |
| A10 | Şarkıyı serviste arama, geçmiş ve favoriler (bildirimde +), kapak ve logo, öneri ve popüler | Yazıldı; cihazda denenmedi |

Android'de yok: istasyon başına ses, uygulama içi güncelleme, sanatçı türü sorgusu (MusicBrainz).

## Çevre
Android 6.0 (API 23) ve üstü hedeflenir; Android 12 telefonda (Galaxy M21) ve Android 14 TV'de (Vestel, Xiaomi çubuk) denendi; Android 9 TV yalnız CI'daki emülatörde. Android 7.0 ve öncesinde istasyon arama ve Let's Encrypt sertifikalı https yayınların çalışmaması beklenir: ISRG Root X1 kökü o sürümlerde yok.

Windows 11 x64'te denendi. Windows 10 ve ARM64: doğrulanmadı.

## Kabul kriterleri
| Ölçüt | Sınır |
|---|---|
| Çalarken özel bellek | ≤ 30 MB |
| Exe boyutu | ≤ 1 MB (ölçülen 0,95; 2027-01-01) |
| APK boyutu (sürüm derlemesi) | ≤ 2 MB |
| Android'de arka planda çalarken bellek (PSS) | Telefonda ekran hiç açılmadan ≤ 40 MB (ölçülen 19), ekran açıldıktan sonra ≤ 60 MB (ölçülen 43–55); TV'de ≤ 60 MB (ölçülen 33–53) |
| Android'de çalarken işlemci | TBD (ölçülen: telefonda bir küçük çekirdeğin %16'sı, TV'de bir çekirdeğin %6'sı) |
| Çalarken işlemci | bir çekirdeğin ≤ %3'ü |
| MP3/AAC yayında çalarken kesinti (60 sn) | 0 |
| `software/tests/e2e.ps1` | 0 hata |
| `web/e2e.mjs` (CI) | 0 hata |
