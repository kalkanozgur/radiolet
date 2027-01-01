# ADR-0018 — Cihaz yönetiminin anahtarları ve mesajları

- **Durum** Kabul (konsey + orkestratör, 2027-01-01). ADR-0016'nın açık bıraktığı komut biçimi ve anahtar dağıtımı.
- **Anahtar** Ortak gizli anahtar yok. Her cihaz kendi ECDSA P-256 çiftini üretir; gizlisi cihazdan çıkmaz (Windows DPAPI, Android Keystore). **Açık** anahtar, cihazın adıyla birlikte kendi eşitleme dosyasının başlığında durur: `radiolet-sync  1  <kimlik>  <platform>  <ad>  <anahtar>` (sekmeyle; anahtar X‖Y, 128 onaltılık harf). Drive'a yazabilen hesabın sahibidir; paylaşılan dosyanın anahtarına güvenilmez.
- **Yenileme ve çıkarma** Anahtar değişince başlık değişir, ötekiler sonraki eşitlemede alır. Çıkışta cihaz açık anahtarını dosyasından siler (ağ varsa) ve gizlisini her durumda atar. Dosyası silinen veya anahtarı kalkan cihaza ötekiler sonraki eşitlemede (15 dk) güvenmez. Google erişimi reddedilen cihaz yönetmez ve yönetilmez: kime güvenileceğini artık öğrenemez.
- **Bulma** mDNS, `_radiolet._tcp`, her açılışta rastgele ad, boş port; kimlik yayımlanmaz. Yalnız IPv4.
- **Mesajlar** HTTP `POST /`, gövde düz metin, en çok 64 KB, 3 saniye:
  1. `radiolet-hello  1  <gönderen>` → `radiolet-hello  1  <alıcı>  <sayı>`. Tanınmayan gönderene 403. İmzasızdır; sayı 30 saniye ve bir kez geçer, yalnız o gönderen içindir, en çok 16'sı bekler.
  2. `radiolet-control  1  <gönderen>  <alıcı>  <sayı>  <kendi sayısı>  <komut>  <değer>`, yeni satırda imza (SHA-256, r‖s, onaltılık). Sayı ancak imza tutunca harcanır. Gönderen, yanıtlayan kimliğin seçilen cihaz olduğunu **imzalamadan önce** denetler.
  3. Yanıt: `radiolet-answer  1  <alıcı>  <gönderen>  <kendi sayısı>`, ardından durum satırları, son satırda öncekilerin tamamının imzası.
- **Komut** `status`, `play`, `stop`, `volume 0–100`, `station <özet>`. Özet, adresin SHA-256'sının ilk 16 harfi; alıcı onu **kendi** listesinde arar, dışarıdan adres çaldırılamaz.
- **Durum satırları** `playing  0|1` · `volume  0–100` (ses ayarı olmayan TV'de yok) · `on  <özet>  <istasyon>  <şarkı>` · her istasyon için `item  <özet>  <ad>`.
- **Roller** Yönetilen: Windows, telefon, TV (Android'de yalnız radyo servisi açıkken). Yöneten: Windows, telefon. "Ağdan yönetilebilsin" ayarı başta kapalı; kapalıyken ve girişsizken port açılmaz.
- **Kabul edilen sınırlar** İçerik şifresiz: aynı ağdaki biri istasyon ve şarkı adını görebilir, komut veremez. Yalnız yerel adreslerden gelen bağlantı okunur.
- **Konsey** Codex, Gemini Helium ve Hydrogen, DeepSeek, Nemotron. İmzada iki kimlik ve iki sayı (dördü), `/hello` imzasız (Hydrogen: yoksa ucuz yorma saldırısı), anahtar ayrı dosya yerine başlıkta (Hydrogen), paylaşılan dosyaya güvenmeme (Codex), sonraki/önceki ilk sürümde yok (dördü).
- **Elenen** İmza yerine açık anahtarın özetini göndermek (Nemotron): özet gizli değil, taklit edilir. Ortak HMAC anahtarı: gizlinin dağıtımı gerekir. Saat damgası: iki cihazın saatinin tutması gerekir. Web: tarayıcı cihaz bulamaz, port açamaz.
