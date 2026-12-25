# HANDOFF — Radiolet
**Güncelleme:** 2026-12-25 22:50 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Windows sürümü v0.1.0 olarak yayımlandı. Android uygulaması (telefon + TV) telefonda (Galaxy M21, Android 12) ve TV'de (Vestel, Android 14) çalışıyor; `main`'de, yayımlanmadı. iOS başlamadı.

## Son yapılanlar
- Windows: şarkı kartı üstte, kayan ad (`marquee.rs`), medya kartında şarkı, geçmişte büyüteç, toast bildirimi (`popup.rs`), simgeyi saatin yanına koyma (`tray.rs`); yayında yok
- Windows (yayında yok, sonraki sürüme girecek): dalga animasyonlu simge, açık tema, dil ayarı (`lang.rs`), dinleme geçmişi (`history.rs`), servis sırası
- Windows (yayında yok): tek satır başlık, "Sana göre" / "Popüler" önerileri (`suggest.rs`), canlı arama (`search.rs`), önceki/sonraki ve medya tuşu
- Android uygulaması (`android/`), kararlar ADR-0002'de
- GitHub'dan güncelleme (`update.rs`), yayın iş akışı (`.github/workflows/release.yml`)
- Temel parçalar: okuyucu ve tampon `stream.rs`, panel `panel.rs`, ayarlar `settings.rs`, liste düzenleme `edit.rs`, testler + `software/tests/e2e.ps1`

## Açık sorun / blokaj
- Yok

## Açık sorular
- iOS: Mac yok; derleme (macOS CI) ve iPhone'a imzalı kurulum nasıl olacak?
- Android imza anahtarı nerede duracak? Kaybolursa güncelleme yayımlanamaz

## Yapılacaklar
- Todoist'teki 4 istek `claude/art-and-logos` dalında uygulandı (kapak, büyüteç, logo, tarz/yıl); denenince kapatılacak, radiolet#27 ile birleşti; panel konumu düzeltildi (kullanıcı denedi); favoriler ve bildirimde ara/+ düğmeleri (PR ile birleşti, kullanıcı denedi)
- Android: Windows yenilikleri birleşti, M21'e kuruldu; gözle doğrulanacak: açık geçmişin yenilenmesi, kartta logo, Spotify araması; TV denenecek, bellek ölçülecek
- Gözle bakılacaklar: koyu açılır menüler, tepside bağlanma animasyonu, Windows medya kartı, toast tıklaması ve düğmesi, simgenin ilk çalıştırmada görünmesi, animasyon kapalıyken ad ipucu, gri simgenin açık görev çubuğunda görünüşü
- Yeni diller ve çeviri ayrıca yürütülecek (`software/src/lang.rs`)
- Android'i Mi Stick'te dene; TV'de kalanlar: afiş, gerçek kumandada kanal +/−, sesi duyarak kontrol
- Telefonda kalanlar: Bluetooth kulaklık, görüşme sırasında susma, uyku zamanlayıcısı, şarkı kopyalama, TalkBack, büyük yazı, 30 dk sonra durma
- Virgin Radio'nun varsayılan adresi (`29103...`) 2026-12-24'te 503 verdi: `stations.rs`, `Stations.kt` ve `net.rs` testinde birlikte değiştir (aday, uygulamada denenmedi: `http://playerservices.streamtheworld.com/api/livestream-redirect/VIRGIN_RADIO_SC`); sonra `e2e.ps1`
- Uzun süre ölçümü bitti ama radyo yalnız 1 sa 46 dk çaldı (en çok 11,7 MB, işlemci ~%2, çökme yok): `soak.ps1` yalnız çalan dakikaları saysın, sonra yinele
- Başka DPI ölçekleri denenmedi; arama ve düzenleme sayfaları açık temada gözle bakılmadı

## Sıradaki adımlar (sırayla)
1. Birkaç gün gerçek kullanım; eksikleri not et
2. Önerileri birkaç gün gerçek dinlemeyle dene, alakasız çıkanları not et (eşikler `suggest.rs` > `allowed`)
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
