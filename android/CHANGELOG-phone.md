# Changelog — Android telefon
Etiket `phone-vX.Y.Z` (ADR-0008, ADR-0009). 0.3.0 ve öncesi: kökteki `CHANGELOG.md`.

## [0.3.1] - {{yayın tarihi}}
- "Sevdiğin tarzlar". Arama sayfasının Önerilen sekmesinde 24 tarzdan en çok altısı seçilir (caz, türkü, arabesk, metal…); seçilen her tarzdan en az bir istasyon önerilir (uygun istasyon varsa), Keşfet de onlara göre çalar; dinleme kaydını açmak gerekmez. Önce 6 tarz vardı ve yalnız ayarlardaydı.
- Ayarlar > Hakkında > "Hata bildir veya öner": formu tarayıcıda açar; sürüm ve telefon modeli yazılı gelir. Göndermek sana kalır, uygulama kendisi bir şey göndermez.
- Gizlilik: adresinde parola veya anahtar olan ya da ev ağındaki istasyonun adresi, türü ve logosu aranırken dışarı gönderilmez; yalnız adıyla sorulur.
- Telefonun artık kendi sürümleri var; uygulama yalnız onları önerir. 0.3.0 ve öncesi bu sürümü kendisi göremez: `radiolet.apk` bir kez elle kurulur, istasyonlar ve favoriler kalır.
