# Changelog — Windows (0.3.0 ve öncesi: bütün platformlar)
Format: Keep a Changelog. Sürümleme: docs/rules/common.md > Git ve sürüm.

## [0.3.2] - {{yayın tarihi}}
- Harfleri ayrık işaretlerle gelen şarkı ("s" + çengel gibi) geçmişte ikinci kez görünmüyor.
- Öneriler çeşitlendi: her yedi öneride sana göre dört istasyon, sevdiğine yakın bir türden, başka bir ülkeden ve günün sürprizi olarak birer istasyon. Nedeni satırda yazar. Aynı yayın grubundan iki istasyon gelmez, liste her gün değişir.
- Keşfet artık 7 yerine 21 istasyonu dolaşır.
- Geçmiş > **Bu istasyon**: çalan istasyonun son çaldığı şarkılar, saatiyle; Radyo Eksen (10), SomaFM (15–20), Metro FM, Joy, Süper FM ve StreamTheWorld'deki diğer istasyonlar (30). Listesi olmayan istasyonda burada duyduğun şarkılar görünür. Liste yalnız sekme açılınca istenir.
- Akıllı Next panelin üstündeki şimşek düğmesiyle açılıp kapanır; açıkken düğme renklidir. Açınca dinleme kaydı da açılır.
- İstasyonların ses düzeyi dengelendi: her istasyon çalarken bir kez ölçülür (10. saniyede ilk, 45. saniyede kesin değer) ve yüksek olanlar −18 LUFS'a kısılır; sessizler yükseltilmez, müzik sıkıştırılmaz. Ayarlar > Ses düzeyini dengele; başta açık. Açıkken tek ses ayarı bütün istasyonlara geçer, istasyon başına eski ayarlar silinmez, kapatınca geri gelir.
- İstasyona sağ tık > "Ses ayarı…": o istasyon için beş kademe ince ayar.
- İstasyona sağ tık > "Gruba taşı…": istasyonlar gruplara ayrılır ("Gece", "Haber"). Önceki ve sonraki, çalan istasyonun grubunda döner. Grubun başlığından adı değişir veya grup silinir; silinince istasyonlar ana listeye döner. Gruplar `stations.txt`'te `# @group: Gece` satırıdır, elle de yazılabilir.
- Şarkıya sağ tık > "Listeye ekle…": Favoriler'in yanında en çok 12 şarkı listesi. Bir şarkı birden çok listede olabilir; kalp bugünkü gibi Favoriler içindir. Geçmiş'te Favoriler sekmesine bir daha basınca listeler açılır: seç, yeni aç, adını değiştir, sil.
- Google ile eşitleme, isteğe bağlı: favoriler ve şarkı listeleri bütün cihazlarında aynı olur, istersen dinleme geçmişi de. Kayıtlar kendi Drive'ındaki görünür RadioLet klasöründe durur; uygulama öteki dosyalarını göremez. İlk girişte cihazdaki şarkılar silinmez, birleştirilir. Çıkarken dosyalar Drive'ın çöp kutusuna atılabilir. Ayarlar > "Google ile eşitle"; giriş tarayıcıda yapılır.
- Aynı ağdaki cihazlarını yönet: girişten sonra dişlinin yanındaki cihazlar simgesi (ya da Ayarlar > "Ağdaki cihazlarım") telefonundaki, TV'ndeki veya başka bilgisayarındaki RadioLet'i bulur; bir cihaz seçilince çalan istasyon ve şarkı, çal/durdur, ses çubuğu ve istasyonları tek sayfada görünür, sayfa açıkken kendini yeniler. "Bu bilgisayar ağdan yönetilebilsin" açılınca öbürleri de burayı yönetir; Windows ilk açılışta güvenlik duvarı izni sorabilir. Komutlar imzalıdır, yalnız aynı hesabın cihazından kabul edilir ve internetten geçmez. Baştan kapalıdır.
- Geçmiş'teki silme düğmesi kalktı: yanlışlıkla basınca bütün geçmiş gidiyordu. Silmek artık Ayarlar > "Şarkı geçmişini sil"de, onay sorarak. "Şarkı geçmişi tut"u kapatmak geçmişi silmez, yalnız yeni kayıt almaz.
- Gizlilik politikası: ne nereye gidiyor, ne nerede duruyor, nasıl silinir. Hakkında > "Gizlilik politikası".
- Düzeltme: görüntülü bir yayından (bazı televizyon kanalları) çıkınca uygulama yaklaşık 20 MB fazla bellek tutuyordu.

