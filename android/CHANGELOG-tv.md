# Changelog — Android TV
Etiket `tv-vX.Y.Z` (ADR-0008). 0.3.0 ve öncesi: kökteki `CHANGELOG.md`.

## [0.3.2] - {{yayın tarihi}}
- İstasyon düzenlenince, taşınınca veya silinince liste dosyasındaki yorumlar artık silinmiyor.
- Öneriler çeşitlendi: her yedi öneride sana göre dört istasyon, sevdiğine yakın bir türden, başka bir ülkeden ve günün sürprizi olarak birer istasyon. Nedeni satırda yazar. Aynı yayın grubundan iki istasyon gelmez, liste her gün değişir.
- Keşfet artık 7 yerine 21 istasyonu dolaşır.
- Geçmiş > **Bu istasyon**: çalan istasyonun son çaldığı şarkılar, saatiyle; Radyo Eksen (10), SomaFM (15–20), Metro FM, Joy, Süper FM ve StreamTheWorld'deki diğer istasyonlar (30). Listesi olmayan istasyonda burada duyduğun şarkılar görünür. Liste yalnız sekme açılınca istenir.
- Akıllı Next `↑` menüsünden açılıp kapanır. Açınca dinleme kaydı da açılır.
- Ayarlar > Çalma ve veri > Tampon: 0,5, 1, 3, 5 veya 8 sn. Ses bu kadar birikince başlar; eskiden hep 1 saniyeydi, artık Windows'taki gibi 3 saniye. Yayın takılıyorsa artır.
- İstasyonların ses düzeyi dengelendi: her istasyon çalarken bir kez ölçülür (10. saniyede ilk, 45. saniyede kesin değer) ve yüksek olanlar −18 LUFS'a kısılır; sessizler yükseltilmez, müzik sıkıştırılmaz. Ayarlar > Çalma ve veri > Ses düzeyini dengele; başta açık.
- `↑` > Düzenle > "Ses ayarı…": o istasyon için beş kademe ince ayar.
- `↑` > Düzenle > "Gruba taşı…": istasyonlar gruplara ayrılır ("Gece", "Haber"). Önceki ve sonraki, çalan istasyonun grubunda döner. Grubun başlığından adı değişir veya grup silinir; silinince istasyonlar ana listeye döner. `←` ve `→` da grupta kalır.
- Geçmiş'te şarkının menüsünde "Listeye ekle…": Favoriler'in yanında en çok 12 şarkı listesi. Bir şarkı birden çok listede olabilir; kalp bugünkü gibi Favoriler içindir. Geçmiş'te Favoriler sekmesine bir daha basınca listeler açılır: seç, yeni aç, adını değiştir, sil.
- Google ile eşitleme, isteğe bağlı: favoriler ve şarkı listeleri bütün cihazlarında aynı olur, istersen dinleme geçmişi de. Kayıtlar kendi Drive'ındaki görünür RadioLet klasöründe durur; uygulama öteki dosyalarını göremez. İlk girişte cihazdaki şarkılar silinmez, birleştirilir. Çıkarken dosyalar Drive'ın çöp kutusuna atılabilir. Ayarlar > Hesap ve cihazlar; ekrandaki QR kodu telefonla okut, kodu yaz.
- Telefondan veya bilgisayardan yönetme: girişten sonra Ayarlar > "Bu cihaz ağdan yönetilebilsin" açılınca aynı ağdaki, aynı hesaptaki cihazların burada çalıp durdurabilir, sesi ve istasyonu değiştirebilir (radyo açıkken). Komutlar imzalıdır, yalnız aynı hesabın cihazından kabul edilir ve internetten geçmez. Baştan kapalıdır.
- Geçmiş'teki silme düğmesi kalktı: yanlışlıkla basınca bütün geçmiş gidiyordu. Silmek artık Ayarlar > "Şarkı geçmişini sil"de, onay sorarak. "Şarkı geçmişi tut"u kapatmak geçmişi silmez, yalnız yeni kayıt almaz.
- Gizlilik politikası: ne nereye gidiyor, ne nerede duruyor, nasıl silinir. Hakkında > "Gizlilik politikası"; TV adresini telefon için kod olarak gösterir.
- İstasyon grubunun menüsünde "Grubu yukarı taşı / aşağı taşı".
- Güncelleme artık ne olduğunu söylüyor: indirme çubuğu, dosyanın doğrulanması, Android'in sorusu ve sebebiyle hata (bağlantı, dosya, yer, başka kaynak) tek pencerede; Vazgeç ve Yeniden dene düğmeleri var. Kurulumda uygulamanın kapanacağını önceden yazar, yeniden açınca yeni sürümü söyler. İlk kez 0.3.2'den sonraki güncellemede görünür.

