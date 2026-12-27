# HANDOFF — Radiolet
**Güncelleme:** 2026-12-27 23:51 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
v0.3.0 yayında (Windows, Android, web; 2026-12-27) ve telefonda kurulu; TV'lerde imzalı deneme sürümü var (salon f10798a, mutfak b003d77; ikisi de MiTV-AYFR0). Üç platform aynı görünümde (`docs/parity.md`). Web: https://kalkanozgur.github.io/radiolet/ (`main`e giren `web/` değişikliği kendiliğinden yayımlanır).

## Son yapılanlar
- Keşfet, Akıllı Next, dört öncelik ve Enter ile tür/sanatçı araması Android (`Taste.kt`, `Explore.kt`) ve Windows'ta (`taste.rs`, `explore.rs`, `discover.rs`). TV'de denenmedi. Spotify listesi: Android telefon ve Windows favorileri web uygulamasına aktarır (`docs/spotify.md`)
- Paylaşım üç platformda (ADR-0007): Android "Paylaş" ve bağlantıyı uygulamada açma, Windows'ta sağ tıkla kopyalama. Kapaklı resim de üçünde (ADR-0010; `ShareCard.kt`, `card.js`, `card.rs`), sohbet uygulamasında denenmedi. Bağlantı önce uygulamayı açar (ADR-0012: Windows'ta `radiolet:`, `link.rs`); `e2e.ps1` 86/87, kalan yeni adımın beklentisi düzeltildi; tarayıcıdan exe'ye geçiş gerçek kurulumla denenmedi. `assetlinks.json` `kalkanozgur.github.io` deposunda; gerçek telefonda ve TV'de denenmedi (0.3.0 ile denenebilir). Yeni tasarım fikri "Frekans bırak" uygulanmadı: `research/notes/2026-12-27_share-design.md`
- `codex/plan` dalı `main`e alındı (devlog 2026-12-27). Dal ve `.claude/worktrees/codex-plan` duruyor, silinmesi kullanıcıya sorulacak
- TV ana ekranında RadioLet satırı, sessize alma (TV: OK'e uzun bas, Windows: paneldeki hoparlör), Hakkında'da "Hata bildir veya öner" (Google formu kullanıcının hesabında; adres ve soru numaraları `web/app/feedback.js`)

## Açık sorun / blokaj
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor); bağlanınca kullanıcının onayıyla `adb tcpip 5555`, TV yeniden başlayana kadar açık kalır
- Windows `e2e.ps1` son koşu temiz: 85/85 (2026-12-27 23:38). "back returns from search to the panel" önceden bir kez kalmıştı, sebebi kanıtlanmadı; kalırsa öndeki programı yazar. Sürümden önce kalan: 8 saatlik `soak.ps1`
- `ios` iş akışı 2026-12-26 13:11'de askıya alındı (kullanıcı; GitHub Mac sırasında hata veriyordu). Açmak: `gh workflow enable ios.yml`

## Açık sorular
- Spotify listesi aktarımı: politika Spotify'ı başka servisin yayınıyla birleştirmeyi yasaklıyor; özellik buna takılabilir, yaygınlaşmadan karar verilecek
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Web: gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum, paylaşım paneli. Spotify eşleştirmesinde birden çok sanatçı ve remaster desteğini değerlendir
- iOS kalanları: `release.yml`'e `radiolet.ipa` (dikkat: macOS runner sırası yayını bekletebilir), uygulama ikonu
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- Telefonda kalanlar (gerçek cihaz): Bluetooth kulaklık, şarkı kopyalama, TalkBack ile gezinme, 30 dk sonra durma. Emülatör turu arama, kulaklık, zamanlayıcı ve büyük yazıyı kapsıyor (`phone.sh`)
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir
- Yeni diller ayrıca yürütülecek (`software/src/lang.rs`). Uzun süre ölçümünü yinele (`soak.ps1`; önceki koşuda radyo yalnız 1 sa 46 dk çalmıştı)

