# HANDOFF — Radiolet
**Güncelleme:** 2026-12-27 11:20 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
v0.2.2 yayında; bilgisayarda, telefonda ve ikinci TV'de kurulu. Üç platform aynı görünümde (`docs/parity.md`). Yayımlanmamış: `main`de gri koyu tema + "AMOLED" (#59, bilgisayarda kurulu). Sırada: `codex/plan` dalındaki web özelliklerini yeni arayüze almak.

## Son yapılanlar
- `codex/plan` (yalnız web, yalnız bu bilgisayarda; GitHub'a gönderilmedi, `3322aa7`): Keşfet ve Akıllı Next, dört öncelik, sanatçı/tür araması, favorilerden Spotify listesi, paylaşım bağlantısı. Anlatım o dalda: `docs/discovery.md`, `docs/spotify.md`, ADR-0006
- TV `MiTV-AFKR0` (Android 14): 0.2.2 adb ile kuruldu ve açıldı; çalma ve kumanda denenmedi
- Tema: siyah görünüm Windows ve web'de "AMOLED" oldu, Koyu/Sistem yine gri; Android'de koyu siyah kalır (kullanıcı istedi)
- Yeni görünüm: Android (#55, telefona `dev` APK kuruldu), Windows (#56), web (#57). Önce/sonra görüntüleri: `~\Pictures\radiolet-once-sonra`. Windows e2e 0 hata; çalarken işlemci %1,3–2,2 (`research/measurements/2026-12-26_cpu.md`)
- Android (#51, #52): aramada `+` sayfayı açık tutar, süzgeç, bekleme, ♪, öneri izni, ayarlar sayfası, geçmişte kapak, YouTube yedeği, 15 sn takılma denetimi. CI telefon ve TV emülatöründe gezer (`phone.sh`, `smoke.sh`); gerçek telefonda denenmedi

## Açık sorun / blokaj
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor)
- `ios` iş akışı 2026-12-26 13:11'de askıya alındı (kullanıcı; GitHub Mac sırasında hata veriyordu). Açmak: `gh workflow enable ios.yml`

## Açık sorular
- Paylaşım bağlantısı için HTTPS alan adı seçilmedi (`codex/plan`, ADR-0006); o zamana dek bağlantı yalnız aynı cihazda çalışır
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Web: Pages yayını (`pages.yml` hazır; Settings > Pages > GitHub Actions açılacak, onayla, sonra `gh workflow run pages`); sonra gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum
- iOS kalanları: `release.yml`'e `radiolet.ipa` (dikkat: macOS runner sırası yayını bekletebilir), uygulama ikonu
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- Yeni diller ve çeviri ayrıca yürütülecek (`software/src/lang.rs`)
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir
- Uzun süre ölçümünü yinele (`soak.ps1`; önceki koşuda radyo yalnız 1 sa 46 dk çalmıştı)

## Sıradaki adımlar (sırayla)
1. `codex/plan`ı birleştir: `origin/main`den yeni dal aç, `git merge codex/plan`. Dal #56-#59'dan önce ayrıldı; deneme birleştirmesinde çakışanlar: `web/app/{app.js,index.html,style.css}`, `HANDOFF.md`, `docs/devlog/2026-12-26.md`. `main`in görünümü ve temaları kalır, özellikler ona uyar; `HANDOFF.md`de bu sürüm esas. Sonra `node --test web/app/*.test.mjs` (dalın notunda 37/37), tarayıcıda telefon ve TV düzeni, PR
2. 0.2.3 (etiket yalnız kullanıcı onayıyla); eski TV'yi (`MiTV-AYFR0`) uygulama içinden güncelle, sonra arkadaşlara gönder; marka tescili taraması (yapılmadı)
3. iOS (boş zamanda): web sürümü iTunes + iCloud ve Sideloadly kur (bu PC'de yok), `ios` iş akışı artifact'ındaki IPA'yı yükle (90 günde silinir; Actions > `ios` > Run workflow), çalma/arka plan/şarkı adı/kilit ekranını dene

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar
- `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi ve derlemeyi dener; ağ testleri ve e2e yalnız yerelde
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
