# ADR-0016 — Diğer cihazlar aynı ağda doğrudan yönetilir

- **Durum** Kabul, yön (kullanıcı, 2027-01-01). Komut biçimi Aşama 7'de ayrı ADR ile kesinleşir.
- **Karar** Cihazlar mDNS ile bulunur, imzalı küçük HTTP komutlarıyla yönetilir: çal, durdur, istasyon, ses. Yalnız aynı hesaba girmiş cihazlar komut verebilir; girişsiz kullanımda port açılmaz.
- **Şimdiden konan koşullar** (konsey):
  - İmza anahtarı eşitleme dosyasında durmaz, "ilk yazan kazanır" ile seçilmez ve yenilenebilir.
  - Eski bir komut yeniden gönderilince çalışmamalı: her komutta tek kullanımlık sayı ve kısa süre sınırı.
- **Sınırlar** Web yönetilemez, yönetmesi de tarayıcıya bağlıdır. Android yalnız radyo servisi açıkken görünür. Windows güvenlik duvarı bir kez sorar.
- **Elenen** Kimliksiz keşif (ağdaki herkes yönetirdi); komutları sunucudan geçirmek.