## [0.3.1] - 2026-12-28
- Her platformun artık kendi notları var; bu dosya Windows'undur. Android: `android/CHANGELOG-phone.md`, `android/CHANGELOG-tv.md`. Web: `web/CHANGELOG.md`.
- "Yenilikler ve kullanım" sayfası. Metni yenilenince paneli ilk açışında bir kez panelin yerine gelir, sonra Hakkında'da durur. Türkçe ve İngilizce.
- "Sevdiğin tarzlar": aramada "Sana göre" sekmesinde veya Ayarlar > Keşif'te 24 tarzdan en çok altısı seçilir; öneriler onlardan gelir, dinleme kaydı gerekmez.
- "Beğendim, ekle" ve "Beğenmedim, geç": listede olmayan bir istasyon çalarken panelde çıkar. Beğenilmeyen bir daha önerilmez; Ayarlar > Keşif > Önerilmeyenler geri alır.
- Paylaşılan bağlantıyı RadioLet açar: Chrome ve Edge sorar (bu sürüm bir kez açılmış olmalı), RadioLet de çalmadan veya aramadan önce sorar.
- Şarkıya veya istasyona sağ tık > "Kapaklı resmiyle kopyala": kapak, adlar ve bağlantı, sohbete yapıştırmak için.
- Şarkının kapağı, tarzı ve yılı artık MusicBrainz ve Cover Art Archive'dan gelir (iTunes ve Deezer yerine). Servis yoğunken kapak birkaç saniye geç gelebilir; bildirim en çok 4 saniye bekler.
- Düzeltme: çalan şarkı bulunamayınca başka bir şarkının kapağı ve yılı gösteriliyordu. Artık yalnız sanatçısı ve adı tutan şarkınınki alınır.
- Düzeltme: menülerde "&" görünmüyordu ("R&B" → "RB").
- Düzeltme: bellek her yeni kapakta yaklaşık yarım MB artıyordu.
- Paneldeki hoparlör simgesi artık düğme; tıklayınca ses kapanır, tekrar tıklayınca açılır.
- Hakkında'da "Hata bildir veya öner": geri bildirim formunu tarayıcıda açar; platform ve sürüm yazılı gelir. Göndermek kişiye kalır, uygulama kendisi bir şey göndermez.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki bir istasyonun adresi, türü ve logosu aranırken radio-browser.info'ya gönderilmez; yalnız adıyla sorulur.

