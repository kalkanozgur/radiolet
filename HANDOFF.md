# HANDOFF — Radiolet
**Güncelleme:** 2026-12-28 22:00 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Her platformun sürümü ayrı (ADR-0008). **Telefon 0.3.1 yayında** (`phone-v0.3.1`). **Web 0.3.1** `main`den yayımlanır: https://kalkanozgur.github.io/radiolet/. **Windows 0.3.1 yayında** (`v0.3.1`, "latest"; yanında telefon 0.3.1'in APK'sı, ADR-0013). **TV** 0.3.0 yayında, TV'lerde imzalı deneme sürümü var (salon f10798a, mutfak b003d77; ikisi de MiTV-AYFR0). Üç platform aynı görünümde (`docs/parity.md`).

## Son yapılanlar
- Keşfet, Akıllı Next, dört öncelik ve Enter ile tür/sanatçı araması Android (`Taste.kt`, `Explore.kt`) ve Windows'ta (`taste.rs`, `explore.rs`, `discover.rs`). TV'de denenmedi. Spotify listesi: Android telefon ve Windows favorileri web uygulamasına aktarır (`docs/spotify.md`)
- Paylaşım üç platformda (ADR-0007): Android "Paylaş" ve bağlantıyı uygulamada açma, Windows'ta sağ tıkla kopyalama. Kapaklı resim de üçünde (ADR-0010; `ShareCard.kt`, `card.js`, `card.rs`), sohbet uygulamasında denenmedi. Bağlantı önce uygulamayı açar (ADR-0012: Windows'ta `radiolet:`, `link.rs`); tarayıcıdan exe'ye geçiş gerçek kurulumla denenmedi. `assetlinks.json` `kalkanozgur.github.io` deposunda; gerçek telefonda ve TV'de denenmedi (0.3.0 ile denenebilir). Yeni tasarım fikri "Frekans bırak" uygulanmadı: `research/notes/2026-12-27_share-design.md`
- `codex/plan` dalı `main`e alındı (devlog 2026-12-27). Dal ve `.claude/worktrees/codex-plan` duruyor, silinmesi kullanıcıya sorulacak
- TV ana ekranında RadioLet satırı, sessize alma (TV: OK'e uzun bas, Windows: paneldeki hoparlör), Hakkında'da "Hata bildir veya öner" (Google formu kullanıcının hesabında; adres ve soru numaraları `web/app/feedback.js`)

## Açık sorun / blokaj
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor); bağlanınca kullanıcının onayıyla `adb tcpip 5555`, TV yeniden başlayana kadar açık kalır
- Windows `e2e.ps1` son koşu: arka arkaya iki kez 87/87 (2026-12-28 00:45; bellek düzeltmesinden önceki derleme, sonrakiyle koşulmadı). Gece veya yanında biri varken test kopyasının sesi kısılmalı: sınama sesi %100'e çıkar. Bellek her kapakta ~0,5 MB artıyordu, düzeltildi (`research/measurements/2026-12-28_windows-cover-memory.md`). Düzeltilmiş sürümün uzun ölçümü (`long.local.csv`, xenodochial-edison çalışma kopyasında): en çok 12,8 MB özel bellek, çökme yok, ama radyo 12:26–14:37 (2 sa 11 dk) çaldıktan sonra durmuş; 17:26–21:28 kayıt yok. Etiket kullanıcının kararıyla bu ölçüm ve e2e'siz kondu. Duruş bir "durdur" komutuydu, en olası kaynak medya tuşu (aynı ölçüm notu)
- iOS gerçek iPhone'da hiç denenmedi; simülatör turu (`ios/RadioletUITests`) kilit ekranı düğmelerini, telefon görüşmesini ve kulaklığı deneyemez. `ios` iş akışı yalnız `ios/` değişince, Intel Mac'te çalışır; bir koşu ~35 dk. GitHub 15 dk boş Mac bulamazsa işi düşürür: `gh run rerun <no> --failed`

## Açık sorular
- Spotify listesi aktarımı: politika Spotify'ı başka servisin yayınıyla birleştirmeyi yasaklıyor; özellik buna takılabilir, yaygınlaşmadan karar verilecek
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- **Mobil veri uyarısı (kullanıcı, 2026-12-28; iOS, Android telefon, web; başlanmadı):** Wi-Fi kapalıyken yarım saat dinlenince, dinleme başına bir kez bildirim; ayardan kapatılabilsin (öneri). Bakılacak: web'de ağ türünü hangi tarayıcı söylüyor. Sürümü 0.3.2 yol haritasında
- **Hesapsız geri bildirim (kullanıcı onayladı, 2026-12-28; başlanmadı, önce ADR):** Cloudflare Worker gizli depoda issue açar (örnek: lowmonitor `infra/diag-worker`, ADR-0076); önce `web/app/feedback.html`, sonra uygulamaların içi. Kullanıcıdan: Cloudflare girişi, GitHub anahtarı, rapora ne gireceği
- **Play Store:** bütün 0.3.1'ler çıkınca (`docs/plan-clients.md` §8)
- Web: gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum, paylaşım paneli. Spotify eşleştirmesinde birden çok sanatçı ve remaster desteğini değerlendir
- iOS: web bağlantısı iPhone'da uygulamayı kendiliğinden açamaz (ücretli Apple üyeliği ister); web sayfasına `radiolet:` ile açan bir düğme konabilir. IPA yalnız artifact; yayın onayla ve "latest" yapılmadan
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- Telefonda kalanlar (gerçek cihaz): Bluetooth kulaklık, şarkı kopyalama, TalkBack ile gezinme, 30 dk sonra durma. Emülatör turu arama, kulaklık, zamanlayıcı ve büyük yazıyı kapsıyor (`phone.sh`)
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir
- Yeni diller ayrıca yürütülecek (`software/src/lang.rs`). Uzun süre ölçümünü yinele (`soak.ps1`; önceki koşuda radyo yalnız 1 sa 46 dk çalmıştı)

## Sıradaki adımlar (sırayla)
1. **0.3.1, yalnız Android TV:** kod `main`de. Kalan: son imzalı `dev` sürümünü iki TV'ye kur; satır, kart, OK'e uzun basma, QR ve belleği dene; `android/CHANGELOG-tv.md`'ye tarih, onayla `tv-v0.3.1` etiketi, TV'lere bir kez elle kurulum (ADR-0008); indirme sayfası `/tv` o ana kadar 0.3.0 verir
2. **Windows 0.3.1 yayında:** kullanıcının bilgisayarındaki düzeltmesiz 0.3.1 derlemesini yayındakiyle yenile (yanında 0.3.0 `.bak`). Gerçek exe ile: tarayıcıdaki bağlantı RadioLet'i açıyor mu, 0.3.0 Hakkında'da sürüme tıklayınca 0.3.1'e geçiyor mu. Eski davetlerdeki `latest/download/radiolet.apk` artık telefon 0.3.1 verir; 0.3.0 kuranlar Hakkında'da sürüme dokununca görür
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
- APK imza anahtarı: `~\radiolet-signing` (yedeklenmeli) ve depo gizlileri; kaybolursa güncelleme biter
- MP3 ve AAC (ADTS) yayını `stream.rs` okur, şarkı adı aynı bağlantıdan gelir; HLS ve diğerlerini Windows açar (tampon ayarı onlarda geçmez, ad için ikinci bağlantı)
- `MediaPlayer` yalnız kendi iş parçacığında çağrılır (`App::player`): arayüzde çağrılırsa araya mesaj girer ve uygulama çöker
- Android'de `selector` içinde `?android:attr/...` çizimi kullanma: açılışta çöker
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
