# ADR-0007 — Paylaşım bağlantısının adresi ve cihazlar

- **Durum** Kabul, 2026-12-27. ADR-0006'nın cihaz aşaması; biçim ve gizlilik oradaki gibi.
- **Adres** `https://kalkanozgur.github.io/radiolet/` (GitHub Pages; kullanıcı seçti). Android ve Windows bağlantıyı her zaman bu adresle kurar. Adres değişirse eski bağlantılar ve kurulu sürümler için yönlendirme gerekir.
- **Android** Telefon paylaşır ve açar, TV yalnız açar. Uygulama yalnız tam `/radiolet/` yolunu üstlenir; Spotify dönüş sayfası tarayıcıda kalır. İlişkilendirme dosyası `kalkanozgur.github.io` deposunda, `/.well-known/assetlinks.json`; yayın imzasının parmak izini taşır, imza değişirse o da değişir.
- **`web=1`** Android süzgeci sorgu bölümünü ayıramaz (`minSdk 23`); uygulama bu bağlantıyı alınca tarayıcıya geri verir.
- **Windows** Yalnız bağlantı kopyalar. HTTPS adresini uygulamada açmak paketli kurulum ister, ADR-0006 `radiolet://` kullanmaz; bağlantı tarayıcıda web uygulamasını açar.
- **iOS** Yapılmadı: Universal Links ücretli Apple hesabı ister (ADR-0004: ücretsiz hesap).