## Sıradaki adımlar (sırayla)
1. **0.3.1, yalnız Android TV:** kod `main`de. Kalan: son imzalı `dev` sürümünü iki TV'ye kur; satır, kart, OK'e uzun basma, QR ve belleği dene; `android/CHANGELOG-tv.md`'ye tarih, onayla `tv-v0.3.1` etiketi, TV'lere bir kez elle kurulum (ADR-0008); indirme sayfası `/tv` o ana kadar 0.3.0 verir
2. **0.3.1, Android telefon** (ADR-0009, TV'den bağımsız): yayın hazır (`release-android.yml`, `phone-v0.3.1`). Eksikler, beğen/beğenme, kapaklı paylaşım ve tanıtım sayfası kodda. Kapak MusicBrainz + Cover Art Archive'dan gelir (ADR-0011, üç platform). `a20f2d0` telefona kurulacak: kablosuz hata ayıklama kapanmış; sonra bellek ölçülecek. Notların tarihi 2026-12-28. Kalan: onayla etiket (kullanıcı bir an önce çıkmasını istiyor), sonra gerçek telefonda deneme ve Bluetooth kulaklık. Windows ve web sırası: `docs/plan-clients.md`
3. **"Sevdiğin tarzlar"** (sanatçı yerine; kullanıcı kararı), "Beğenmedim" ve kapaklı paylaşım (ADR-0010) Android telefonda, web'de ve Windows'ta. `e2e.ps1` kartla birlikte temiz. Spotify/YouTube girişiyle öneri elendi: Spotify politikası profil çıkarmayı yasaklıyor, kişisel uygulama en çok 5 kişi (2026-12-27'de bakıldı)
4. Denenmemiş: gerçek TV'de açık tema, Google TV'nin ana ekran kartı; Spotify aktarımı gerçek hesapla. Hata çıkarsa ilgili platformun sürümünde. `main` kendini 0.3.0 sayar, sonraki sürüme kadar deneme kuranlara haber gitmez
5. iOS: iTunes + iCloud ve Sideloadly kur, `ios` artifact'ındaki IPA'yı yükle (90 günde silinir), çalma/arka plan/kilit ekranını dene. Marka tescili taraması yapılmadı

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar; `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi, derleme ve web e2e'yi (`node web/e2e.mjs`) dener; ağ testleri ve Windows e2e yalnız yerelde
- `software/` içinde: `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`; ayrıca `software/tests/e2e.ps1` (sürerken test kopyasının tepsi simgesine tıklama; açık olan asıl Radiolet etkilenmez)
- `ios/`: bu makinede Mac yok; testleri ve IPA'yı yalnız `.github/workflows/ios.yml` (macOS) derler
- `android/` içinde: `./gradlew testDebugUnitTest lintDebug assembleRelease` (bu makinede araçlar `E:\Android`: `JAVA_HOME=E:\Android\jdk`, `GRADLE_USER_HOME=E:\Android\gradle-home`)

## Kısıtlar / kararlar
- Yeni sürüm: Windows `Cargo.toml` + `Cargo.lock` + `CHANGELOG.md` → `v*`; telefon/TV `build.gradle.kts` + `android/CHANGELOG-phone.md` / `-tv.md` → `phone-v*` / `tv-v*`. Hep PR ve onayla. `release.yml` hâlâ APK da derler, Windows'un ilk ayrı sürümünde ayrılacak.
- APK imza anahtarı: `~\radiolet-signing` (yedeklenmeli) ve depo gizlileri; kaybolursa güncelleme biter
- MP3 ve AAC (ADTS) yayını `stream.rs` okur, şarkı adı aynı bağlantıdan gelir; HLS ve diğerlerini Windows açar (tampon ayarı onlarda geçmez, ad için ikinci bağlantı)
- `MediaPlayer` yalnız kendi iş parçacığında çağrılır (`App::player`): arayüzde çağrılırsa araya mesaj girer ve uygulama çöker
- Android'de `selector` içinde `?android:attr/...` çizimi kullanma: açılışta çöker
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
