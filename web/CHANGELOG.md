# Changelog — Web
Adres: https://kalkanozgur.github.io/radiolet/. `main`e giren kendiliğinden yayımlanır, etiketi yoktur (ADR-0008). 0.3.0 ve öncesi: kökteki `CHANGELOG.md`.

## [0.3.2] - {{yayın tarihi}}
- Telefon ve masaüstünde arama, çalan şarkı kartı, ayarlar ve hesap menüsü Android telefon düzenine geçti. Dokunmatik ekranda ses çubuğu gizlenir.
- Öneriler çeşitlendi: her yedi öneride sana göre dört istasyon, sevdiğine yakın bir türden, başka bir ülkeden ve günün sürprizi olarak birer istasyon. Nedeni satırda yazar. Aynı yayın grubundan iki istasyon gelmez, liste her gün değişir.
- Keşfet artık 7 yerine 21 istasyonu dolaşır.
- Geçmiş > **Bu istasyon**: çalan istasyonun son çaldığı şarkılar, saatiyle; SomaFM (15–20), Metro FM, Joy, Süper FM ve StreamTheWorld'deki diğer istasyonlar (30). Radyo Eksen web uygulamasına izin vermez, sayfasına bağlantı çıkar. Listesi olmayan istasyonda burada duyduğun şarkılar görünür. Liste yalnız sekme açılınca istenir.
- Düzeltme: adresi `…128AAC` ile biten StreamTheWorld istasyonlarında şarkı adı gelmiyordu.
- Akıllı Next ana ekrandaki şimşek düğmesiyle açılıp kapanır; açıkken düğme renklidir. Açınca dinleme kaydı da açılır.
- Ayarlar > Öneriler ve Akıllı Next bölümünde "Dinlediğin sanatçıların türü" açılınca öneriler geçmişindeki sanatçılara da bakar.
- Tarayıcısı İngilizce olan, Türkiye'deki kişiye artık Türkiye'nin istasyonları da önerilir.
- İstasyonların ses düzeyi dengelendi: her istasyon çalarken bir kez ölçülür (10. saniyede ilk, 45. saniyede kesin değer) ve yüksek olanlar −18 LUFS'a kısılır; sessizler yükseltilmez, müzik sıkıştırılmaz. Yalnız sayfanın okumasına izin veren yayınlarda ölçülür, bunun için 45 sn'lik ikinci bir bağlantı açılır. iPhone'da yok: tarayıcı sesi değiştirtmez. Ayarlar > Ses düzeyini dengele; başta açık.
- İstasyon menüsü > "Ses ayarı…": o istasyon için beş kademe ince ayar.
- İstasyon menüsü > "Gruba taşı…": istasyonlar gruplara ayrılır ("Gece", "Haber"). Önceki ve sonraki, çalan istasyonun grubunda döner. Liste sonundaki “Yeni grup” ile veya grup menüsünden birden çok istasyon taşınabilir. Grup menüsünden adı değişir veya grup silinir; silinince istasyonlar ana listeye döner.
- Şarkının menüsünde "Listeye ekle…": Favoriler'in yanında en çok 12 şarkı listesi. Bir şarkı birden çok listede olabilir; kalp bugünkü gibi Favoriler içindir. Geçmiş > Listeler bölümünde şarkılar topluca eklenebilir. Şarkının menüsünden açılan panelde her seçim hemen kaydedilir. TV’de listeler için Favoriler’e ikinci kez basılır.
- Google ile eşitleme, isteğe bağlı: favoriler ve şarkı listeleri bütün cihazlarında aynı olur, istersen dinleme geçmişi de. Kayıtlar kendi Drive'ındaki görünür RadioLet klasöründe durur; uygulama öteki dosyalarını göremez. İlk girişte cihazdaki şarkılar silinmez, birleştirilir. Çıkarken dosyalar Drive'ın çöp kutusuna atılabilir. Ayarlar > Hesap ve eşitleme. Giriş bir saat sürer, sonra eşitlemek için yeniden istenir.
- Geçmiş'teki silme düğmesi kalktı: yanlışlıkla basınca bütün geçmiş gidiyordu. Silmek artık Ayarlar > "Şarkı geçmişini sil"de, onay sorarak. "Şarkı geçmişi tut"u kapatmak geçmişi silmez, yalnız yeni kayıt almaz.
- Gizlilik politikası: ne nereye gidiyor, ne nerede duruyor, nasıl silinir. Hakkında > "Gizlilik politikası" ve https://kalkanozgur.github.io/radiolet/privacy.
- Geçmiş'te yana kaydır: Tümü, Favoriler, kendi listelerin ve Bu istasyon arasında geçer; her liste kaldığı yerde durur.
- İstasyon grubunun başlığına dokununca grup kapanır veya açılır; kapalı başlık istasyon sayısını ve çalıyorsa bunu yazar. ⋮ > "Grubu yukarı taşı / aşağı taşı".
- Ayarlar bölümlere ayrıldı: Görünüm ve dil, Çalma, İstasyon listesi, Şarkılar ve geçmiş, Öneriler ve Akıllı Next, Hesap ve eşitleme.

## [0.3.1] - 2026-12-28
- "Sevdiğin tarzlar": aramada Önerilen sekmesinde veya Ayarlar > Keşif'te 24 tarzdan en çok altısı seçilir; öneriler onlardan gelir, dinleme kaydı gerekmez.
- "Beğendim, ekle" ve "Beğenmedim, geç": listede olmayan bir istasyon çalarken çıkar. Beğenilmeyen bir daha önerilmez; Ayarlar > Keşif > Önerilmeyenler geri alır.
- Paylaş penceresinde kapaklı bir resim: kapak (yoksa istasyonun logosu), şarkı, sanatçı, istasyon. Adlar ve bağlantıyla birlikte gönderilir veya kopyalanır.
- Paylaşılan bağlantı önce uygulamayı açar: Windows'ta Chrome ve Edge RadioLet'i sorar (Windows'un 0.3.1'i gerekir), Android'de bağlantıyı tarayıcı tuttuysa "Uygulamada aç" çıkar. Uygulama yoksa web'de kalır; onaylamadan bir şey çalmaz.
- Kapak, tarz ve yıl artık MusicBrainz ve Cover Art Archive'dan gelir (iTunes ve Deezer yerine); servis yoğunken birkaç saniye sonra gelebilir.
- Düzeltme: RadioLet'i ilk kez paylaşılan bir bağlantıyla açan kişi, bağlantının sorusu yerine tanıtım sayfasını görüyordu.
- "Yenilikler ve kullanım" sayfası: ilk açılışta ve metni yenilenince bir kez kendiliğinden açılır, sonra Hakkında'da durur.
- Hakkında: "RadioLet'i paylaş" uygulamanın adresini verir; "Hata bildir veya öner" formu açar, göndermek sana kalır.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki istasyonun adresi, türü ve logosu aranırken dışarı gönderilmez; yalnız adıyla sorulur.
