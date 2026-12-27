# ADR-0009 — Telefonun ilk ayrı sürümü elle kurulur

- **Durum** Kabul (kullanıcı, 2026-12-27). ADR-0008'in açık bıraktığı soruyu telefon için yanıtlar.
- **Karar** `phone-v0.3.1`, "latest" yapılmadan çıkar. Kurulu 0.3.0 telefonlar yeni sürümü kendileri göremez; `radiolet.apk` bir kez elle kurulur (aynı paket adı ve anahtar, istasyonlar kalır). Sonrası uygulamanın içinden gelir.
- **Neden** "latest"e yalnız telefon dosyası konursa Windows'un indirme bağlantısı ve güncelleyicisi bozulur. Windows ile birlikte çıkmak telefonu Windows'un testlerine bağlar. 0.3.0 `radiolet.apk` bizim denemelerimiz dahil 10 kez indirildi: elle kurulacak telefon az.
- **Güncelleyici** Telefon ve TV aynı yolu kullanır: sürüm listesinde kendi ön eki (`Update.kt` `RELEASE_TAG`). İki yayını tek iş akışı yapar (`release-android.yml`).
- **İndirme bağlantısı** `https://kalkanozgur.github.io/radiolet/radiolet.apk` her zaman en yeni telefon sürümüdür (TV'nin `tv.apk`'sı gibi). Eski davetlerdeki `releases/latest/download/radiolet.apk` 0.3.0 vermeye devam eder.
- **`versionCode`** Telefon 7, TV 8. TV'ninki büyük kalır: imzalı deneme sürümleri telefon numarasıyla derlenir ve TV'de de denenir; küçük numara üstüne kurulmaz.
- **Windows** `v*` iş akışı (`release.yml`) hâlâ APK da derler; Windows'un ilk ayrı sürümünde ayrılacak.
- **Elenen** Windows'la ortak 0.3.1: kendiliğinden gelirdi, ama Windows'un ikinci tam testini ve 8 saatlik ölçümünü beklerdi.
