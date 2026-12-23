# HANDOFF — Radiolet
**Güncelleme:** 2026-12-23 22:00 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Windows sürümü v0.1.0 olarak yayımlandı. Android uygulaması (telefon + TV) yazıldı ve derleniyor, hiçbir cihazda denenmedi. iOS başlamadı.

## Son yapılanlar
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
- Android'i telefonda ve TV'de dene: çalma, arka plan, kilit ekranı, kulaklık, şarkı adı, ağ kesintisi, kumanda (OK'e uzun basma, kanal +/−, odak)
- Android'de çalarken belleği ölç, `docs/requirements.md`'ye sınır yaz
- Uzun süre ölçümü sürüyor (2026-12-23 15:32'de başladı, 8 saat): `pwsh -File software/tests/soak.ps1 -Report`; bitince sonucu `research/measurements/` altına yaz
- Panel ve arama açık temada ve başka DPI ölçeklerinde denenmedi

## Sıradaki adımlar (sırayla)
1. Birkaç gün gerçek kullanım; eksikleri not et
2. Android cihaz denemesi; sonra imza anahtarı ve `release.yml`'e APK (Windows sürümüyle aynı yayına)
3. Marka tescili taraması (ilk yayından önce yapılmadı)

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
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
