# ADR-0008 — Her platformun kendi sürümü

- **Durum** Kabul (kullanıcı, 2026-12-27). İlk ayrı sürüm Android TV 0.3.1; ortak bir köprü sürüm çıkmaz.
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
- **TV 0.3.1** `tv-v0.3.1`, "latest" yapılmadan çıkar; "latest" 0.3.0 kalır, davet bağlantıları ve öbür platformlar etkilenmez. Kurulu TV 0.3.0'lar bunu göremez: 0.3.1 bir kez elle kurulur (aynı paket adı ve anahtar, liste kalır), sonrası uygulama içinden gelir.
- **Telefon, Windows, web** Ayrı ele alınır; bugünkü güncelleyicileri şimdilik değişmez. İkisinin ilk ayrı sürümünde kurulu 0.3.0'ların onu "latest" üzerinden nasıl göreceği o zaman kararlaştırılır.
- **Elenen** Köprü sürüm (0.3.1'i herkese çıkarmak): kullanıcı 0.3.1'i yalnız TV için istedi. Ayrı depolar: ortak kod (`stations.rs` web'de de derlenir) ve testler kopyalanır.
