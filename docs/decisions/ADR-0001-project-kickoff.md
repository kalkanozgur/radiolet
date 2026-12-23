# ADR-0001: Proje başlangıcı
- Tarih: 2026-12-23
- Durum: Kabul
## Bağlam
Traydio 2.3.1 (.NET 11, WinUI 3, LibVLC) aynı işi 141 MB kurulum ve 269 MB özel bellekle yapıyor. Hafif bir karşılığı isteniyor; Android ve iOS sonra düşünülüyor.
## Karar
- Ad: Radiolet. Gerekçe: `research/notes/2026-12-23_app-name-scan.md`.
- Modüller: software (Rust), research.
- Windows sürümü Rust + Win32; sesi Windows'un kendi medya motoru (`Windows.Media.Playback.MediaPlayer`) çalar. Tek bağımlılık `windows` crate'i.
## Sonuçlar
- (+) Tek küçük exe, ek kurulum yok, düşük bellek.
- (−) Arayüz ve ses kodu yalnız Windows'ta çalışır; mobilde yeniden yazılır. Taşınabilir kısım: istasyon dosyası biçimi, şarkı adı ayrıştırma, arama mantığı.
- (−) Desteklenen yayın türü Windows'un çözücüleriyle sınırlı.
- Açık: mobil teknoloji seçimi ayrı ADR ister.
