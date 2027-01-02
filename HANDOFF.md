# HANDOFF — Radiolet
**Güncelleme:** 2027-01-02 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Her platformun sürümü ayrı (ADR-0008). **Telefon 0.3.1 yayında** (`phone-v0.3.1`). **Web 0.3.1** `main`den yayımlanır: https://kalkanozgur.github.io/radiolet/. **Windows 0.3.1 yayında** (`v0.3.1`, "latest"; yanında telefon 0.3.1'in APK'sı, ADR-0013). **TV** 0.3.0 yayında, TV'lerde imzalı deneme sürümü var (salon f10798a, mutfak b003d77; ikisi de MiTV-AYFR0). Üç platform aynı görünümde (`docs/parity.md`).

## Son yapılanlar
- **0.3.2** (`docs/plan-0.3.2.md`; dal `feat/0.3.2-plan`, GitHub'da yedekli, PR yok): ses ve TV denemeleri, Aşama 1 bitti (Android yorumları korur, `docs/data-format.md`, `testdata/`, ADR-0014…0017), Aşama 2 bitti (öneri çeşitliliği; `docs/discovery.md`, canlı denenmedi), Android'de tampon ayarı ve ana ekranda Akıllı Next düğmesi, Geçmiş'te "Bu istasyon" sekmesi (istasyonun son çaldıkları) eklendi (gerçek cihazda denenmedi, Windows e2e koşulmadı). Sırada Aşama 3; TV arayüzü 0.3.2'den sonra
- **0.3.2, Aşama 3 ve 4 bitti** (aynı dal): ses dengesi (`docs/decisions/ADR-0017-loudness.md`) ve istasyon grupları + şarkı listeleri (`docs/data-format.md` §1–2). Birim testleri ve web e2e geçti; Windows `e2e.ps1` 94/94 (19:30; çalarken 19,5 MB, CPU %1–2); gerçek telefon/TV'de denenmedi. Ses farkı iki saat sonra 5,4 LU, hedef ≤ 3 tutmadı.
- **0.3.2, Aşama 6 kodu yazıldı** (aynı dal): Google girişi ve eşitleme üç platformda (`web/app/{google,account,sync}.js`, `software/src/{account,sync}.rs`, `Account.kt`, `Sync.kt`; `docs/data-format.md` §3–4). Geçmiş'teki Sil düğmesi kalktı; silme ayarlarda, onaylı. Codex iki tur inceledi, 16 bulgu düzeltildi. Web birim 85, Windows birim 64, Android birim ve lint, web e2e geçti; TV öykünücüsünde kod penceresi açıldı. **Gerçek hesapla eşitleme ve Windows `e2e.ps1` koşulmadı.** exe 971 776 bayt (tamamı `opt-level="z"`), APK 1 358 180 → Aşama 7 sonrası 953 856 ve 1 374 864. **Aşama 7 kodu da yazıldı:** aynı ağdaki cihazları yönetme (ADR-0018; `remote.rs`, `Control.kt`, `testdata/control.txt`); birim testleri ve öykünücü ↔ Windows kodu denemesi iki yönde geçti, gerçek hesap ve cihazla denenmedi
- Paylaşım üç platformda (ADR-0007): Android "Paylaş" ve bağlantıyı uygulamada açma, Windows'ta sağ tıkla kopyalama. Kapaklı resim de üçünde (ADR-0010; `ShareCard.kt`, `card.js`, `card.rs`), sohbet uygulamasında denenmedi. Bağlantı önce uygulamayı açar (ADR-0012: Windows'ta `radiolet:`, `link.rs`); tarayıcıdan exe'ye geçiş gerçek kurulumla denenmedi. `assetlinks.json` `kalkanozgur.github.io` deposunda; gerçek telefonda ve TV'de denenmedi (0.3.0 ile denenebilir). Yeni tasarım fikri "Frekans bırak" uygulanmadı: `research/notes/2026-12-27_share-design.md`

