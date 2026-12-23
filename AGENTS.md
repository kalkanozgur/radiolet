# Radiolet — proje kuralları
Az kaynakla çalışan internet radyosu: şimdi Windows tepsi uygulaması, sonra Android ve iOS.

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
- Tek bağımlılık `windows` crate'i. Yenisi için sor.
- `stations.txt` elle de düzenlenir: uygulama yalnız ilgili satıra dokunur (`stations::edit`), yorumlar ve diğer satırlar korunur.
- Ağdan gelen istasyon adı ve adresi güvenilmezdir; `stations.rs` içindeki temizlikten geçer.
- Derleme yolu uzunsa `link.exe` LNK1104 verir (260 karakter): `CARGO_TARGET_DIR` ile kısa yol kullan.

## Değişirse ne etkilenir
| Değişen | Birlikte güncelle |
|---|---|
| `README.md` | `README.tr.md` |
| Komut/kontrol numarası (`CMD_*`, `ID_*`), panel metni veya pencere sınıfı | `software/tests/e2e.ps1` |
| Varsayılan istasyonlar | `stations.rs` testi (e2e kendi haber kanallarını kullanır, müzik çalmaz) |
| Sürüm (`software/Cargo.toml`) | `Cargo.lock`, `CHANGELOG.md` başlığı, `v*` etiketi |
| Bellek/boyut sonucu | `research/measurements/`, `docs/requirements.md` |

## Oturum sonu
`HANDOFF.md`'yi güncelle, devlog'a ekle. Eksik bilgiyi varsayma, sor.