## [0.3.0] - 2026-12-27
- Windows ve Android (TV dahil): pusula düğmesi zevkine uyan bir istasyon çalar. Ayarlar > Keşif: "Akıllı Next" açılınca Sonraki kulaklıkta, bildirimde, kumandada ve tepside de önerilerde ilerler; öneri önceliği (Akıllı, Sanatçı, Tarz, Tercihlerim), müzik tarzları, favori desteği, tekrarı azaltma.
- Windows ve Android: aramada Enter, sanatçı veya türe uyan istasyonları da bulur. Yazılan metin iTunes ve MusicBrainz'e gider; "Kapak, şarkı ve sanatçı bilgisi" kapalıysa gitmez. Kataloglar en çok 4 saniye beklenir.
- Windows ve Android: öneriler şarkı geçmişinin ve favorilerin türlerine de bakar.
- Web: pusula düğmesi zevkine uyan bir istasyon çalar; "Akıllı Next" açılırsa Sonraki de önerilerde ilerler, öneri yoksa listeyle sürer. Dört öncelik: Akıllı, Sanatçı, Tarz, Tercihlerim. Öneri izni ister.
- Web: aramada Enter, sanatçı veya türe uyan istasyonları da bulur. Bunun için yazılan metin iTunes ve MusicBrainz'e gider; "Kapak, şarkı ve sanatçı bilgisi" ayarı kapalıysa gitmez.
- Sanatçı araması: iki katalogdaki yakın türler ("alternative", "alternative rock") artık çelişki sayılmaz.
- Favorilerden özel Spotify listesi (kendi Client ID'nle; TV'de yok). Eşleştirme web uygulamasında yapılır; Windows ve Android telefonda Geçmiş > Favoriler'deki Spotify düğmesi favori adlarıyla onu tarayıcıda açar.
- Şarkı ve istasyon paylaşım bağlantısı; açan kişi onaylamadan bir şey çalmaz. Web ve Android telefonda "Paylaş" (Android'de istasyonun menüsünde ve şarkıya basılı tutunca), Windows'ta sağ tık > "Paylaşım bağlantısını kopyala".
- Android (TV dahil): paylaşım bağlantısı uygulamada açılır; listedeki istasyonu çalmayı, olmayanı aramayı, şarkıyı seçili serviste aramayı önerir.
- Web: ayarlar açılır menü yerine Android ve Windows'taki gibi ayrı sayfada: başlıklı gruplar, anahtarlar, açıklamalar; Hakkında "i" ile. Arama ve Geçmiş de başlık satırı aldı; favori yokken Spotify düğmesi görünmez.
- Hakkında > "Bu sürümü paylaş": kurulu sürümün indirme sayfasının bağlantısı; Windows'ta panoya kopyalanır, TV'de yok.
- Android deneme sürümleri (`dev`) ne yaptığını cihazda kaydeder; Hakkında > Test kaydı ile paylaşılır. Yayınlanan sürümde kayıt yoktur.
- Android: çok müzik tarzı seçilince ayar satırının adı artık kaybolmuyor.
- Web uygulaması yayında: https://kalkanozgur.github.io/radiolet/
- Windows ve web: koyu tema yeniden gri; 0.2.2'deki tam siyah görünüm ayarlarda "AMOLED" teması. Android'de koyu tema siyah kalır.

## [0.2.2] - 2026-12-26
- Web: Android ile aynı yeni görünüm: siyah ve açık tema, kart altta ve şarkı kapağıyla (TV'de listenin üstünde), favoride kalp, yuvarlak düğmeler, yazılı arama kutusu, adresle ekleme arama sayfasında. Şarkıya dokunmak seçili serviste arar, basılı tutmak kopyalar; servis ayarlarda seçilir.
- Windows: Android ile aynı görünüm. Siyah ve açık tema, yeşil vurgu (Windows'un vurgu rengi artık kullanılmaz); çalan şarkı kartı altta, kapağıyla; yuvarlak düğmeler; yazılı arama kutusu; aramada "Adresle ekle".
- Windows: favori işareti artı yerine kalp (kart, geçmiş, bildirim). Şarkıya tıklamak seçili serviste arar; karttaki büyüteç ve ok kalktı, servis ayarlarda seçilir.
- Android: çalan şarkı kartı altta, düğmelerin üstünde; kapağı gösterir. Şarkıya dokunmak seçili serviste açar, basılı tutmak kopyalar; favori işareti artı yerine kalp (kart, geçmiş, bildirim). TV'de kart listenin üstünde kalır.
- Android: önceki, çal/durdur, sonraki ve geçmiş artık yuvarlak düğmeler; ana ekranda yazılı arama kutusu; adresle istasyon ekleme arama sayfasında.
- Android: tema (sistem, koyu, açık) ve dil (otomatik, Türkçe, İngilizce) seçimi; koyu tema tam siyah.
- Android: Hakkında, ayarlardaki "i" ile ayrı sayfada; "Sanatçı türleri (MusicBrainz)" anahtarı (başta kapalı), önerilerde sayılır.
- Android: geçmişte şarkıya basılı tutmak adını kopyalar.
- Geçmiş (Windows, Android, web): yeniden duyulan şarkının eski kopyası kalkar, tarz ve yıl bilgisi yeni satıra geçer.
- Windows: geçmiş satırındaki büyüteç kalktı; satıra tıklamak zaten şarkıyı arıyor.
- Web: arama Windows gibi: dokunma dinler, `+` ekler, arama açık kalır; yazarken arar, ülke süzgeci, sonuç sayısı ve önerinin nedeni, rozet ve çalan vurgusu. Denenen istasyon ana ekrandan eklenir.
- Web: şarkı adı gönderen istasyonlarda ♪; geçmişte ve favorilerde kapak; öneriler yeni kullanıcıda izinle açılır.
- Android: ayarlar ayrı sayfada; Hakkında bölümü ve "Yeni sürümü haber ver" anahtarı.
- Android: geçmişte ve favorilerde şarkı kapakları (küçük, yalnız listedekiler saklanır).
- Android: Spotify, Apple Music ve Qobuz'da olmayan şarkı YouTube'da aranır.
- Android: 15 sn veri göndermeyen yayına yeniden bağlanılır.
- Android: arama Windows gibi: ülke süzgeci, sonuç sayısı ve önerinin nedeni, ülke rozeti, çalan vurgusu, beklerken solan liste ve 15 sn'de vazgeçme, tek harfte bekleme.
- Android: şarkı adı gönderdiği dinlerken öğrenilen istasyonların sağında ♪.
- Android: öneriler yeni kurulumda izinle açılır (kullananlarda açık kalır); en çok 7, yurt içi ve dışı dengeli, 6 saat saklanır.
- Android: aramada `+` istasyonu ekler ve arama açık kalır (Windows gibi); eklenen satır ✓ olur. Denenen ama listede olmayan istasyon ana ekranda "Bu istasyonu listeye ekle" ile eklenir. Böyle bir istasyondan önceki/sonraki listenin başına gider.
- Android: aramadaki `+` istasyonu listeye ekler (ekranda satırı çoğaltıyor, kaydetmiyordu).
- Android: uygulama son uygulamalardan kaydırılınca radyo da kapanır (ana ekrana dönünce ve ekran kilitliyken çalmaya devam eder).
- Android: arama sonucuna dokununca listeye eklemeden dinlenir (ekleme: artı, TV’de OK’e uzun basma); yazarken arar; "Açılınca çal" ayarı; İngilizce arayüz (cihaz dili Türkçe değilse).
- İlk açılış listesi (tüm platformlar): pop/arabesk yerine rock — Radio Paradise Rock, ROCK FM, Rock Antenne Classic, SomaFM Left Coast 70s ve Underground 80s, Radyo Eksen, Türk Rock FM; haber için Radyo Sputnik ve CGTN Türk. "Önerilen" de buna göre başlar.
- Windows: aramada, daha önce dinlenen istasyonun satırında şarkı adı gönderdiği sağdaki ♪ ile belli olur (ana listede de; `songs.txt`).
- Windows: medya kartında "bilinmeyen uygulama" yerine RadioLet yazar; bildirimde uygulama simgesi durur. Bunun için uygulama her açılışta Başlat menüsüne "RadioLet Radyo" kısayolu yazar. Kısayol, medya kartı ve bildirim yeşil antenli simgeyi kullanır.
- Windows: istasyon değişince ilk şarkının bildirimi panel açıkken de çıkar.
- Windows: geçmiş ve favorilerde istasyon harfi yerine şarkı kapağı (bundan sonra çalınanlar için; `covers` klasörü).
- iOS: yayın kopunca ve görüşme bitince kendiliğinden yeniden bağlanır, 30 dk sonra vazgeçer; kulaklık çıkınca susar.
- Web arayüzü Android telefon ve TV ekranlarıyla aynı: ana ekran, arama (Önerilen/Popüler), geçmiş, istasyon menüsü, uyku zamanlayıcısı, ayarlar, kumanda düzeni (`?tv=1`).
- Web arayüzü: İngilizce (tarayıcı diline göre veya ayar menüsünden).
- Web uygulaması (`web/`): çalma, şarkı adı ve medya kartı, liste düzenleme, `stations.txt` içe/dışa aktarma, arama, geçmiş, favoriler, tema, kurulabilir sayfa. Henüz yayında değil.

## [0.2.1] - 2026-12-25

### Değişti
- Android: yeni uygulama simgesi ve TV afişi (dalgalı anten); bildirim simgesi de aynı


## [0.2.0] - 2026-12-25


### Eklendi
- Android: uygulama içinden güncelleme (GitHub sürümünden indirir, SHA-256 ile doğrular, Android kurulumu onaylatır)
- Android: açık geçmiş kendini yeniler; kartta istasyon logosu; şarkı araması varsayılan olarak Spotify uygulamasında açılır
- Yayın yalnız istasyon adını gönderince bu şarkı sayılmaz (Windows ve Android)
- Android: üstte şarkı kartı, ülke kodu rozetleri, altta önceki/çal/sonraki, dalgalı anten simgesi; şarkıyı serviste arama, geçmiş ve favoriler (bildirimde +), şarkı kapağı/tarz/yıl ve istasyon logosu, "Önerilen" ve "Popüler"
- Android uygulaması (telefon ve TV, henüz yayımlanmadı): istasyon listesi, arama, arka planda çalma, şarkı adı, yeniden bağlanma, uyku zamanlayıcısı, kumandayla kullanım
- Windows: önceki ve sonraki istasyon; panelde düğme, kulaklıkta ve klavyede tuş
- Windows: yayın kulesi simgesi (tepsi, panel ve exe); bağlantı kurulamayınca veya kopunca kırmızı
- Windows: isteğe bağlı "Sana göre" önerileri (dinleme süresi ve istasyon türü; geçmiş yalnız bilgisayarda, varsayılan kapalı)
- Windows: ayrı bir anahtarla dinlenen şarkıcıların türü de öneriye katılır (MusicBrainz; varsayılan kapalı)
- Windows: boş arama sayfasında "Sana göre" ve "Popüler" ayrı sekmeler; öneriler yabancı istasyonları da kapsar, Türkçe ve İngilizce önde
- Windows: öneride haber/konuşma, etiket yığını, düşük bit hızı, kopya ve anlaşılmayan dildeki yabancı kanal elemesi; son öneriler 6 saat boyunca anında gelir
- Windows: beklerken ince ilerleme çizgisi, iskelet satırlar; 15 saniyede yanıt yoksa bildirim
- Windows: panel başlığı tek satır (simge, RadioLet, arama, ⋮); çıkış ve hakkında ayarlar sayfasının üstünde; tepsi simgesi paneldekiyle aynı (iki yanda ikişer dalga)
- Windows: şarkı ve sürüm bildirimi Windows toast'u (fare üstündeyken kalır, ×, "Şarkıyı ara", tıklayınca panel)
- Windows 11: simge ilk çalıştırmada saatin yanında görünür (kullanıcı gizlediyse dokunulmaz)
- Windows: bildirimde şarkı kapağı (ara ve favorilere ekle düğmeleri, ekranda ~25 sn), geçmişte tarz ve yıl (Deezer; ayardan kapatılabilir)
- Windows: favori şarkılar (bildirimde ve geçmişte +, Favoriler sekmesi; önerilere katılır)
- Windows: şarkı kartında istasyon logosu
- Windows: farklı ölçekli bir ekran takılınca panel artık ekranın ortasında açılmaz
- Windows: ilk şarkı adı ses beklenmeden, bağlanırken görünür
- Windows: çalan şarkı kartı listenin üstünde (istasyon karosu, şarkı, sanatçı, istasyon); sığmayan ad bir kez kayar (animasyon kapalıysa ipucu)
- Windows: Windows'un medya kartında şarkı ve sanatçı; geçmiş satırlarında büyüteç
- Windows: dinleme geçmişi sayfası (istasyon ve şarkı; sonraki düğmesinin yanında), ayardan kapatılabilir
- Windows: tema (sistem, koyu, açık) ve dil (sistem, İngilizce, Türkçe) ayarı; açılır menüler temaya uyar
- Windows: şarkı servisi menüsünde Spotify, YouTube, YouTube Music, Apple Music önde
- Windows: bağlanırken dalgalar dışa yayılır; durdu simgesinde soluk dalgalar, bağlantı yokta çarpı
- Windows: yazarken arama; sonuca tıklayınca listeye eklemeden dinleme, artı ile ekleme; ülke kodu, tür ve bit hızı; kutu boşken ülkende en çok dinlenenler

### Değişti
- Windows: şarkı aramada sırayla servis deneme yerine büyütecin yanında servis menüsü; ayarda yalnız aç/kapa
- Windows: kalem düğmesi çalan istasyonun kartında
- Windows: yenilenen panel ve gruplu ayarlar sayfası (anahtarlar, seçenek listeleri); seçim yokken "Ekle ve çal", değişiklik yokken "Kaydet" pasif

### Düzeltildi
- Windows: kulaklıktaki ve klavyedeki oynat/duraklat tuşu radyoyu başlatıp durdurur

## [0.1.0] - 2026-12-23
İlk sürüm.

### Eklendi
- Windows tepsisinden radyo: çal/durdur, istasyon listesi, son istasyonu hatırlama
- Panel: istasyonlar, çalan şarkı, ses çubuğu; Windows teması ve vurgu rengi
- Bağlanırken yeşil-turuncu yanıp sönen simge, kopunca yeniden bağlanma
- Kesintisiz çalma için ayarlanabilir tampon (0,5–8 sn)
- radio-browser.info üzerinden istasyon arama; panelde ekleme, düzenleme, sıralama, silme
- Her istasyonun kendi ses düzeyi
- Çalan şarkı adı, değişince bildirim, müzik servislerinde arama (şarkı katalogda yoksa YouTube)
- Ayarlar: Windows ile başlat, açılınca çal, simge tıklamaları
- GitHub'dan güncelleme: özetle doğrulanan indirme, kullanıcı onayıyla
