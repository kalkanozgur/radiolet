# ADR-0013 — Windows `v*` etiketinde ve "latest"te kalır

- **Durum** Kabul (kullanıcı, 2026-12-28; `v0.3.1` etiketi 8 saatlik ölçüm temiz bitince). ADR-0008'in açık bıraktığı soruyu Windows için yanıtlar, oradaki `windows-vX.Y.Z` adının yerine geçer.
- **Karar** Windows sürümünün etiketi `vX.Y.Z` kalır ve yalnız o "latest" yapılır. Numarası ve notları yine kendisinindir (`software/Cargo.toml`, kökteki `CHANGELOG.md`).
- **Neden** Kurulu 0.3.0 yalnız `releases/latest`e bakar ve `v` ile üç sayıdan başka etiketi sürüm saymaz (`update.rs` `numbers`): `windows-v0.3.1` onlara "güncel" görünürdü. Böyle kalınca herkes uygulamanın içinden günceller, güncelleyici değişmez, README bağlantısı da çalışır.
- **Yanındaki APK** Sürüme en yeni `phone-v*` sürümünün `radiolet.apk`'sı olduğu gibi eklenir (`release.yml` artık APK derlemez).
  - Eski davetlerdeki `latest/download/radiolet.apk` kırılmaz, en yeni telefon sürümünü verir.
  - Kurulu Android 0.3.0'lar yeniliği orada görür ve telefon sürümüne geçer; ADR-0009'daki elle kurulum gerekmez olur.
  - Bilinen sınır: 0.3.0 kullanan bir TV de telefon dosyasını alır. TV ekranı onun da içindedir ve çalışır, ama bundan sonra telefonun sürümlerini izler. TV'nin kendi sürümü üzerine kurulabilir (`versionCode`'u büyük).
- **Küçük sürümler** Uygulama kendiliğinden yalnız 0.4 veya 1.0 gibi sürümleri haber verir; 0.3.1, Hakkında'da sürüme tıklayınca görünür.
- **Elenen** `windows-v*` ve bir kez elle kurulum: kullanıcıya iş çıkarır, kazancı yalnız ad birliği. APK'sız "latest": eski davet bağlantıları 404 verir.
