# Radiolet
Windows tepsisi için küçücük bir internet radyosu. Tek küçük exe; kurulum ve ek çalışma ortamı gerekmez. Telefon ve TV için Android uygulaması ve bir web uygulaması da var.

English: [README.md](README.md)

| Alan | Değer |
|---|---|
| Durum | Yayında: Windows, Android (telefon, TV), web; her birinin sürümü ayrı |
| Modüller | software (Rust), android (Kotlin), research |
| Başlangıç | 2026-12-23 |

## Kurulum
1. [Son sürümden](https://github.com/kalkanozgur/radiolet/releases/latest) `radiolet.exe` dosyasını indir, yazabildiğin bir klasöre koy ve çalıştır. 64 bit Windows 10/11 gerekir; Windows 11'de denendi.
2. Dosya imzalı olmadığı için Windows uyarabilir. İstersen önce özetini sürüm sayfasındakiyle karşılaştır: `Get-FileHash radiolet.exe`.
3. Güncelleme: ⋮ > ⓘ (Hakkında) > Sürüm satırı.

Android TV: [kumandayla üç adım](https://kalkanozgur.github.io/radiolet/tv.html) ya da Downloader uygulamasında `kalkanozgur.github.io/radiolet/tv.apk` adresini aç.

Android telefon (Android 6 ve üstü): [radiolet.apk](https://kalkanozgur.github.io/radiolet/radiolet.apk) dosyasını indirip aç; Android o kaynaktan kuruluma izin vermeni ister. Yeni sürümü uygulama kendisi önerir (ayrıca Ayarlar > "i" > "Güncellemeyi denetle").

Telefonda çalan şarkı, çalma düğmelerinin üstünde durur: adına dokununca ayarlarda seçili serviste (başta Spotify) açılır, basılı tutunca adı veya bağlantısı kopyalanır; kalp favorilere ekler, basılı tutunca şarkıyı kapağıyla paylaşır. Ayarlarda koyu (AMOLED için siyah), açık veya sisteme uyan tema ve Türkçe, İngilizce veya cihazın dili seçilir.

Yüksek sesli istasyonlar çalarken ölçülür ve ötekilerin düzeyine kısılır (Ayarlar > Ses düzeyini dengele; istasyonun menüsünde ince ayar).

Pusula düğmesi zevkine uyan bir istasyon çalar; "Akıllı Next" açıksa (şimşek düğmesi, TV'de ↑ menüsü) Sonraki düğmesi, kulaklık ve kumanda da böyle önerilerde ilerler ([nasıl](docs/discovery.md)). Aramada Enter, tür veya sanatçıya göre de istasyon bulur.

Dev build: [`dev` ön sürümü](https://github.com/kalkanozgur/radiolet/releases/tag/dev) Windows'u veya Android'i değiştiren her merge'den sonra `main`den yeniden derlenir; uygulamalar onu güncelleme olarak önermez. Her PR'ın kendi derlemesi vardır: `ci` çalışmasının Artifacts bölümünde `radiolet-pr<no>-<geliştirici>` (APK'sı debug imzalıdır, önce yayındaki uygulamayı kaldır).

Kaldırmak için "Windows ile başlat" ayarını kapat, çık, exe'yi ve `%APPDATA%\radiolet` klasörünü ve Başlat menüsündeki "RadioLet Radyo" kısayolunu sil (medya kartı için her açılışta yazılır).

## Kullanım
- Tepsi simgesine sol tık: paneli açar (istasyonlar, şarkı, ses, arama ve ayarlar için ⋮).
- İstasyona ya da oynatıcıdaki veya geçmişteki şarkıya sağ tık: bağlantısını ya da sohbete yapıştırmak için kapaklı, adlı bir resmini bağlantısıyla kopyalar. Bağlantı, kuruluysa Android veya Windows uygulamasında (Windows'ta Chrome ve Edge'den, onlar da sorar), değilse web uygulamasında açılır ve sen onaylamadan bir şey çalmaz.
- Simgeye sağ tık: son istasyonu çalar veya durdurur. Kulaklıktaki veya klavyedeki oynat/duraklat tuşu da aynısını yapar.
- Önceki ve sonraki (panelde, kulaklıkta veya klavyede): listede bir üstteki veya alttaki istasyonu çalar.
- Simge (yayın kulesi): gri ve soluk dalgalı durdu, yeşil çalıyor, dalgaları dışa yayılan turuncu bağlanıyor, kırmızı ve çarpılı bağlantı yok.
- Arama [radio-browser.info](https://www.radio-browser.info) kullanır. Sonuçlar yazarken gelir; kutu boşken iki sekme vardır: sana göre öneriler ve ülkendeki en çok dinlenenler. Tıklayınca istasyon dinlenir, sağdaki artı listeye ekler (klavye: Enter dinler, `+` veya Insert ekler). Her satırda ülke kodu, tür ve bit hızı görünür; bunlar `%APPDATA%\radiolet\info.txt` dosyasında tutulur. Dinlediğin istasyonun satırında şarkı adı gönderip göndermediği de yazar (sağında ♪); aynı klasördeki `songs.txt` dosyasında tutulur.
- Öneriler, arama sayfasında "Önerileri aç"a basana kadar kapalıdır. Açınca istasyon başına günlük dinleme dakikası 90 gün boyunca yalnız bu bilgisayarda, `%APPDATA%\radiolet\listen.txt` dosyasında tutulur; "Sana göre" sekmesi en çok dinlediğin türlerdeki yerli ve yabancı istasyonları, Türkçe ve İngilizce olanlar önde, gösterir (yurt dışından yalnız bunlar). Haber ve konuşma kanalları (dinlemiyorsan), ondan çok etiketli ya da 48 kbps altındaki kanallar ve aynı yayının kopyaları elenir. Yedi önerinin dördü sana en uygun olanlar, biri yakın bir türden, biri başka ülkeden, biri sürprizdir; her gün başkaları gelir (gösterilenler `shown.txt`'te tutulur). 30 dakika dinleyene kadar listendeki istasyonlara bakar. Ayarlarda "Öneri için geçmiş tut" kapatılınca geçmiş silinir. İkinci bir anahtar, "Şarkıcıyı MusicBrainz'e sor" (varsayılan kapalı), dinlediğin şarkıların sanatçılarını da sayar ve en çok dinlediklerinin ne tür müzik yaptığını [MusicBrainz](https://musicbrainz.org)'e sorar.
- İstasyonlar `%APPDATA%\radiolet\stations.txt` dosyasında, her satırda bir `İsim | adres`. Kalem düğmesiyle düzenlenir, sıralanır, silinir. Arama sayfasındaki "Adresle ekle" elle istasyon ekler.
- İstasyonların ses düzeyi dengelenir: her biri çalarken bir kez ölçülür, yüksek olanlar kısılır (`%APPDATA%\radiolet\loudness.txt`). İstasyona sağ tık > "Ses ayarı…" ince ayardır. Ayarlardan kapatılınca her istasyon kendi ses düzeyini hatırlar. Kaydırıcının yanındaki hoparlör sesi kapatır.
- İstasyona sağ tık > "Gruba taşı…" listeyi gruplara ayırır; önceki ve sonraki çalan grupta kalır. `stations.txt`'te grup `# @group: Gece` gibi bir satırdır. Şarkıya sağ tık > "Listeye ekle…" onu kendi listelerinden birine koyar (en çok 12; `%APPDATA%\radiolet\lists.txt`); listeler arasında geçmek için Favoriler sekmesine bir daha tıkla.
- İstersen "Sana göre" sekmesinde (veya ayarlarda) 24 tarzdan en çok altısını seç: öneriler onlardan gelir, dinleme kaydı gerekmez. Listende olmayan bir istasyon çalarken "Beğendim, ekle" onu listeye alır, "Beğenmedim, geç" başka öneriye geçer ve onu bir daha önermez (`%APPDATA%\radiolet\unwanted.txt`; ayarlardan geri alınır).
- Pusula düğmesi zevkine uyan bir istasyon çalar. "Akıllı Next" açıksa (şimşek düğmesi) Sonraki düğmesi, kulaklık ve buna ayarlanmış tepsi tıklaması da böyle önerilerde ilerler ([nasıl](docs/discovery.md)). Aramada Enter, tür veya sanatçıya göre de istasyon bulur.
- Çalan şarkı, kapağıyla birlikte çalma düğmelerinin üstünde durur: tıklayınca ayarlardaki serviste ("Şarkı arama servisi"; kapatılabilir) aranır, kalp favorilere ekler. Spotify, Apple Music veya Qobuz seçiliyse önce Deezer'ın açık kataloğuna şarkıyı sorar, yoksa YouTube'u açar.
- ⋮ düğmesi ayarları açar; üstte hakkında (ⓘ) ve çıkış bulunur. Ayarlar: Windows ile başlat, açılınca çal, simge tıklamaları, şarkı bildirimi, tampon, şarkı arama düğmesi, 
 Anahtarlar tıklayınca açılıp kapanır, diğer satırlar seçenek listesi açar. Ayarlar `%APPDATA%\radiolet\settings.txt` dosyasında durur.
- Çalan, istasyon listesinin üstünde durur: şarkı, sanatçı ve istasyon. Satıra sığmayan ad bir kez sonuna kadar kayar (fare üstüne gelince yeniden); Windows animasyonları kapalıysa yerine ipucu gösterir. Windows'un medya kartında da aynı şarkı görünür.
- Yeni şarkı Windows bildirimiyle duyurulur: fare üstündeyken kapanmaz, "Şarkıyı ara" düğmesi vardır, tıklayınca panel açılır. "Rahatsız etmeyin" açıkken görünmez.
- Bildirimde şarkının kapağı ve iki düğme bulunur: ara ve favorilere ekle; geçmişte her satırda aynı artı (Ctrl+Enter) ve bir Favoriler sekmesi vardır, `%APPDATA%\radiolet\favorites.txt` dosyasında saklanır ve önerilerde sayılır; geçmişe tarz ve yıl eklenir; çalan istasyonun logosu biliniyorsa üstteki kartta görünür.
- Windows 11'de simge ilk çalıştırmada saatin yanına konur; gizli listeye alırsan orada kalır.
- Sonraki düğmesinin yanındaki saat düğmesi geçmişi açar: istasyon ve şarkı, son 200 kayıt, yalnız bu bilgisayarda `%APPDATA%\radiolet\history.txt` dosyasında. Bir şarkı bir kez, en son duyulduğu yerde durur. Şarkıya tıklayınca aranır; geçmiş ayarlardan, onay sorularak silinir; "Şarkı geçmişi tut"u kapatmak yalnız yeni kaydı durdurur. Üçüncü sekme olan Bu istasyon, istasyonun kendi son çaldıklarını listeler (Radyo Eksen, SomaFM ve Metro FM, Joy gibi StreamTheWorld istasyonları); diğerlerinde burada duyduklarını.

## Web uygulaması
`web/` aynı radyonun kurulabilir sayfa hâli; sunucusu ve paketi yok: istasyon listesi kodu Windows uygulamasınınki, WebAssembly'ye derlenir. Adresi: **<https://kalkanozgur.github.io/radiolet/>**. Kendi kopyan için: `sh web/build.sh` (`rustup target add wasm32-unknown-unknown` gerekir) ve `python -m http.server --directory web/app`.

Diğer uygulamalar gibi zevkine uyan istasyonu keşfeder ([nasıl](docs/discovery.md)), Enter'a basınca sanatçı veya türe göre istasyon bulur. Favorileri kendi Client ID'nle özel bir Spotify listesine aktarır ([kurulum](docs/spotify.md)); Windows ve telefon uygulamasında favorilerdeki Spotify düğmesi, oradaki favorilerle bu sayfayı açar. Web uygulaması şunlara bağlanır: çaldığın istasyon, radio-browser.info, istasyon logoları, MusicBrainz ve Cover Art Archive (şarkı bilgisi ve kapağı) ve iTunes (sanatçı türü, yalnız Enter'dan sonra; aynı soru MusicBrainz'e de gider); hepsi "Kapak, şarkı ve sanatçı bilgisi" ile kapanır; Spotify'a yalnız sen bağlayınca.
- Ekranlar Android uygulamasınınkidir: liste, önerili arama, geçmiş ve favoriler, uyku zamanlayıcısı. `?tv=1` televizyon düzenini açar; ok tuşlarıyla gezilir.
- Aramada tıklama dinler, artı ekler (Windows gibi). Öneriler orada açılana kadar kapalıdır; dinleme süresi tarayıcıda kalır.
- Aynı `stations.txt` içe ve dışa aktarılır; ikisi kendiliğinden eşitlenmez.
- Şarkı adı yalnız sunucusu sayfanın okumasına izin veren yayınlarda görünür (StreamTheWorld istasyonları ve bazı diğerleri).
- Ses dengesi yalnız sayfanın okumasına izin veren yayınlarda çalışır; iPhone'da yok.
- Tepsi, Windows ile başlatma ve tampon ayarı yok. Arayüz tarayıcıya veya ayar menüsüne göre Türkçe ya da İngilizce. İstasyona, radio-browser.info'ya, Triton'a (StreamTheWorld şarkı adları), SomaFM'e (son şarkıları, istenince) ve açıksa MusicBrainz ile Cover Art Archive'a (kapak, tarz ve yıl) bağlanır.

## iPhone uygulaması
`ios/` Android telefon uygulamasında olanları içerir; tema ve dil ayarı yok, sistemi izler: arama, öneriler ve Keşfet, kapaklı geçmiş ve favoriler, paylaşma, liste dosyası, uyku zamanlayıcısı, arka planda çalma ve kilit ekranı düğmeleri. iOS 16 ister. CI onu simülatörde baştan sona dener ve imzasız IPA üretir (`ios` iş akışı artifact'ı), Sideloadly ile kurulur; gerçek iPhone'da henüz denenmedi, sürümlere eklenmiyor.

## Ağ bağlantıları
Hepsi, sade dille: [gizlilik politikası](https://kalkanozgur.github.io/radiolet/privacy) ([kaynağı](web/app/privacy.html)).

Yalnız şunlara bağlanır: çaldığın istasyon, radio-browser.info (arama sayfası açıkken veya istasyon keşfederken: yazdığın metin, ülken, önerilerin seçildiği türler ve türü bilinmeyen istasyonların adresi), istasyon logoları (listendeki her istasyon için radio-browser.info'ya bir kez adresiyle, bulunamazsa adıyla sorulur, resim onun verdiği adresten alınır), MusicBrainz ve Cover Art Archive (her şarkı değişiminde kapak, tarz ve yıl için şarkı adı; "Kapak, şarkı, sanatçı bilgisi" ile kapanır; sanatçı adları yalnız kendi anahtarı açıkken), Deezer (şarkıya tıklayınca, dükkânlarda var mı diye şarkı adı), iTunes ve MusicBrainz (Enter ile aradığın metin; "Kapak, şarkı, sanatçı bilgisi" kapalıysa gitmez), GitHub (günde bir sürüm denetimi; "Yeni sürümü haber ver" ile kapanır).

Ayarlardan Google ile giriş yaparsan (isteğe bağlı; iPhone uygulamasında yok) favorilerin ve şarkı listelerin, ayrıca izin verirsen dinleme geçmişin kendi Google Drive'ındaki RadioLet klasörüne yazılır ve öteki cihazların oradan okur. Uygulama yalnız kendi oluşturduğu dosyaları görür; RadioLet'in kendi sunucusu yoktur. Giriş yapmazsan Google'a bu iş için bir şey gönderilmez. Windows ve Android'de bu cihazlar, açarsan, ev ağında birbirini de yönetir: çal, durdur, ses ve istasyon. Komutlar doğrudan aralarında gider, imzalıdır ama şifreli değildir ve sunucudan geçmez; cihazın adı ve açık anahtarı da Drive'ındaki dosyada durur.

Windows ve Android uygulamaları istasyonun son şarkılarını Triton, SomaFM veya radioeksen.com'a yalnız geçmişin o sekmesi açılınca sorar.

Android uygulaması çaldığın istasyona, radio-browser.info'ya (arama, popüler ve önerilen istasyonlar, logolar), MusicBrainz ve Cover Art Archive'a (kapak, tarz ve yıl için her şarkı değişiminde şarkı adı, ayarlardan kapanır; öneriler için sanatçı adları, yalnız "Sanatçı türleri" açıkken), Deezer'a (şarkıya dokununca, dükkânlarda var mı diye şarkı adı), iTunes ve MusicBrainz'e (Enter ile aradığın metin; "Kapak, şarkı ve sanatçı bilgisi" kapalıysa gitmez), logo adreslerine ve GitHub'a (sürüm denetimi; "Yeni sürümü haber ver" ile kapanır) bağlanır. Öneriler aramada açılana kadar kapalıdır. Geçmiş, favoriler ve dinleme süresi, Google ile giriş yapmadıkça cihazda kalır. iPhone uygulaması da GitHub dışında aynı yerlere bağlanır.

## Klasör yapısı
```
radiolet/
├─ software/     Windows app (Rust): src, tests
├─ web/          web uygulaması: sayfa (app), WebAssembly liste kodu (core)
├─ android/      Android phone and TV app (Kotlin, Media3)
├─ research/     notes, experiments, measurements
└─ docs/         requirements, rules, devlog, decisions
```

## Hızlı başlangıç
Windows'ta Rust (MSVC araçları) gerekir. `software/` içinde çalıştır:
- Derle: `cargo build --release`
- Test: `cargo test` (ağ testleri için `-- --include-ignored` ekle)
- Uçtan uca test: Windows için `software/tests/e2e.ps1`, web için `node web/e2e.mjs` (yalnız Chrome ister); kullanımları dosyaların başında

Android için JDK 21 ve Android SDK (platform 37) gerekir; `android/local.properties` içine `sdk.dir` yaz. `android/` içinde çalıştır:
- Derle ve bağlı cihaza kur: `./gradlew installDebug`
- Test: `./gradlew testDebugUnitTest lintDebug`

## Yapay zeka ajanı devri
Son durum ve sıradaki adımlar `HANDOFF.md`'de, kurallar `AGENTS.md`'de.

## Lisans
[MIT](LICENSE)
