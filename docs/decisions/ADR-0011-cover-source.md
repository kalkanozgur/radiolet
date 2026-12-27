# ADR-0011 — Şarkı kapağı, tür ve yıl Deezer yerine MusicBrainz ve Cover Art Archive'dan

- **Durum** Kabul (kullanıcı kararı, 2026-12-27); Android telefon ve TV. Windows (Deezer) ve web (iTunes) sırada.
- **Neden** [Deezer'ın koşulları](https://developers.deezer.com/termsofuse) kapağı cihazda saklamayı ve başka görselle birleştirmeyi yasaklıyor; biz geçmiş için saklıyor, paylaşım resmine (ADR-0010) koyuyoruz. Ayrıca aradığını bulamayınca başka şarkı döndürüyor.
- **Karar**
  - Şarkı MusicBrainz'de aranır: adın tamamı, sanatçının da sözcükleri tutmalı; "Şarkı - Sanatçı" sırası da denenir. Sanatçının kendi resmî, en eski albümünün kapağı Cover Art Archive'dan alınır (ilk 100 kayda bakılır, en çok 3 albüm denenir). Yıl kaydın ilk çıkışı, tür sanatçıya en çok verilen tür.
  - MusicBrainz'e saniyede en çok bir soru gider (`askBrainz`; kapak, sanatçı türleri ve arama aynı sırayı bekler). Doluysa (503) şarkı değişmedikçe 12 kez denenir.
  - Kapak gelene kadar istasyonun logosu durur. Bulunan kapak 250 piksel saklanır; şarkı yeniden çalınca ağa çıkılmaz, paylaşım da onu kullanır.
- **Sonuçları** 73 şarkıda 64 kapak (Deezer 67), yanlış sanatçı yok; ama kapak kabaca 4–15 sn'de gelir ([ölçüm](../../research/measurements/2026-12-27_cover-sources.md)). Kapağın hakkı plak şirketinde kalır, risk azalır ama bitmez. MusicBrainz yalnız ticari olmayan kullanımda ücretsizdir; uygulama para kazanırsa yeniden bakılır.
- **Kalan** Şarkıya dokununca "dükkânda var mı" sorusu hâlâ Deezer'a gider (`isReleased`; resim almaz, bir şey saklamaz). Eski sürümün sakladığı küçük Deezer kapakları, şarkı geçmişten ve favorilerden çıkana veya yenisi bulunana kadar satırlarda kalır.
