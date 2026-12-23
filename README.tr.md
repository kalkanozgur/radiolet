# Radiolet
Windows tepsisi için küçücük bir internet radyosu. Tek küçük exe; kurulum ve ek çalışma ortamı gerekmez.

English: [README.md](README.md)

| Alan | Değer |
|---|---|
| Durum | Prototip |
| Modüller | software (Rust), research |
| Başlangıç | 2026-12-23 |

## Kullanım
- Tepsi simgesine sol tık: paneli açar (istasyonlar, şarkı, ses, arama, çıkış).
- Sağ tık: son istasyonu çalar veya durdurur.
- Simge: gri durdu, yeşil çalıyor, yeşil-turuncu yanıp sönme bağlanıyor.
- Arama [radio-browser.info](https://www.radio-browser.info) kullanır. Sonuca çift tıklayınca istasyon eklenir ve çalar.
- İstasyonlar `%APPDATA%\radiolet\stations.txt` dosyasında, her satırda bir `İsim | adres`. Kalem düğmesiyle düzenlenir, sıralanır, silinir.
- Her istasyon kendi ses düzeyini hatırlar.
- Şarkının yanındaki büyüteç şarkıyı seçilen serviste arar; bulunamadıysa tekrar basınca sıradaki serviste arar. Spotify, Apple Music veya Qobuz seçiliyse önce Deezer'ın açık kataloğuna şarkıyı sorar, yoksa YouTube'u açar.
- Dişli düğmesi ayarları açar: Windows ile başlat, açılınca çal, simge tıklamaları, şarkı bildirimi, tampon, şarkı arama servisi, hakkında. Satıra tıklayınca değer değişir. Ayarlar `%APPDATA%\radiolet\settings.txt` dosyasında durur.

## Klasör yapısı
```
radiolet/
├─ software/     Windows app (Rust): src, tests
├─ research/     notes, experiments, measurements
└─ docs/         requirements, rules, devlog, decisions
```

## Hızlı başlangıç
Windows'ta Rust (MSVC araçları) gerekir. `software/` içinde çalıştır:
- Derle: `cargo build --release`
- Test: `cargo test` (ağ testleri için `-- --include-ignored` ekle)
- Uçtan uca test: `software/tests/e2e.ps1` (kullanımı dosyanın başında)

## Yapay zeka ajanı devri
Son durum ve sıradaki adımlar `HANDOFF.md`'de, kurallar `AGENTS.md`'de.

## Lisans
[MIT](LICENSE)
