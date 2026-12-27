# ADR-0012 — Paylaşılan bağlantı önce uygulamayı açar

- **Durum** Kabul (kullanıcı isteği, 2026-12-27). ADR-0006'nın "ayrı bir `radiolet://` protokolü kullanılmaz" ve ADR-0007'nin "Windows yalnız bağlantı kopyalar" maddelerinin yerine geçer. Paylaşılan adres değişmez: hâlâ tek HTTPS bağlantısı.
- **İstek** Bağlantı telefonda uygulamayı, bilgisayarda `radiolet.exe`'yi açsın; ikisi de yoksa web'de kalsın.
- **Android** Değişmedi: sistem bağlantıyı doğrudan uygulamaya verir (ADR-0007). Bağlantıyı kendinde tutan tarayıcılar için web sayfasında "Uygulamada aç" düğmesi (`intent://`); uygulama yoksa aynı sayfaya `web=1` ile döner.
- **Windows** HTTPS adresini uygulamaya vermek paketli kurulum ister. Onun yerine uygulama her açılışta kendini `radiolet:` için kaydeder (`HKCU\Software\Classes\radiolet`, yönetici izni istemez). Web sayfası açılınca bağlantıyı bir kez `radiolet:#song=…` olarak uygulamaya uzatır; tarayıcı kullanıcıya sorar. Uygulama yoksa hiçbir şey olmaz, sayfa durur.
- **Güvenlik** `radiolet:` adresini her site çağırabilir. Yalnız `song` ve `station` okunur, denetim webdekiyle aynıdır, evet denmeden bir şey çalmaz, aranmaz, eklenmez.
- **Sınırları** Yalnız Chrome, Edge ve benzerlerinde (Chromium); Firefox ve Safari uygulama yokken hata gösterebildiği için web'de kalır. Uygulama ayrı bir pencerede sorar, web sayfası da açık kalır. Exe silinirse kayıt kalır. iPhone'da web açılır (ADR-0004).
- **Elenen** Uygulamanın kurulu olup olmadığını önceden sormak: tarayıcılar bunu siteye söylemez.
