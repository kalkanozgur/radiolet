# HANDOFF — Radiolet
**Güncelleme:** 2026-12-27 · **Güncelleyen:** Codex

## Durum (1-2 cümle)
Bu not yalnızca `codex/plan` dalındaki `.claude/worktrees/codex-plan` kopyası içindir. Yerel `origin/main` kaydında v0.2.2 ve yeni web görünümü var, aşağıdaki işlevler henüz onunla birleşmedi.

## Son yapılanlar
- Keşfet ve isteğe bağlı Akıllı Next dinleme süresi, hızlı geçiş, favoriler, tekrar ve tür çeşitliliğini kullanıyor. Enter ile sanatçı veya tür ara. Dört öncelik için `docs/discovery.md`.
- Spotify Personal ve PKCE canlı denendi. İki tam eşleşme ve iki elle seçilen sürüm özel listeye eklendi (4/4). Kurulum `docs/spotify.md`.
- Demo yol haritasında uygulamada açmanın web kısmı tamamlandı (`5aa9bde`). Şarkı ve istasyon önizlemesi otomatik çalmıyor. Yalnız web seçimi `web=1`. Karar `docs/decisions/ADR-0006-share-links.md`.

## Açık sorun / blokaj
- Yerel `origin/main` (`e8d03be`) ve bu dal `web/app/` altında app.js, i18n.js, index.html, style.css ve ui.js dosyalarını değiştirdi. Birleştirme denenmedi.
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor)
- `ios` iş akışı 2026-12-26 13:11'de askıya alındı (kullanıcı; GitHub Mac sırasında hata veriyordu). Açmak: `gh workflow enable ios.yml`

## Açık sorular
- Uygulamada açma için hangi HTTPS alan adı kullanılacak? Seçilmedi. Yerel paylaşım yalnız aynı cihazda çalışır.
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Spotify eşleştirmesinde birden çok sanatçı ve remaster desteğini değerlendir. Canlı kayıtları stüdyo sürümleriyle karıştırma.
- Diğer platformların güncel devir notları için `git show origin/main:HANDOFF.md` ile tema, TV güncellemesi ve iOS işlerini kontrol et.
- Web: Pages yayını (`pages.yml` hazır; Settings > Pages > GitHub Actions açılacak, onayla, sonra `gh workflow run pages`); sonra gerçek TV, telefon ve Chrome'da dene: kumanda tuşları, arka plan kartı, medya tuşu, bildirim düğmeleri, kurulum
- iOS kalanları: `release.yml`'e `radiolet.ipa` (dikkat: macOS runner sırası yayını bekletebilir), uygulama ikonu
- Todoist'teki 4 istek `claude/art-and-logos` dalında uygulandı (kapak, büyüteç, logo, tarz/yıl); denenince kapatılacak, radiolet#27 ile birleşti; panel konumu düzeltildi (kullanıcı denedi); favoriler ve bildirimde ara/+ düğmeleri (PR ile birleşti, kullanıcı denedi)
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; bellek (telefon, TV)
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü; başka DPI ölçekleri ve açık temada arama/düzenleme sayfaları
- Yeni diller ve çeviri ayrıca yürütülecek (`software/src/lang.rs`)
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- `net.rs` `live_title` testi Virgin'in `29103...` adresini kullanır (ara sıra 503); varsayılan liste artık rock (CHANGELOG), Radyo Eksen HLS olduğundan şarkı adı ayrı bağlantıyla gelmeyebilir
- Uzun süre ölçümünü yinele (`soak.ps1`; önceki koşuda radyo yalnız 1 sa 46 dk çalmıştı)

## Sıradaki adımlar (sırayla)
1. Uzak dalın güncel durumunu doğrula. Yeni arayüz ve AMOLED temasını koruyarak keşif, Spotify ve paylaşım işlevlerini ayrı çalışma kopyasında bütünleştir.
2. Web testlerini tekrarla. Enter, Akıllı Next, izinlerin kalıcılığı, medya tuşları, kumanda, Spotify önizlemesi, pano ve cihaz paylaşımını dene.
3. Alan adı seçilince Android, iOS ve Windows bağlantı doğrulamasını planla. Kurulu, kurulu değil ve yalnız web akışlarını cihazda dene. Yayın ve DNS için ayrıca onay al.

## Dokunma
- Ana çalışma kopyası, diğer ajanların dalları ve kullanıcı arayüzü çalışmaları. Spotify gizli anahtarını ve hesap verilerini depoya yazma.
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar
- `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- 2026-12-27 `node --test web/app/*.test.mjs` yeniden çalıştı, 37/37 geçti. Yerel adres `http://127.0.0.1:18741/`.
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
