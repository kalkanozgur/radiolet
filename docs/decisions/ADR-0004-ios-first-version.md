# ADR-0004: iPhone ilk sürümü (SwiftUI + AVPlayer, Sideloadly)

- **Durum:** Kabul — 2026-12-25
- **Bağlam:** Arkadaşa iPhone'da hemen kurulacak. Mac yok; Apple Developer üyeliği yok (99 USD/yıl, seçilmedi). Hafiflik ana gereksinim; bağımlılık yok.
- **Karar:**
  - SwiftUI + AVPlayer, dış Swift paketi yok. Varsayılan istasyonlar ve ağ kuralları Android ile aynı (`Stations.kt`, `Net.kt`).
  - Arka plan: `UIBackgroundModes: audio`; kilit ekranı için `MPNowPlayingInfoCenter` ve `MPRemoteCommandCenter` (çal/durdur, sonraki/önceki istasyon).
  - ICY şarkı adı ikinci bir bağlantıyla okunur (`Icy-MetaData: 1`); Android'deki gibi `StreamTitle` UTF-8, yoksa Windows-1254. "İstasyon adı şarkı değildir" kuralı aynı.
  - Proje dosyası XcodeGen (`ios/project.yml`) ile üretilir; `.xcodeproj` depoya girmez. XcodeGen yalnız derleme aracı, uygulamaya girmez.
  - CI (`.github/workflows/ios.yml`, macOS runner): simülatörde birim testleri, sonra imzasız `radiolet.ipa` artifact'ı. Sideloadly IPA'yı kullanıcının Apple kimliğiyle yeniden imzalar.
  - `NSAllowsArbitraryLoads`: radyo yayınlarının çoğu `http://`. Uygulama App Store'a çıkmadığı için ATS istisnası kabul edildi.
- **Seçenekler:** TestFlight (ücretli); Mac kiralamak (ücretli); Flutter/React Native (bağımlılık ve boyut); Sideloadly + imzasız IPA (seçildi).
- **Sonuçlar:** Sideloadly kurulumu 7 günde bir yenilenir. Apple kimliği parolası kullanıcıda kalır. Uygulama ikonu bu sürümde yok. Gerçek cihazda arka plan davranışı henüz doğrulanmadı. Sürüm dosyası Android ile aynı sürüm numarasını taşır (0.2.1).
