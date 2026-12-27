# ADR-0008 — Her platformun kendi sürümü

- **Durum** Ayırma kabul (kullanıcı, 2026-12-27). Geçiş yolu öneri, onay bekliyor.
- **Neden** Windows, Android telefon, Android TV ve web ayrı hızda büyüyor; birinin düzeltmesi hepsini bekletmesin, kimseye kendini ilgilendirmeyen güncelleme gitmesin.
- **Depo** Tek depo kalır. Telefon ve TV aynı koddan ve aynı paket adından çıkar; ayrılan kod değil, sürüm numarası, not ve yayındır.

| Platform | Etiket | Dosya | Yayın |
|---|---|---|---|
| Windows | `windows-vX.Y.Z` | `radiolet.exe` | onayla |
| Android telefon | `phone-vX.Y.Z` | `radiolet.apk` | onayla |
| Android TV | `tv-vX.Y.Z` | `radiolet-tv.apk` | onayla |
| Web | yok | — | `main`den kendiliğinden (bugünkü gibi), numarası kendisinin |

- **Numara ve notlar** Her platformun numarası ve CHANGELOG'u kendi klasöründe. Android `versionCode` telefon ve TV için ortak ve hep artar.
- **Güncelleyici** Uygulama sürüm listesinde yalnız kendi ön ekini arar (bugün: `releases/latest` ve dosya adı). Adres, SHA-256 ve imza denetimi aynı kalır.
- **Tuzak** Kurulu 0.3.0'lar yalnız `releases/latest`e bakar; etiketi `vX.Y.Z` biçiminde, içinde `radiolet.exe` / `radiolet.apk` bekler. Davet bağlantıları (`latest/download/…`) da oradan iner. Yalnız TV içeren bir "latest", telefonlara da gider ve Windows bağlantısını kırar.
- **Geçiş (öneri)** `v0.3.1` son ortak sürüm, yani köprüdür: asıl içeriği yeni TV ekranı; telefon ve Windows'ta yalnız yeni güncelleyici. Sonraki sürümler ayrı etiketle ve "latest" yapılmadan çıkar; `v0.3.1` "latest" kalır ki geç kalanlar köprüden geçsin. Köprü yayınlanınca davet bağlantıları web'deki bir indirme sayfasına taşınır.
- **Elenen** Ayrı depolar: ortak kod (`stations.rs` web'de de derlenir) ve testler kopyalanır. Köprüsüz ayırma: 0.3.0 kullanıcıları güncelleme alamaz.
