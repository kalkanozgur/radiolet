# Eşitlik tablosu

Referans Windows uygulamasıdır. Davranış değişen her PR bu tablonun satırını günceller.
Karar (2026-12-26): konsey (Claude Sonnet 5.6, Gemini Helium, ChatGPT `gpt-6-luna`; aynı metin, birbirini görmeden), denetleyen Claude Opus 5.6. ADR-0002 (ortak çekirdek yok) aynen geçerli: üç üye de yeniden açılmasını istemedi.

✓ var · ◐ platforma uyarlandı · ○ yapılacak · — yapılmayacak

| Windows davranışı | Android | Web | iOS |
|---|---|---|---|
| Next önceliği ve tür tercihleri | ✓ Ayarlar > Öneriler ve Akıllı Next | ✓ Akıllı, Sanatçı, Tarz ve Tercihlerim | ✓ Ayarlar > Keşif |
| "Sevdiğin tarzlar": 24 tarz, en çok altısı, öneri sekmesinden seçim, dinleme kaydı gerekmez | ✓ (TV: yalnız ayarlardan) | ✓ | ✓ |
| Sağ tık (veya menü tuşu) istasyonun ve şarkının [paylaşım bağlantısını](decisions/ADR-0007-share-links-on-devices.md) kopyalar; gelen bağlantıyı tarayıcı [uygulamaya verir](decisions/ADR-0012-links-open-the-app.md), sorup açar | ◐ Paylaş menüsü; gelen bağlantı uygulamada açılır (TV: yalnız açar) | ✓ Kopyalar, paylaşır, uygulamaya verir, yoksa kendi açar | ◐ Paylaş menüsü; `radiolet:` bağlantısını açar. `https://` bağlantısı tarayıcıda kalır: uygulamaya vermek ücretli Apple üyeliği ister |
| Favorilerden özel Spotify listesi | ◐ Favorileri web uygulamasına aktarır (TV: yok) | ✓ [Kurulum ve test](spotify.md) (TV: yok) | ◐ Favorileri web uygulamasına aktarır |
| Yerel sanatçı ve tür profili | ✓ | ✓ [Keşif kuralları](discovery.md) | ✓ |
| Tek aramada istasyon, tür ve sanatçı | ✓ Enter ile; aynı ayarla kapanır | ✓ Enter ile otomatik keşif, ülke filtresi korunur; iTunes ve MusicBrainz "Kapak, şarkı ve sanatçı bilgisi" ayarıyla kapanır | ✓ klavyenin ara tuşuyla; aynı ayarla kapanır |
| Keşfet ve isteğe bağlı Akıllı Next | ✓ Ana ekrandaki şimşek düğmesi açıp kapatır (TV’de `↑` menüsü). Windows’ta tepsi ve kulaklık, Android’de bildirim, kulaklık ve kumandada da | ✓ Öneri izni gerekir. Next varsayılan olarak listedeki sırayı izler, öneri çıkmazsa da ona döner. Keşif son seçimleri ve hızlı geçişleri geçici olarak geri plana alır. Her beşinci seçimde farklı bir tür arar. | ✓ kilit ekranında ve kulaklıkta da |
| Aramada dokunma dinler, `+` ekler, sayfa açık kalır | ✓ (TV: OK'e uzun bas) | ✓ (`+` TV’de sağ ok ile) | ✓ |
| Kumandayla tek tuş: `←` `→` istasyon, OK dur/çal, `↑` menü, `↓` istasyonlar; `←`, `→` ile geçileni geri alır (Windows'ta yok) | ✓ yalnız TV | — | — |
| Listede olmayan istasyon çalarken "Beğendim, ekle" ana ekranda | ✓ | ✓ | ✓ |
| "Beğenmedim, geç": istasyon bir daha önerilmez, ayarlardan geri alınır | ✓ (TV: yok) | ✓ (TV: yok) | ✓ |
| Paylaşılan şeyin [kapaklı resmi](decisions/ADR-0010-share-card.md), adları ve bağlantısı: sağ tık menüsünden panoya | ✓ Paylaş; kalbe basılı tutunca da (TV: yok) | ✓ Paylaş penceresinde: gönder veya kopyala | ✓ Paylaş; kalbe basılı tutunca da |
| Listeyi dosyaya kaydetme ve dosyadan açma | ✓ (TV: yok) | ✓ | ✓ |
| İstasyon grupları ve Favoriler'in yanında şarkı listeleri ([biçim](data-format.md)) | ✓ | ✓ | — |
| "Yenilikler ve kullanım" sayfası, sürüm başına bir kez açılır | ✓ | ✓ | ◐ yalnız kullanım, bir kez açılır |
| Yazarken arama, tek harfte beklemek | ✓ | ✓ | ✓ |
| Ülke süzgeci: Tümü / ülke | ✓ | ✓ | ✓ |
| Sonuç sayısı, önerinin nedeni | ✓ | ✓ | ✓ |
| Bekleme: eski sonuç solar, 3 sn, 15 sn'de vazgeçme | ✓ | ✓ | ✓ |
| Sonuç satırında ülke rozeti ve çalan vurgusu | ✓ | ✓ | ✓ |
| ♪: şarkı adı gönderdiği dinlerken öğrenilen istasyon | ✓ | ◐ yalnız adı okunabilenler | ✓ |
| Öneriler izinle açılır | ✓ (kullananlarda açık kalır) | ✓ (kullananlarda açık kalır) | ✓ |
| Öneriler: Sana göre, Benzeri, Başka ülkeden, Günün sürprizi; her gün değişir ([kurallar](discovery.md#çeşitlilik)), adaylar 6 saat saklanır | ✓ | ✓ | ✓ (uygulama kapanınca unutulur) |
| Sanatçı türü (MusicBrainz), başta kapalı | ✓ | ✓ geçmişteki şarkıların türünden, ayrıca sorulmaz | ✓ |
| Dükkânda yoksa YouTube'da arama | ✓ | — Deezer tarayıcıya izin vermiyor | ✓ |
| Geçmişte bir şarkı bir kez (eski kopya kalkar) | ✓ | ✓ | ✓ |
| Geçmiş yalnız ayarlardan, onayla silinir | ✓ | ✓ | — |
| Google ile eşitleme: favoriler, listeler, ayrı izinle geçmiş ([ADR-0015](decisions/ADR-0015-sync-through-the-users-drive.md)) | ✓ ekrandaki kodla | ✓ bir saatte bir yeniden giriş | — |
| Aynı ağdaki cihazları yönetme ([ADR-0018](decisions/ADR-0018-control-messages.md)) | ✓ kendi sayfası, simge başlıkta (TV yalnız yönetilir) | — (tarayıcı cihaz bulamaz) | — |
| Radyonun son çaldığı şarkılar ([kaynaklar](../research/notes/2027-01-01_station-song-lists.md)) | ✓ | ✓ Radyo Eksen'de liste yerine bağlantı | — |
| Geçmişte şarkı kapağı ([kaynak](decisions/ADR-0011-cover-source.md)) | ✓ | ✓ (yalnız adresi tutulur) | ✓ |
| Ses dengesi ve istasyon başına ince ayar ([ADR-0017](decisions/ADR-0017-loudness.md)) | ✓ | ✓ yalnız izin veren yayınlarda; iPhone'da yok | — |
| İstasyon başına ses | — cihazın ses tuşları | ✓ denge kapalıyken | — |
| Tek hareketle sessiz | ✓ yalnız TV (OK'e uzun bas) | — | — |
| Tampon seçimi | ✓ 0,5–8 sn, varsayılan 3 | — tarayıcı ayarlıyor | — |
| Grubu kapatıp açma, yerini değiştirme (Windows'ta yok) | ✓ (TV: yalnız yeri) | ✓ | — |
| Geçmiş'te listeler arasında yana kaydırma (Windows'ta yok) | ✓ (TV: yok) | ✓ dokunmatikte | — |
| Mobil veri sayacı ve uyarısı (Windows'ta yok) | ✓ (TV: yok) | — tarayıcı ölçtürmez | — |
| Ayarlar ve Hakkında sayfası | ✓ altı bölüm (TV: tek sayfa; Hakkında "i" ile) | ✓ (Hakkında "i" ile); ayrıca bildirim, tam ekran | ✓ |
| TV'nin ana ekranında önceki, çal/durdur, sonraki ve istasyonlar | ✓ yalnız Android TV (8.0+) | — | — |
| Hakkında'da bu sürümün indirme bağlantısını paylaşma | ✓ (Windows: panoya; TV: yok) | ◐ uygulamanın adresi, sürüm sayfası yok (TV: yok) | ◐ uygulamanın adresi, sürüm sayfası yok |
| Hakkında'da "Hata bildir veya öner" (Google formu; platform, sürüm ve cihaz modeli yazılı gelir) | ✓ (TV: QR kod) | ✓ | ✓ (forma "Web / iPhone" diye yazılır) |
| Hakkında'da "Gizlilik politikası" (`web/app/privacy.html`, TR + EN) | ✓ (TV: QR kod) | ✓ | — (sonraki iOS sürümünde) |
| Tema ve dil seçimi | ✓ | ✓ | — sistemi izler |
| Koyu tema gri, tam siyah ayrı "AMOLED" seçeneği | ◐ koyu tema siyah (kullanıcı kararı) | ✓ | — sistemi izler |
| Yeni sürüm bildirimini kapatma | ✓ | — | — |
| Şarkı bildirimi | ◐ medya bildirimi (+ favori) | ✓ | ◐ kilit ekranı, kapakla |
| Yeniden bağlanma, uyku zamanlayıcısı | ✓ | ✓ | ✓ |
| Çalan kartında şarkı kapağı | ✓ | ✓ | ✓ |
| Çalan şarkıya dokun: serviste aç (Android'de basılı tut: kopyala) | ✓ (TV: yok) | ✓ (TV: yok) | ✓ |
| Şarkı favorisi kalp simgesi | ✓ | ✓ | ✓ |
| Adresle istasyon ekleme | ✓ arama sayfasında | ✓ arama sayfasında | ✓ arama sayfasında |
| Tepsi tıklamaları, Windows ile başlat | — | — | — |

iOS sütunu 0.3.1'dir: simülatörde denendi, gerçek iPhone'da henüz denenmedi.
