# ADR-0006 — Şarkı ve istasyon paylaşımı

- **Durum** Kabul, 2026-12-27. Web aşaması uygulandı.
- **Karar** Tek HTTPS bağlantısı kullanılır. İstemci kurulu değilse aynı adres web önizlemesini açar. Ayrı bir radiolet:// protokolü kullanılmaz.
- **Biçim** Kurulum köküne `#song=Sanatçı+-+Şarkı` veya `#station=Radyo+Adı` eklenir. Değerler URLSearchParams ile kodlanır. Örnek `https://example.org/radiolet/?web=1#station=Radyo+Ad%C4%B1`. Yerel geliştirmede HTTP yalnızca geri döngü adreslerinde desteklenir.
- **Gizlilik** Parça veya istasyon adı URL'nin # bölümünde kalır. Sunucuya istekle gitmez, bağlantıyı alan kişi görebilir. Akış adresi, geçmiş, oturum bilgisi ve önceki sorgu parametreleri aktarılmaz.
- **Alıcı** Kullanıcı onayından önce oynatma, arama ve listeye ekleme yapılmaz. Şarkı seçili müzik servisinde aranır. İstasyon adı yerel listede tek kayıtla eşleşiyorsa Çal sunulur. Aksi halde adla dizin araması sunulur. Aynı adlı istasyonlarda aynı yayın garanti edilmez.
- **Cihaz aşaması** Alan adı, uygulama kimlikleri ve ilişkilendirme dosyaları doğrulanmadan yerel uygulama açma etkinleştirilmez. `web=1` her platformda tarayıcıda kalmalı. Kurulu, kurulu değil ve yalnız web durumları cihazlarda ayrı denenmeli.
