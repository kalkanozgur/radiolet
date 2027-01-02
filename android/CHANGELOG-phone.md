# Changelog — Android telefon
Etiket `phone-vX.Y.Z` (ADR-0008, ADR-0009). 0.3.0 ve öncesi: kökteki `CHANGELOG.md`.

## [0.3.2] - {{yayın tarihi}}
- İstasyon ekleyince, düzenleyince, taşıyınca veya silince `stations.txt`'teki yorumlar ve elle yazılan diğer satırlar artık silinmiyor; liste kaydedilirken ve açılırken de korunuyor.
- Adı bölünmez boşlukla gelen şarkı geçmişte ikinci kez görünmüyor.
- Öneriler çeşitlendi: her yedi öneride sana göre dört istasyon, sevdiğine yakın bir türden, başka bir ülkeden ve günün sürprizi olarak birer istasyon. Nedeni satırda yazar. Aynı yayın grubundan iki istasyon gelmez, liste her gün değişir.
- Keşfet artık 7 yerine 21 istasyonu dolaşır.
- Geçmiş > **Bu istasyon**: çalan istasyonun son çaldığı şarkılar, saatiyle; Radyo Eksen (10), SomaFM (15–20), Metro FM, Joy, Süper FM ve StreamTheWorld'deki diğer istasyonlar (30). Listesi olmayan istasyonda burada duyduğun şarkılar görünür. Liste yalnız sekme açılınca istenir.
- Akıllı Next ana ekrandaki şimşek düğmesiyle açılıp kapanır; açıkken düğme renklidir. Açınca dinleme kaydı da açılır.
- Ayarlar > Çalma ve veri > Tampon: 0,5, 1, 3, 5 veya 8 sn. Ses bu kadar birikince başlar; eskiden hep 1 saniyeydi, artık Windows'taki gibi 3 saniye. Yayın takılıyorsa artır.
- İstasyonların ses düzeyi dengelendi: her istasyon çalarken bir kez ölçülür (10. saniyede ilk, 45. saniyede kesin değer) ve yüksek olanlar −18 LUFS'a kısılır; sessizler yükseltilmez, müzik sıkıştırılmaz. Ayarlar > Çalma ve veri > Ses düzeyini dengele; başta açık.
- İstasyona basılı tut > "Ses ayarı…": o istasyon için beş kademe ince ayar.
- İstasyon grupları ("Gece", "Haber"): istasyon listesinin sonundaki "Yeni grup" adı sorar, sonra içine girecek istasyonları topluca seçtirir. Grup başlığındaki ⋮ ile istasyon taşınır, ad değişir veya grup silinir; silinince istasyonlar ana listeye döner. Tek istasyon için ⋮ > "Gruba taşı…". Önceki ve sonraki, çalan istasyonun grubunda döner.
- Şarkı listeleri: Geçmiş'te "Listeler" sekmesi. Favoriler'in yanında en çok 12 liste; "Yeni" liste kurar ve dinlediğin şarkılardan topluca ekletir, "Şarkı ekle" sonradan da yapar. Her şarkının ve çalan şarkı kartının yanındaki ⋮ > "Listeye ekle…" alttan açılır: birden çok liste işaretlenir, hemen kaydedilir. Bir şarkı birden çok listede olabilir; kalp yine Favoriler içindir. Spotify'a aktarma her listede, ⋮ içinde.
- Google ile eşitleme, isteğe bağlı: favoriler ve şarkı listeleri bütün cihazlarında aynı olur, istersen dinleme geçmişi de. Kayıtlar kendi Drive'ındaki görünür RadioLet klasöründe durur; uygulama öteki dosyalarını göremez. İlk girişte cihazdaki şarkılar silinmez, birleştirilir. Çıkarken dosyalar Drive'ın çöp kutusuna atılabilir. Ayarlar > Hesap ve cihazlar; ekrandaki kod google.com/device adresine yazılır.
- Aynı ağdaki cihazlarını yönet: girişten sonra Ayarlar > "Ağdaki cihazlarım" (istersen ana ekrandaki simge) TV'ndeki, bilgisayarındaki veya başka telefonundaki RadioLet'i bulur; bir cihaz seçilince çalan istasyon ve şarkı, çal/durdur, ses çubuğu ve istasyonları tek sayfada görünür, sayfa açıkken kendini yeniler. "Bu cihaz ağdan yönetilebilsin" açılınca öbürleri de burayı yönetir (radyo açıkken). Android 17 yerel ağ izni sorar. Komutlar imzalıdır, yalnız aynı hesabın cihazından kabul edilir ve internetten geçmez. Baştan kapalıdır.
- Geçmiş'teki silme düğmesi kalktı: yanlışlıkla basınca bütün geçmiş gidiyordu. Silmek artık Ayarlar > "Şarkı geçmişini sil"de, onay sorarak. "Şarkı geçmişi tut"u kapatmak geçmişi silmez, yalnız yeni kayıt almaz.
- Gizlilik politikası: ne nereye gidiyor, ne nerede duruyor, nasıl silinir. Hakkında > "Gizlilik politikası".
- Geçmiş'te yana kaydır: Tümü, Favoriler, kendi listelerin ve Bu istasyon arasında geçer; her liste kaldığı yerde durur.
- İstasyonun ve grubun menüsü artık ⋮ düğmesinin yanında açılır.
- İstasyon grubunun başlığına dokununca grup kapanır veya açılır; kapalı başlık istasyon sayısını ve çalıyorsa bunu yazar. ⋮ > "Grubu yukarı taşı / aşağı taşı".
- Ayarlar altı bölüme ayrıldı: Görünüm ve dil, Çalma ve veri, İstasyon listesi, Şarkılar ve geçmiş, Öneriler ve Akıllı Next, Hesap ve cihazlar.
- Mobil veri: Ayarlar > Çalma ve veri bu ay radyonun mobil veride kaç MB harcadığını gösterir; 250, 500 veya 1000 MB geçilince ayda bir kez haber verir (başta 500, kapatılabilir). Yayını kesmez.
- Ana ekrandaki cihazlar simgesi artık isteğe bağlı (Ayarlar > Hesap ve cihazlar, başta kapalı) ve yalnız Wi-Fi'da veya kabloluyken görünür. Başka cihazı olanda açık kalır.
- Güncelleme artık ne olduğunu söylüyor: indirme çubuğu, dosyanın doğrulanması, Android'in sorusu ve sebebiyle hata (bağlantı, dosya, yer, başka kaynak) tek pencerede; Vazgeç ve Yeniden dene düğmeleri var. Kurulumda uygulamanın kapanacağını önceden yazar, yeniden açınca yeni sürümü söyler. İlk kez 0.3.2'den sonraki güncellemede görünür.

