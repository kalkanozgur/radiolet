# ADR-0005: Web sürümü (bağımsız PWA, liste mantığı Rust'tan WASM'a)

- **Durum:** Kabul — 2026-12-26
- **Bağlam:** Windows uygulamasıyla uyumlu, hafif, tam ekran olabilen, arka planda çalan bir web sürümü isteniyor. Sunucu yok. Konseye soruldu (2 Claude Sonnet + 1 Gemini Helium).
- **Karar:**
  - Çerçevesiz PWA; arayüz ve ses düz JS (`<audio>`, Media Session). Dış bağımlılık yok.
  - Karma: istasyon listesi ayrıştırma, temizlik ve düzenleme (`stations.rs`) `wasm32-unknown-unknown`'a derlenir; `wasm-bindgen` yok, köprü elle. Deneme sayfası sonrası.
  - İlk sürümde proxy yok. Şarkı adı: StreamTheWorld'de Triton `nowplaying`, izin veren yayınlarda ICY, diğerlerinde istasyon adı. Ses hiçbir zaman proxy'den geçmez.
  - Barındırma adayı GitHub Pages; yayımlama ayrıca onay ister.
- **Seçenekler:** Yalnız JS (liste mantığı dördüncü kez yazılır); her şey Rust (köprü büyür, kazanç yok); elle WAT (bakımı zor); şarkı adı için Cloudflare Worker (sunucu; ihtiyaç ölçülürse).
- **Sonuçlar:** (+) Windows ile aynı liste kodu ve testleri. (−) Derleme adımı ve JS köprüsü. (−) Şarkı adı her istasyonda yok; tepsi, Windows ile başlat, tampon ayarı yok; `stations.txt` elle içe/dışa aktarılır.
