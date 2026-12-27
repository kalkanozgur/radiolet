# ADR-0010 — Paylaşımda kapak, şarkı ve istasyon adı

- **Durum** Kabul (kullanıcı isteği, 2026-12-27); Android telefon. ADR-0006 ve 0007'nin bağlantısı aynen kalır.
- **İstek** Sohbette bağlantının önizlemesinde şarkının kapağı (yoksa istasyonun resmi), şarkı ve sanatçı, istasyon adı görünsün.
- **Engel** Önizlemeyi sohbet uygulaması bağlantının sayfasından okur. Adlar `#` işaretinden sonra durur ve sunucuya gitmez; GitHub Pages de her şarkıya ayrı sayfa üretemez. Bu yüzden bağlantının kendi önizlemesi her şarkıda aynıdır.
- **Karar** Uygulama önizlemeyi kendi çizer: 800×420 resim (solda kapak veya logo, sağda şarkı, sanatçı, istasyon) ve altında adlarla bağlantı. Sunucu, yeni bağımlılık ve yeni izin yok; `SharePictures` resmi yalnız seçilen uygulamaya açar, bir gün sonra siler.
- **Sonuçları** Resim almayan uygulamalar listede çıkmaz ("Bağlantıyı kopyala" onlar için). SMS uygulaması resmi MMS olarak gönderir, ücretli olabilir. Bazı uygulamalar resmin yanındaki yazıyı atabilir; adlar bu yüzden resmin içinde de yazar.
- **Elenen (şimdilik)** Küçük bir sunucu (ör. Cloudflare Worker) her bağlantıya gerçek önizleme verir. Ama paylaşılan şarkının adı o sunucuya gider, adres değişir ve ayakta tutulacak bir hizmet doğar. İstenirse yeni ADR.
