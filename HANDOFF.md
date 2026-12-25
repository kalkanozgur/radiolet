# HANDOFF — Radiolet
**Güncelleme:** 2026-12-25 23:15 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
v0.2.x yayında (`radiolet.exe` + imzalı `radiolet.apk`, uygulamalar kendini günceller). Sıradaki iş: **iPhone uygulaması** (yeni oturum); kod henüz yok.

## Son yapılanlar
- 0.2.0: Windows yenilikleri Android'de (#30), Android uygulama içi güncelleme (#31, ADR-0003); 0.2.1: yeni Android simgesi
- Android uygulaması (`android/`), kararlar ADR-0002'de
- GitHub'dan güncelleme (`update.rs`), yayın iş akışı (`.github/workflows/release.yml`)
- Temel parçalar: okuyucu ve tampon `stream.rs`, panel `panel.rs`, ayarlar `settings.rs`, liste düzenleme `edit.rs`, testler + `software/tests/e2e.ps1`

## Açık sorun / blokaj
- Yok

## Açık sorular
- iOS kurulumu: karar Sideloadly (ücretsiz, arkadaşın kendi Apple kimliği, 7 günde bir yenileme); ilk eşleştirme kabloyla, sonrası aynı Wi-Fi. TestFlight (99 USD/yıl) seçilmedi

## Yapılacaklar
- Todoist'teki 4 istek `claude/art-and-logos` dalında uygulandı (kapak, büyüteç, logo, tarz/yıl); denenince kapatılacak, radiolet#27 ile birleşti; panel konumu düzeltildi (kullanıcı denedi); favoriler ve bildirimde ara/+ düğmeleri (PR ile birleşti, kullanıcı denedi)
- Android: M21'de imzalı sürüm; kullanıcının 3 istasyonu yeniden eklenecek (yedek: `~\radiolet-signing\phone-backup-2026-12-25`); gözle: geçmiş yenilenmesi, kartta logo, Spotify araması; TV, bellek
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü
- Yeni diller ve çeviri ayrıca yürütülecek (`software/src/lang.rs`)
- Android'i Mi Stick'te dene; TV'de kalanlar: afiş, gerçek kumandada kanal +/−, sesi duyarak kontrol
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- Virgin Radio'nun varsayılan adresi (`29103...`) 2026-12-24'te 503 verdi: `stations.rs`, `Stations.kt` ve `net.rs` testinde birlikte değiştir (aday, uygulamada denenmedi: `http://playerservices.streamtheworld.com/api/livestream-redirect/VIRGIN_RADIO_SC`); sonra `e2e.ps1`
- Uzun süre ölçümü bitti ama radyo yalnız 1 sa 46 dk çaldı (en çok 11,7 MB, işlemci ~%2, çökme yok): `soak.ps1` yalnız çalan dakikaları saysın, sonra yinele
- Başka DPI ölçekleri denenmedi; arama ve düzenleme sayfaları açık temada gözle bakılmadı

## Sıradaki adımlar (sırayla)
1. iOS ilk sürüm (`ios/`, SwiftUI + AVPlayer, bağımlılıksız): istasyon listesi, arka planda çalma (`UIBackgroundModes: audio`), ICY şarkı adı, kilit ekranı; önce ADR-0004
2. iOS CI: GitHub macOS runner'ında imzasız IPA (depo public, ücretsiz); sonra `release.yml`'e `radiolet.ipa`. Kaynak davranış: `android/` (`Stations.kt`, `Net.kt`: varsayılanlar, temizlik, istasyon adı filtresi)
3. Sideloadly ile bir iPhone'a kur; ağdan gelen ad/adres güvenilmez, `http` yayınlar için ATS istisnası gerekir
4. 0.2.1 güncellemesini telefonda uygulama içinden doğrula, sonra arkadaşlara gönder; önerileri gerçek dinlemeyle dene
5. Marka tescili taraması (ilk yayından önce yapılmadı)

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar
- `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi ve derlemeyi dener; ağ testleri ve e2e yalnız yerelde
- `software/` içinde: `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`; ayrıca `software/tests/e2e.ps1` (sürerken test kopyasının tepsi simgesine tıklama; açık olan asıl Radiolet etkilenmez)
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
