# HANDOFF — Radiolet
**Güncelleme:** 2026-12-25 15:20 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Windows sürümü v0.1.0 olarak yayımlandı. Android uygulaması (telefon + TV) telefonda (Galaxy M21, Android 12) ve TV'de (Vestel, Android 14) çalışıyor; `main`'de, yayımlanmadı. iOS başlamadı.

## Son yapılanlar
- Windows: tek satır başlık (RadioLet, arama, ⋮), ⓘ ve çıkış ayarlarda, tepsi simgesi paneldeki şekilde; yayında yok
- Windows: öneri elemeleri ve yeni puan; boş aramada "Sana göre" / "Popüler" sekmeleri; bekleme çizgisi ve iskelet satırlar; yayında yok
- Windows: şarkıcıdan öneri (MusicBrainz, varsayılan kapalı) ve büyüteç + ⌄ servis menüsü; yayında yok
- Windows: "Sana göre" önerisi (`suggest.rs`, `listen.txt`, varsayılan kapalı); yayında yok
- Windows: canlı arama, ülke rozeti, dinleyip artıyla ekleme (`search.rs`, `info.txt`); yayında yok
- Windows: yeni panel ve ayarlar, kule simgesi (`icon.rs`), kırmızı "Bağlantı yok" durumu; yayında yok
- Windows: önceki, oynat/duraklat, sonraki; kulaklık ve klavye tuşu (`tell_windows`, `WM_MEDIA_KEY`), panelde düğme (`App::step`); yayında yok, sonraki sürüme girecek
- Android uygulaması (`android/`), kararlar ADR-0002'de
- GitHub'dan güncelleme (`update.rs`), yayın iş akışı (`.github/workflows/release.yml`)
- Kesintiler giderildi: kendi okuyucumuz ve tamponumuz (`software/src/stream.rs`); oynatıcı kendi iş parçacığında
- Ayarlar ve hakkında (`settings.rs`), şarkı bildirimi (`popup.rs`), istasyon başına ses
- Liste düzenleme panelde (`software/src/edit.rs`); ses çubuğu Windows'unki gibi (tekerlek, tıklama)
- İstasyon arama panel görünümüne geçti (`software/src/search.rs`)
- Panel (`software/src/panel.rs`), bağlanıyor göstergesi, tıklama düzeni
- İskelet, Windows uygulaması, birim testleri ve `software/tests/e2e.ps1`

## Açık sorun / blokaj
- Yok

## Açık sorular
- iOS: Mac yok; derleme (macOS CI) ve iPhone'a imzalı kurulum nasıl olacak?
- Android imza anahtarı nerede duracak? Kaybolursa güncelleme yayımlanamaz

## Yapılacaklar
- Yeni arayüzde gözle bakılacaklar: açılır seçenek listesi (koyu temada açık renk olabilir), tepsideki simge
- Android'i Mi Stick'te dene; TV'de kalanlar: afiş, gerçek kumandada kanal +/−, sesi duyarak kontrol
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- Virgin Radio'nun varsayılan adresi (`29103...`) 2026-12-24'te 503 verdi: `stations.rs`, `Stations.kt` ve `net.rs` testinde birlikte değiştir (aday, uygulamada denenmedi: `http://playerservices.streamtheworld.com/api/livestream-redirect/VIRGIN_RADIO_SC`); sonra `e2e.ps1`
- Uzun süre ölçümü bitti ama radyo yalnız 1 sa 46 dk çaldı (en çok 11,7 MB, işlemci ~%2, çökme yok): `soak.ps1` yalnız çalan dakikaları saysın, sonra yinele
- Panel ve arama açık temada ve başka DPI ölçeklerinde denenmedi

## Sıradaki adımlar (sırayla)
1. Birkaç gün gerçek kullanım; eksikleri not et
2. Önerileri birkaç gün gerçek dinlemeyle dene, alakasız çıkanları not et (eşikler `suggest.rs` > `allowed`); ⌄ menüsüne gözle bak (koyu temada açık renk olabilir)
3. Mi Stick denemesi; sonra imza anahtarı ve `release.yml`'e APK (Windows sürümüyle aynı yayına)
4. Marka tescili taraması (ilk yayından önce yapılmadı)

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
- Yeni sürüm: `software/Cargo.toml` sürümü + `CHANGELOG.md` başlığı → PR → `v*` etiketi. Güncelleyici yalnız `radiolet.exe` adlı dosyayı arar, adı değiştirme.
- MP3 ve AAC (ADTS) yayını `stream.rs` okur, şarkı adı aynı bağlantıdan gelir; HLS ve diğerlerini Windows açar (tampon ayarı onlarda geçmez, ad için ikinci bağlantı)
- `MediaPlayer` yalnız kendi iş parçacığında çağrılır (`App::player`): arayüzde çağrılırsa araya mesaj girer ve uygulama çöker
- Android'de `selector` içinde `?android:attr/...` çizimi kullanma: açılışta çöker
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
