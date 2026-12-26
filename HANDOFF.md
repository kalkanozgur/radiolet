# HANDOFF — Radiolet
**Güncelleme:** 2026-12-27 · **Güncelleyen:** Codex

## Durum (1-2 cümle)
v0.2.1 yayında (`radiolet.exe` + imzalı `radiolet.apk`). Windows davranışı Android'e ve web'e taşındı (`docs/parity.md`, konsey kararı); hepsi yayımlanmamış. Sırada kullanıcının telefonda denemesi ve 0.2.2.

## Son yapılanlar
- Android (#51, #52): aramada `+` sayfayı açık tutar, süzgeç, bekleme, ♪, öneri izni, ayarlar sayfası, geçmişte kapak, YouTube yedeği, 15 sn takılma denetimi. CI telefon ve TV emülatöründe gezer (`phone.sh`, `smoke.sh`); gerçek telefonda denenmedi
- Web: aynı arama davranışı, ♪, kapaklar; yerleşik tarayıcıda sessiz denendi
- Windows (#47): medya kartı adı ve simgesi, Başlat kısayolu, geçmişte kapak (kullanıcı denedi)

## Açık sorun / blokaj
- TV'de kablosuz hata ayıklama kendiliğinden kapanıyor (sebep bilinmiyor)
- `ios` iş akışı 2026-12-26 13:11'de askıya alındı (kullanıcı; GitHub Mac sırasında hata veriyordu). Açmak: `gh workflow enable ios.yml`

## Açık sorular
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi. Arkadaş aynı Wi-Fi'da değilse uygulama 7 gün sonra açılmaz; Sideloadly Apple parolası ister (ayrı Apple kimliği önerildi)

## Yapılacaklar
- Web (codex/plan) Keşfet ve Akıllı Next için hızlı geçiş, tür çeşitliliği ve tekrar kontrolü eklendi. Yerel sanatçı profili, dört Next önceliği ve test adımları docs/discovery.md içinde. Enter ile sanatçı ve tür araması çalışıyor. Favorilerden Spotify özel listesi eklendi (docs/spotify.md). Dashboard kaydı ve yerel canlı test tamamlandı (4/4). Paylaşım ve web önizlemesi eklendi (ADR-0006). Yeni arayüzde Enter yolunu, paylaşım ve Spotify düğmelerini koru. Tarayıcıda izin, ayarın yenileme sonrası korunması, medya tuşu, kumanda ve canlı yayın geçişini doğrula.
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
1. 0.2.2: kullanıcı Android `dev` sürümünü dener (`docs/parity.md` satırları), istediği UI değişikliklerini söyler; Windows e2e'de bir kez %4,49 çıkan işlemci ölçümü (sınır %3) yinelenir (önce haber ver); sonra `v0.2.2` etiketi (onayla)
2. 0.2.2 güncellemesini telefonda ve TV'de uygulama içinden doğrula, sonra arkadaşlara gönder; marka tescili taraması (yapılmadı)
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
