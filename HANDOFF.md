# HANDOFF — Radiolet
**Güncelleme:** 2026-12-27 15:20 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
v0.2.2 yayında; bilgisayarda, telefonda ve ikinci TV'de kurulu. Üç platform aynı görünümde (`docs/parity.md`). Web uygulaması yayında: https://kalkanozgur.github.io/radiolet/ (`main`e giren `web/` değişikliği kendiliğinden yayımlanır). Yayımlanmamış: `main`de gri koyu tema + "AMOLED" (#59) şarkı/istasyon paylaşımı, Windows ve Android'de Keşfet / Akıllı Next. Sürüm bekliyor: kullanıcı önce PC, web ve Android'i kendisi deneyecek.

## Son yapılanlar
- Keşfet, Akıllı Next, dört öncelik ve Enter ile tür/sanatçı araması Android (`Taste.kt`, `Explore.kt`) ve Windows'ta (`taste.rs`, `explore.rs`, `discover.rs`). TV'de denenmedi. Spotify listesi: Android telefon ve Windows favorileri web uygulamasına aktarır (`docs/spotify.md`)
- Paylaşım üç platformda (ADR-0007): Android "Paylaş" ve bağlantıyı uygulamada açma, Windows'ta sağ tıkla kopyalama. `assetlinks.json` `kalkanozgur.github.io` deposunda; gerçek telefonda ve TV'de denenmedi (0.2.2'de bu özellik yok, yeni sürüm gerekir). Yeni tasarım fikri "Frekans bırak" uygulanmadı: `research/notes/2026-12-27_share-design.md`
- `codex/plan` dalı `main`e alındı (yalnız web): Keşfet, Akıllı Next, dört öncelik, sanatçı/tür araması, Spotify listesi, paylaşım. Anlatım: `docs/discovery.md`, `docs/spotify.md`, ADR-0006; düzeltilenler ve denenenler devlog 2026-12-27'de. Dal ve `.claude/worktrees/codex-plan` duruyor, silinmesi kullanıcıya sorulacak
- Tema: siyah görünüm Windows ve web'de "AMOLED" oldu, Koyu/Sistem yine gri; Android'de koyu siyah kalır (kullanıcı istedi)
- Android (#51, #52): aramada `+` sayfayı açık tutar, süzgeç, bekleme, ♪, öneri izni, ayarlar sayfası, geçmişte kapak, YouTube yedeği, 15 sn takılma denetimi. CI telefon ve TV emülatöründe gezer (`phone.sh`, `smoke.sh`); gerçek telefonda denenmedi

## Açık sorun / blokaj
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor)
- `ios` iş akışı 2026-12-26 13:11'de askıya alındı (kullanıcı; GitHub Mac sırasında hata veriyordu). Açmak: `gh workflow enable ios.yml`

## Açık sorular
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Spotify aktarımını gerçek hesapla dene (Client ID kullanıcıda; hesaba sormadan yazma).
- Web: gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum, paylaşım paneli. Spotify eşleştirmesinde birden çok sanatçı ve remaster desteğini değerlendir
- iOS kalanları: `release.yml`'e `radiolet.ipa` (dikkat: macOS runner sırası yayını bekletebilir), uygulama ikonu
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- Yeni diller ve çeviri ayrıca yürütülecek (`software/src/lang.rs`)
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir
- Uzun süre ölçümünü yinele (`soak.ps1`; önceki koşuda radyo yalnız 1 sa 46 dk çalmıştı)

## Sıradaki adımlar (sırayla)
1. 0.3.0 = Windows + Android + web; iOS ayrı sürüm (kullanıcı kararı, 2026-12-27). Özellikler tamam. Windows e2e 0 hata (72 denetim). Web e2e 0 hata, telefon testi çökmesiz. Telefonda kayıtlı deneme sürümü (`dev`; Hakkında > Test kaydı). Taslak: PR #69, birleştirmek de onay ister. Kalan: TV denemesi (ayrı oturumda), Spotify aktarımı gerçek hesapla, kullanıcının kendi denemesi. Etiket yalnız onayla
2. Yayından sonra paylaşım bağlantısını gerçek telefonda dene; eski TV'yi (`MiTV-AYFR0`) uygulama içinden güncelle, sonra arkadaşlara gönder; marka tescili taraması (yapılmadı)
3. iOS (0.3.0'dan sonra): web sürümü iTunes + iCloud ve Sideloadly kur (bu PC'de yok), `ios` iş akışı artifact'ındaki IPA'yı yükle (90 günde silinir; Actions > `ios` > Run workflow), çalma/arka plan/şarkı adı/kilit ekranını dene

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar
- `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi, derleme ve web e2e'yi (`node web/e2e.mjs`) dener; ağ testleri ve Windows e2e yalnız yerelde
- `software/` içinde: `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`; ayrıca `software/tests/e2e.ps1` (sürerken test kopyasının tepsi simgesine tıklama; açık olan asıl Radiolet etkilenmez)
- `ios/`: bu makinede Mac yok; testleri ve IPA'yı yalnız `.github/workflows/ios.yml` (macOS) derler
- `android/` içinde: `./gradlew testDebugUnitTest lintDebug assembleRelease` (bu makinede araçlar `E:\Android`: `JAVA_HOME=E:\Android\jdk`, `GRADLE_USER_HOME=E:\Android\gradle-home`)

## Kısıtlar / kararlar
- Yeni sürüm: `Cargo.toml` + `Cargo.lock` + `build.gradle.kts` (versionName/Code) + `CHANGELOG.md` → PR → `v*` etiketi (onayla). Güncelleyiciler `radiolet.exe` / `radiolet.apk` adlarını arar.
- APK imza anahtarı: `~\radiolet-signing` (yedeklenmeli) ve depo gizlileri; kaybolursa güncelleme biter
- MP3 ve AAC (ADTS) yayını `stream.rs` okur, şarkı adı aynı bağlantıdan gelir; HLS ve diğerlerini Windows açar (tampon ayarı onlarda geçmez, ad için ikinci bağlantı)
- `MediaPlayer` yalnız kendi iş parçacığında çağrılır (`App::player`): arayüzde çağrılırsa araya mesaj girer ve uygulama çöker
- Android'de `selector` içinde `?android:attr/...` çizimi kullanma: açılışta çöker
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
