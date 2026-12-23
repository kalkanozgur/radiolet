# HANDOFF — Radiolet
**Güncelleme:** 2026-12-23 12:40 · **Güncelleyen:** Claude Code

## Durum (1-2 cümle)
Windows sürümü çalışıyor (prototip): çalma, arama, şarkı adı, yeniden bağlanma. Mobil sürüm başlamadı.

## Son yapılanlar
- İstasyon arama panel görünümüne geçti (`software/src/search.rs`)
- Traydio benzeri panel (`software/src/panel.rs`), bağlanıyor göstergesi, yeni tıklama düzeni
- İskelet, Windows uygulaması, birim testleri ve `software/tests/e2e.ps1`

## Açık sorun / blokaj
- Yok

## Açık sorular
- Liste düzenleme de panel içine alınsın mı? (şu an Not Defteri; "stations.txt baştan yazılmaz" kuralı değişir)
- Android ve iOS hangi teknolojiyle yapılacak? (ayrı ADR)

## Yapılacaklar
- Uzun süreli (saatlerce) bellek ölçümü
- Panel ve arama açık temada ve başka DPI ölçeklerinde denenmedi

## Sıradaki adımlar (sırayla)
1. Birkaç gün gerçek kullanım; eksikleri not et
2. Mobil teknoloji karşılaştırması → `research/notes/` + ADR-0002
3. Yayından önce marka tescili taraması

## Dokunma
- `docs/rules/` (kopya; kaynağı ai-skill deposunda)

## Kritik dosyalar
- `AGENTS.md` — kurallar
- `docs/requirements.md` — gereksinimler ve sınırlar

## Doğrulama
- CI (`.github/workflows/ci.yml`) biçim, clippy, birim testi ve derlemeyi dener; ağ testleri ve e2e yalnız yerelde
- `software/` içinde: `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`; ayrıca `software/tests/e2e.ps1` (sürerken test kopyasının tepsi simgesine tıklama; açık olan asıl Radiolet etkilenmez)

## Kısıtlar / kararlar
- Şarkı adı için 20 saniyede bir kısa ikinci bağlantı açılır; "ICY 200 OK" ile yanıt veren çok eski sunucular ve HLS yayınlarda ad gelmez
- `.pls` / `.m3u` liste adresleri değil, doğrudan yayın adresi gerekir (`.m3u8` çalışır)

---
## Geri dönüş (Claude Code'a döndüğünde)
> HANDOFF.md'yi oku. Aşağıdaki çıktı <Gemini/OpenCode>'den geldi. Uygulamadan önce mevcut kodla çelişkileri kontrol et, sonra uygula, devlog'a ekle, HANDOFF.md'yi güncelle.