## [0.3.1] - {{yayın tarihi}}
- Yeni ana ekran: çalan radyo ekranı doldurur ve kumanda onu doğrudan yönetir. `←` önceki, `→` sonraki istasyon, OK durdurur veya çalar.
- `↓` istasyonları dört sütunda açar, çalan istasyondan başlar; OK dinletir, Geri hiçbir şeyi değiştirmeden çalana döner.
- `↑` menüyü açar: Favori, Ara, Keşfet, Geçmiş, Uyku, Düzenle, Ayarlar. Listede olmayan istasyonda Listeye ekle.
- Sessize alma: çalan ekranda OK'e uzun bas; tekrar OK sesi açar. Başka istasyona geçince veya durdurunca ses kendiliğinden geri gelir. İstasyonu düzenleme artık menüdeki "Düzenle"de.
- "Yenilikler ve kullanım" sayfası: yeni sürümden sonra bir kez kendiliğinden açılır, sonra Ayarlar > Hakkında'da durur.
- Ayarlar > Hakkında > "Hata bildir veya öner": ekrana QR kod gelir, telefonla okutunca form açılır; sürüm ve TV modeli yazılı gelir. Uygulama kendisi bir şey göndermez.
- `→` ile yanlışlıkla geçilen istasyondan `←` ile geri dönülür, Akıllı Next açıkken de.
- TV'nin ana ekranında RadioLet satırı: Önceki, Çal / Durdur, Sonraki ve istasyonların. Uygulamayı açmadan, uygulama kapalıyken de çalışır. İlk açılıştan sonra en alta gelir; yukarı taşımak veya gizlemek TV'nin "Ana ekranınızı özelleştirme" bölümünden. Google TV'de görünmeyebilir.
- Menüdeki düğmelerin yeri sabit: o an işe yaramayan (şarkı adı yokken Favori, radyo dururken Uyku) soluk durur, basılınca nedenini söyler.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki istasyonun adresi, türü ve logosu aranırken dışarı gönderilmez; yalnız adıyla sorulur.
- Ayarlar > Keşif > "Sevdiğin tarzlar": 6 yerine 24 tarz (caz, türkü, arabesk, metal…), en çok altısı seçilir; seçilen her tarzdan en az bir istasyon önerilir (uygun istasyon varsa).
- Kapak, tarz ve yıl artık Deezer'dan değil, MusicBrainz ve Cover Art Archive'dan gelir; başka şarkının kapağı gösterilmez. Kapak birkaç saniye sonra gelebilir, o ana kadar istasyonun logosu durur; aynı şarkı yeniden çalınca hemen gelir.
- Düzeltme: radyo arka planda çalarken TV'nin ana ekranındaki kartta "Aç" ve "Durdur" çalışmıyordu.
- TV'nin artık kendi sürümleri var; uygulama yalnız onları önerir. 0.3.0 ve öncesi bu sürümü kendisi göremez: `radiolet-tv.apk` bir kez elle kurulur, istasyonlar ve favoriler kalır.