## [0.3.1] - 2026-12-27
- "Sevdiğin tarzlar". Arama sayfasının Önerilen sekmesinde 24 tarzdan en çok altısı seçilir (caz, türkü, arabesk, metal…); seçilen her tarzdan en az bir istasyon önerilir (uygun istasyon varsa), Keşfet de onlara göre çalar; dinleme kaydını açmak gerekmez. Önce 6 tarz vardı ve yalnız ayarlardaydı.
- "Beğendim, ekle" ve "Beğenmedim, geç": listende olmayan bir istasyon çalarken kartın üstünde çıkar. İlki istasyonu listeye ekler ve benzerlerini öne çıkarır; ikincisi başka öneriye geçer, o istasyon bir daha önerilmez. Geri almak: Ayarlar > Keşif > Önerilmeyenler. Aramada ve listende bir şey silinmez.
- Kalbe basılı tut: çalan şarkıyı paylaşır (geçmişte de). Paylaşılan, kapağı (yoksa istasyonun logosu), şarkıyı, sanatçıyı ve istasyonu gösteren bir resim; altında adlar ve bağlantı yazar. İstasyon paylaşımı da aynı biçimde. Yalnız bağlantı için "Bağlantıyı kopyala".
- Ayarlar > İstasyon listesi: listeyi `stations.txt` olarak kaydeder veya bir liste dosyasını açar (sona ekle / değiştir). Windows ve web ile aynı dosya.
- "Yenilikler ve kullanım" sayfası: yeni sürümden sonra bir kez kendiliğinden açılır, sonra Ayarlar > Hakkında'da durur.
- Ayarlar > Hakkında > "Hata bildir veya öner": formu tarayıcıda açar; sürüm ve telefon modeli yazılı gelir. Göndermek sana kalır, uygulama kendisi bir şey göndermez.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki istasyonun adresi, türü ve logosu aranırken dışarı gönderilmez; yalnız adıyla sorulur.
- Kapak, tarz ve yıl artık Deezer'dan değil, MusicBrainz ve Cover Art Archive'dan gelir; başka şarkının kapağı gösterilmez. Kapak birkaç saniye sonra gelebilir, o ana kadar istasyonun logosu durur; aynı şarkı yeniden çalınca hemen gelir.
- Telefonun artık kendi sürümleri var; uygulama yalnız onları önerir. 0.3.0 ve öncesi bu sürümü kendisi göremez: `radiolet.apk` bir kez elle kurulur, istasyonlar ve favoriler kalır.
