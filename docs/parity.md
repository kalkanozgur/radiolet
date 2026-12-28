# Eşitlik tablosu

Referans Windows uygulamasıdır. Davranış değişen her PR bu tablonun satırını günceller.
Karar (2026-12-26): konsey (Claude Sonnet 5.6, Gemini Helium, ChatGPT `gpt-6-luna`; aynı metin, birbirini görmeden), denetleyen Claude Opus 5.6. ADR-0002 (ortak çekirdek yok) aynen geçerli: üç üye de yeniden açılmasını istemedi.

✓ var · ◐ platforma uyarlandı · ○ yapılacak · — yapılmayacak

| Windows davranışı | Android | Web | iOS |
|---|---|---|---|
| Next önceliği ve tür tercihleri | ✓ Ayarlar > Keşif | ✓ Akıllı, Sanatçı, Tarz ve Tercihlerim | ○ |
| "Sevdiğin tarzlar": 24 tarz, en çok altısı, öneri sekmesinden seçim, dinleme kaydı gerekmez | ✓ (TV: yalnız ayarlardan) | ✓ | ○ |
| Sağ tık (veya menü tuşu) istasyonun ve şarkının [paylaşım bağlantısını](decisions/ADR-0007-share-links-on-devices.md) kopyalar; gelen bağlantıyı tarayıcı [uygulamaya verir](decisions/ADR-0012-links-open-the-app.md), sorup açar | ◐ Paylaş menüsü; gelen bağlantı uygulamada açılır (TV: yalnız açar) | ✓ Kopyalar, paylaşır, uygulamaya verir, yoksa kendi açar | ○ |
| Favorilerden özel Spotify listesi | ◐ Favorileri web uygulamasına aktarır (TV: yok) | ✓ [Kurulum ve test](spotify.md) (TV: yok) | ○ |
| Yerel sanatçı ve tür profili | ✓ | ✓ [Keşif kuralları](discovery.md) | ○ |
| Tek aramada istasyon, tür ve sanatçı | ✓ Enter ile; aynı ayarla kapanır | ✓ Enter ile otomatik keşif, ülke filtresi korunur; iTunes ve MusicBrainz "Kapak, şarkı ve sanatçı bilgisi" ayarıyla kapanır | ○ |
| Keşfet ve isteğe bağlı Akıllı Next | ✓ Windows’ta tepsi ve kulaklık, Android’de bildirim, kulaklık ve kumandada da | ✓ Öneri izni gerekir. Next varsayılan olarak listedeki sırayı izler, öneri çıkmazsa da ona döner. Keşif son seçimleri ve hızlı geçişleri geçici olarak geri plana alır. Her beşinci seçimde farklı bir tür arar. | ○ |
| Aramada dokunma dinler, `+` ekler, sayfa açık kalır | ✓ (TV: OK'e uzun bas) | ✓ (`+` TV’de sağ ok ile) | ○ |
| Kumandayla tek tuş: `←` `→` istasyon, OK dur/çal, `↑` menü, `↓` istasyonlar; `←`, `→` ile geçileni geri alır (Windows'ta yok) | ✓ yalnız TV | — | — |
| Listede olmayan istasyon çalarken "Beğendim, ekle" ana ekranda | ✓ | ✓ | ○ |
| "Beğenmedim, geç": istasyon bir daha önerilmez, ayarlardan geri alınır | ✓ (TV: yok) | ✓ (TV: yok) | ○ |
| Paylaşılan şeyin [kapaklı resmi](decisions/ADR-0010-share-card.md), adları ve bağlantısı: sağ tık menüsünden panoya | ✓ Paylaş; kalbe basılı tutunca da (TV: yok) | ✓ Paylaş penceresinde: gönder veya kopyala | ○ |
| Listeyi dosyaya kaydetme ve dosyadan açma | ✓ (TV: yok) | ✓ | ○ |
| "Yenilikler ve kullanım" sayfası, sürüm başına bir kez açılır | ✓ | ✓ | ○ |
| Yazarken arama, tek harfte beklemek | ✓ | ✓ | ○ |
| Ülke süzgeci: Tümü / ülke | ✓ | ✓ | ○ |
| Sonuç sayısı, önerinin nedeni | ✓ | ✓ | ○ |
| Bekleme: eski sonuç solar, 3 sn, 15 sn'de vazgeçme | ✓ | ✓ | ○ |
| Sonuç satırında ülke rozeti ve çalan vurgusu | ✓ | ✓ | ○ |
| ♪: şarkı adı gönderdiği dinlerken öğrenilen istasyon | ✓ | ◐ yalnız adı okunabilenler | ○ |
| Öneriler izinle açılır | ✓ (kullananlarda açık kalır) | ✓ (kullananlarda açık kalır) | ○ |
| Öneriler 6 saat saklanır; en çok 7, yurt içi ve dışı dengeli | ✓ | ✓ | ○ |
| Sanatçı türü (MusicBrainz), başta kapalı | ✓ | ◐ yalnız Enter ile aramada | — |
| Dükkânda yoksa YouTube'da arama | ✓ | — Deezer tarayıcıya izin vermiyor | ○ |
| Geçmişte bir şarkı bir kez (eski kopya kalkar) | ✓ | ✓ | ○ |
| Geçmişte şarkı kapağı ([kaynak](decisions/ADR-0011-cover-source.md)) | ✓ | ✓ (yalnız adresi tutulur) | ○ |
| İstasyon başına ses | — cihazın ses tuşları | ✓ | — |
| Tek hareketle sessiz | ✓ yalnız TV (OK'e uzun bas) | — | — |
| Tampon seçimi | — Media3 ayarlıyor | — tarayıcı ayarlıyor | — |
| Ayarlar ve Hakkında sayfası | ✓ (Hakkında "i" ile) | ✓ (Hakkında "i" ile); ayrıca bildirim, tam ekran | ○ |
| TV'nin ana ekranında önceki, çal/durdur, sonraki ve istasyonlar | ✓ yalnız Android TV (8.0+) | — | — |
| Hakkında'da bu sürümün indirme bağlantısını paylaşma | ✓ (Windows: panoya; TV: yok) | ◐ uygulamanın adresi, sürüm sayfası yok (TV: yok) | ○ |
| Hakkında'da "Hata bildir veya öner" (Google formu; platform, sürüm ve cihaz modeli yazılı gelir) | ✓ (TV: QR kod) | ✓ | ○ |
| Tema ve dil seçimi | ✓ | ✓ | — sistemi izler |
| Koyu tema gri, tam siyah ayrı "AMOLED" seçeneği | ◐ koyu tema siyah (kullanıcı kararı) | ✓ | — sistemi izler |
| Yeni sürüm bildirimini kapatma | ✓ | — | — |
| Şarkı bildirimi | ◐ medya bildirimi (+ favori) | ✓ | ◐ kilit ekranı |
| Yeniden bağlanma, uyku zamanlayıcısı | ✓ | ✓ | ◐ uyku yok |
| Çalan kartında şarkı kapağı | ✓ | ✓ | ○ |
| Çalan şarkıya dokun: serviste aç (Android'de basılı tut: kopyala) | ✓ (TV: yok) | ✓ (TV: yok) | ○ |
| Şarkı favorisi kalp simgesi | ✓ | ✓ | — |
| Adresle istasyon ekleme | ✓ arama sayfasında | ✓ arama sayfasında | ○ |
| Tepsi tıklamaları, Windows ile başlat | — | — | — |

iOS: CI yeniden açık (yalnız `ios/` değişince çalışır), gerçek iPhone'da henüz denenmedi. ○ satırlar kullanıcı seçtikçe eklenir.
