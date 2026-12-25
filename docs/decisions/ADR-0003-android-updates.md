# ADR-0003: Android güncellemesi GitHub sürümlerinden

- **Durum:** Kabul — 2026-12-25
- **Bağlam:** Demo arkadaşlara dağıtılacak; mağaza yok. Telefon ve TV'de güncelleme gerekiyor.
- **Karar:** Uygulama "latest" sürümdeki `radiolet.apk`'yı indirir, GitHub'ın verdiği SHA-256 ile doğrular, `PackageInstaller` ile kurar (`REQUEST_INSTALL_PACKAGES`). APK tek bir anahtarla (`radiolet` takma adı) CI'da imzalanır; anahtar depo gizlilerinde ve sahibinin yedeğinde durur.
- **Seçenekler:** Tarayıcıda indirme (TV'de tarayıcı çoğunlukla yok); Obtainium (arkadaşlara ikinci uygulama); Play Store (süre ve hesap).
- **Sonuçlar:** Anahtar kaybolursa kurulu uygulamalar güncellenemez. Play Store'a çıkılırsa bu izin ve güncelleyici kaldırılmalı.