## Açık sorun / blokaj
- **APK imza anahtarının yerel klasörü (`~\radiolet-signing`) yok** (2027-01-01); GitHub gizlileri duruyor. `android/make-signing-key.ps1` çalıştırılmamalı: yeni anahtar üretip gizliyi ezer. Kullanıcı yedek arayacak
- **0.3.2'nin girişi:** Google Cloud projesi `radiolet` 2027-01-02'den beri "In production" (herkes girebilir; test döneminde açılan oturumlar yine 7 günde bitebilir). Gizlilik politikası yazıldı (`web/app/privacy.html`; 2027-01-02'den beri yayında, iOS'ta bağlantısı yok). Alan adı Search Console'da doğrulandı (dosya kök site deposunda kalmalı), Branding dolu. Web 0.3.2 yayınlanınca: Branding > "Verify branding" (onay ekranında ad görünsün; canlı ana sayfada gizlilik bağlantısı ancak o zaman var). Dört GitHub gizlisi eklendi (2027-01-02: `RADIOLET_GOOGLE_ID/SECRET`, `RADIOLET_TV_GOOGLE_ID/SECRET`); `main` derlemesi ve elle başlatılan `ci` onları ve imza anahtarını alır, PR almaz. İstemci dosyaları `research/experiments/2027-01-01_drive-two-clients/*.local.json` (git dışı)
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor); bağlanınca kullanıcının onayıyla `adb tcpip 5555`, TV yeniden başlayana kadar açık kalır
- Windows `e2e.ps1` son koşu: arka arkaya iki kez 87/87 (2026-12-28 00:45; bellek düzeltmesinden önceki derleme, sonrakiyle koşulmadı). Gece veya yanında biri varken test kopyasının sesi kısılmalı: sınama sesi %100'e çıkar. Bellek her kapakta ~0,5 MB artıyordu, düzeltildi (`research/measurements/2026-12-28_windows-cover-memory.md`). Düzeltilmiş sürümün uzun ölçümü (`long.local.csv`, xenodochial-edison çalışma kopyasında): en çok 12,8 MB özel bellek, çökme yok, ama radyo 12:26–14:37 (2 sa 11 dk) çaldıktan sonra durmuş; 17:26–21:28 kayıt yok. Etiket kullanıcının kararıyla bu ölçüm ve e2e'siz kondu. Duruş bir "durdur" komutuydu, en olası kaynak medya tuşu (aynı ölçüm notu)
- iOS gerçek iPhone'da hiç denenmedi; simülatör turu (`ios/RadioletUITests`) kilit ekranı düğmelerini, telefon görüşmesini ve kulaklığı deneyemez. `ios` iş akışı yalnız `ios/` değişince, Intel Mac'te çalışır; bir koşu ~35 dk. GitHub 15 dk boş Mac bulamazsa işi düşürür: `gh run rerun <no> --failed`

