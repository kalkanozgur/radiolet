# Radiolet — proje kuralları
Az kaynakla çalışan internet radyosu: Windows tepsi uygulaması (`software/`), Android telefon ve TV uygulaması (`android/`), web uygulaması (`web/`), iOS (`ios/`).

Rol: senior yazılımcı; `research/` işlerinde araştırmacı-analist

## Önce oku
1. `HANDOFF.md` — son durum, sıradaki adımlar, "Dokunma" listesi
2. `docs/rules/common.md` — ortak kurallar (aynıları global `CLAUDE.md`'nde olan Claude Code atlar)
3. Dokunacağın modülün kuralı (aşağıda)

## Modül kuralları
@docs/rules/rust.md
@docs/rules/research.md

## Proje özel
- Hafiflik ana gereksinim: sınırlar `docs/requirements.md` > Kabul kriterleri. Sınırı aşan değişiklik ölçümle gelir.
- Bağımlılık: Windows'ta yalnız `windows` crate'i, Android'de yalnız Media3 (test için JUnit). Yenisi için sor.
- Android: arayüz Android'in kendi görünümleri; her ekran kumandayla da kullanılabilmeli (odak görünür, dokunma şart değil).
- Windows'ta `stations.txt` elle de düzenlenir: uygulama yalnız ilgili satıra dokunur (`stations::edit`), yorumlar ve diğer satırlar korunur.
- Ağdan gelen istasyon adı ve adresi güvenilmezdir; temizlikten geçer (`stations.rs`, `Stations.kt`).
- Derleme yolu uzunsa `link.exe` LNK1104 verir (260 karakter): `CARGO_TARGET_DIR` ile kısa yol kullan.

## Değişirse ne etkilenir
| Değişen | Birlikte güncelle |
|---|---|
| `README.md` | `README.tr.md` |
| Komut/kontrol numarası (`CMD_*`, `ID_*`), panel metni veya pencere sınıfı | `software/tests/e2e.ps1` |
| Varsayılan istasyonlar, istasyon satırı biçimi, şarkı adı ayrıştırma | `software/src/{stations,net}.rs` ve `android/.../{Stations,Net}.kt`, `ios/Radiolet/{Stations,IcyText}.swift` birlikte; testleri (e2e kendi haber kanallarını kullanır, müzik çalmaz) |
| `software/src/stations.rs` | `web/core` (aynı dosyayı derler): `web/build.sh`, `node --test web/app/*.test.mjs` |
| Paylaşım bağlantısının biçimi, uygulamayı açma (ADR-0012) | `web/app/logic.js`, `software/src/{share,link}.rs`, `android/.../Share.kt` ve bildirimdeki süzgeç, `ios/Radiolet/Share.swift` birlikte |
| Paylaşım kartının düzeni veya yanındaki yazı | `software/src/{card,share}.rs`, `web/app/{card,logic}.js`, `android/.../{ShareCard,Share}.kt`, `ios/Radiolet/{Pictures,Share}.swift` birlikte |
| Şarkı adı ayrıştırma, varsayılan istasyon sırası | `web/app/logic.js`, `player.js` |
| Kullanıcının gördüğü bir davranış (herhangi bir platform) | `docs/parity.md` satırı |
| Web'de düğme `id`'si, metni veya sayfası | `web/e2e.mjs` |
| Web dosyası eklenir/silinir | `web/app/sw.js` içindeki `SHELL` |
| Windows sürümü (`software/Cargo.toml`) | `Cargo.lock`, `CHANGELOG.md` başlığı, `v*` etiketi ("latest" olan tek yayın; `release.yml` yanına en yeni telefon APK'sını koyar, ADR-0013) |
| Web sürümü (`web/app/index.html` Hakkında satırı) | `web/CHANGELOG.md` başlığı; etiketi yok, `main`e girince yayımlanır |
| iOS sürümü (`ios/project.yml` > `MARKETING_VERSION`) | `ios/CHANGELOG.md` başlığı; etiketi ve yayını yok, IPA `ios` iş akışının artifact'ı |
| iOS'ta düğme adı, metni veya sayfası | `ios/RadioletUITests/TourTests.swift`; metin iki dilde (`en.lproj`, `tr.lproj`) |
| iOS'a yalnız iPhone'da derlenen dosya eklenir/silinir | `ios/Package.swift` > `exclude` (kalanı Linux'ta derlenip denenir) |
| Yeni yayın türü | Windows güncelleyicisi "latest" sürümde `radiolet.exe` arar: başka platformun yayını "latest" yapılmaz |
| Telefon veya TV (`-Ptv`) sürümü (`android/app/build.gradle.kts`) | `android/CHANGELOG-phone.md` / `-tv.md` başlığı, `phone-v*` / `tv-v*` etiketi (ADR-0008, 0009); `versionCode` ortak artar, TV'ninki büyük kalır |
| Kullanıcıya anlatılacak yenilik ("Yenilikler ve kullanım" sayfası) | Android'de `guide_*` metinleri (`values`, `values-tr` ve `-television` karşılıkları, satır sayıları eşit) ve `GuideActivity.EDITION` (artarsa sayfa bir kez açılır). Web'de `index.html` > `guide`, `i18n.js`, `app.js` > `GUIDE`; Windows'ta `lang.rs` > `GUIDE_LINES`, `settings.rs` > `GUIDE`; iOS'ta `guide_how.*` metinleri ve `GuideView.edition` |
| TV ana ekranı (`layout-television/main.xml`, `remoteKey`) | `android/smoke.sh` |
| TV ana ekran satırı (`HomeRow.kt`: istek adları, `RowActivity`, `RowPictures`) | `RadioService.onStartCommand`, `AndroidManifest.xml` izinleri |
| Bellek/boyut sonucu | `research/measurements/`, `docs/requirements.md` |
| Dışarı giden istek, cihazda veya Drive'da saklanan veri | `web/app/privacy.html` (TR ve EN, tarihi), README'lerin ağ bölümü |

## Oturum sonu
`HANDOFF.md`'yi güncelle, devlog'a ekle. Eksik bilgiyi varsayma, sor.