## Açık sorular
- Spotify listesi aktarımı: politika Spotify'ı başka servisin yayınıyla birleştirmeyi yasaklıyor; özellik buna takılabilir, yaygınlaşmadan karar verilecek
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Onaylı, başlanmadı: hesapsız geri bildirim (önce ADR; Cloudflare Worker), Play Store (`docs/plan-clients.md` §8; 0.3.1'ler çıkınca; Play sürümünden `REQUEST_INSTALL_PACKAGES` ve kendini güncelleme çıkmalı). Yeni diller ayrıca. Telefonda denenmedi: Bluetooth kulaklık, şarkı kopyalama, TalkBack, 30 dk sonra durma
- Web: gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum, paylaşım paneli. Spotify eşleştirmesinde birden çok sanatçı ve remaster desteğini değerlendir
- iOS: web bağlantısı iPhone'da uygulamayı kendiliğinden açamaz (ücretli Apple üyeliği ister); web sayfasına `radiolet:` ile açan bir düğme konabilir. IPA yalnız artifact; yayın onayla ve "latest" yapılmadan
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir

## Sıradaki adımlar (sırayla)
0. **0.3.2, Aşama 6 ve 7'yi kapat:** Windows ↔ TV öykünücüsü eşitlemesi gerçek hesapla geçti (2027-01-01, devlog; Windows girişindeki `/` hatası düzeldi). `e2e.ps1` 95/96; kalan biri ekranda asılı kalan bildirimden, uygulama hatası değil; CPU %2,15 (2027-01-02, devlog). Cihaz yönetimi kendi sayfasına taşındı (`devices.rs`, `DevicesActivity.kt`; devlog 2027-01-02); PC gerçek TV'yi yönetti, telefon TV'yi ve PC'yi buldu. telefon ikisini de yönetti. Listeler telefonda ve web'de görünür ("Listeler" sekmesi; web telefonla aynı düzende), PC'de eski biçim kalıyor (kullanıcı kararı, 2027-01-02). PC telefonu da yönetti. Kalan: `soak.ps1` (yeni sürüm kullanıcının kendi kopyası olarak açıkken, 8 saat), yayında web sürüm numarası (imzalı derleme: `gh workflow run ci.yml --ref feat/0.3.2-plan`, önce `git push`); web girişi yayından sonra (Google yalnız yayındaki adresi kabul eder). Test kopyası `E:\t\rl-account`. **Son tur yazıldı** (2027-01-02 akşam, devlog): Geçmiş'te yana kaydırma, grup kapatma/taşıma, isteğe bağlı cihazlar düğmesi, mobil veri sayacı, altı bölümlü ayarlar, ilerlemeyi gösteren güncelleme penceresi (`Update.kt`; gerçek güncellemeyle denenmedi). Ardından Aşama 8 (yayın): herkese açık APK'yı kuran TV'ler (arkadaş, anne) yalnız `phone-v0.3.2` ile güncellenir, o yüzden telefon yayını şart
1. **0.3.1, yalnız Android TV:** kod `main`de. Kalan: son imzalı `dev` sürümünü iki TV'ye kur; satır, kart, OK'e uzun basma, QR ve belleği dene; `android/CHANGELOG-tv.md`'ye tarih, onayla `tv-v0.3.1` etiketi, TV'lere bir kez elle kurulum (ADR-0008); indirme sayfası `/tv` o ana kadar 0.3.0 verir
2. **Windows 0.3.1 yayında:** **uzun test sürüyor** (2027-01-02 15:38'den beri): kullanıcının `E:\dev\apps\radiolet\radiolet.exe`'si 0.3.2 kodu (numarası hâlâ 0.3.1), eskisi ve ayarlar yanında `backup-2027-01-02\`. Görev `Radiolet soak test` 8 çalan saat dolunca kendini siler; sonuç bu çalışma kopyasında `pwsh -File software/tests/soak.ps1 -Report`. **Bitmeden `v032` kopyasını silme.** Sonra: Gerçek exe ile: tarayıcıdaki bağlantı RadioLet'i açıyor mu, 0.3.0 Hakkında'da sürüme tıklayınca 0.3.1'e geçiyor mu. Eski davetlerdeki `latest/download/radiolet.apk` artık telefon 0.3.1 verir; 0.3.0 kuranlar Hakkında'da sürüme dokununca görür
3. **Telefon 0.3.1'i gerçek telefonda dene:** WhatsApp'a kart, bağlantının uygulamada açılması, kapaklar, tarzlar, "Beğenmedim, geç", bellek, Bluetooth kulaklık. Hata çıkarsa 0.3.2. Web'i Android telefonda ve iPhone'da dene
4. Denenmemiş: gerçek TV'de açık tema, Google TV'nin ana ekran kartı; Spotify aktarımı gerçek hesapla. Hata çıkarsa ilgili platformun sürümünde.
5. iOS 0.3.1: iTunes + iCloud (Microsoft Store'unki değil) ve Sideloadly kur, IPA'yı yükle (kullanıcının `Downloads\radiolet-ios-0.3.1` klasöründe; `ios` artifact'ındaki 90 günde silinir), iPhone'da dene: çalma, ekran kilitliyken çalma, kilit ekranı düğmeleri ve kapağı, kulaklığı çıkarma, telefon görüşmesi, ağ değişimi, WhatsApp'a kart, `radiolet:` bağlantısı. Marka tescili taraması yapılmadı

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar; `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi, derleme ve web e2e'yi (`node web/e2e.mjs`) dener; ağ testleri ve Windows e2e yalnız yerelde
- `software/` içinde: `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`; ayrıca `software/tests/e2e.ps1` (sürerken test kopyasının tepsi simgesine tıklama; açık olan asıl Radiolet etkilenmez)
- `ios/`: bu makinede Mac yok; birim testleri (Linux ve Mac), simülatör turunu (`ios-screens`) ve IPA'yı (`ios`) `.github/workflows/ios.yml` koşar
- `android/` içinde: `./gradlew testDebugUnitTest lintDebug assembleRelease` (bu makinede araçlar `E:\Android`: `JAVA_HOME=E:\Android\jdk`, `GRADLE_USER_HOME=E:\Android\gradle-home`)

## Kısıtlar / kararlar
- Yeni sürüm: Windows `Cargo.toml` + `Cargo.lock` + `CHANGELOG.md` → `v*`; telefon/TV `build.gradle.kts` + `android/CHANGELOG-phone.md` / `-tv.md` → `phone-v*` / `tv-v*`. Web: `index.html` Hakkında + `web/CHANGELOG.md`, etiketsiz. Hep PR ve onayla. Yalnız Windows "latest" olur (ADR-0013).
- APK imza anahtarı: `~\radiolet-signing` (şu an yok) ve depo gizlileri; ikisi de kaybolursa güncelleme biter
- MP3 ve AAC (ADTS) yayını `stream.rs` okur, şarkı adı aynı bağlantıdan gelir; HLS ve diğerlerini Windows açar (tampon ayarı onlarda geçmez, ad için ikinci bağlantı)
- `MediaPlayer` yalnız kendi iş parçacığında çağrılır (`App::player`): arayüzde çağrılırsa araya mesaj girer ve uygulama çöker
- Android'de `selector` içinde `?android:attr/...` çizimi kullanma: açılışta çöker. Yayın adresi `.pls`/`.m3u` listesi olamaz (`.m3u8` çalışır)

## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
