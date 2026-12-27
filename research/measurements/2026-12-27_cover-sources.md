# Şarkı kapağı: Deezer yerine MusicBrainz + Cover Art Archive

- **Hipotez:** Kullanım koşulları daha uygun bir kaynak, Deezer kadar çok şarkıya doğru kapak bulur.
- **Düzenek:** 2026-12-27 21:57–21:59, bu bilgisayardan, 73 şarkı: 7 SomaFM kanalının çaldığı 53 (`soma`; aynı günkü 63'lük ölçümden, listede kalanlar) + elle seçilmiş 20 Türkçe şarkı (`tr`). Deezer: Android'deki kural (`fits`). MusicBrainz: `ws/2/recording`, 5 şarkı bir soruda, bulunamayan tek tek; şarkı adının tamamı ve sanatçı tutmalı; resmî albüm derlemeden önce gelir. Kapak: `release-group/<id>/front-250`, en çok 3 deneme. Eşleşen adlar CSV'de, hepsi tek tek okundu.

| | Cover Art Archive | Deezer |
|---|---|---|
| Kapak bulunan | 64 / 73 (Türkçe 19 / 20) | 67 / 73 (Türkçe 20 / 20) |
| Başka sanatçının kapağı | 0 | 1 (The The → Infected Mushroom) |
| Yalnız bu kaynakta | 2 | 5 |
| Aramanın cevabı (ortanca) | 0,4 sn, ama 104 isteğin 83'ü geri çevrildi (503) | 0,35 sn |
| Kapağın inmesi (ortanca / %90) | 2,3 / 3,3 sn | ölçülmedi |

- **Geri çevrilme:** İstekler saniyede birden seyrekti; 503'ler `X-RateLimit-Zone: global` ve `search` diyor, yani servisin geneli dolu. Cevap 1–9 denemede geldi (ortanca 6). Saniyede bir denemeyle kapak kabaca 4–15 sn'de gelir (ortanca 9).
- **Gevşek kural yetmez:** Deezer için yeten "sanatçıdan ve addan birer sözcük" kuralı MusicBrainz'de yanlış sanatçı veriyor (Athena → Athena Ensemble, Işın Karaca → Kâni Karaca).
- **Tür ve yıl:** 712 kaydın 685'inde yıl var, 81'inde etiket. Yıl Deezer'ın yerini tutar, tür tutmaz.
- **Çok ünlü şarkılar:** İlk 25 sonuç asıl albümü içermeyebiliyor (Queen – Don't Stop Me Now bir derlemenin kapağını aldı). 100 sonuçla 6 ünlü şarkının 6'sında asıl albüm geldi (Jazz, Nevermind, Hunting High and Low, Hotel California, Thriller, Karma). Cevap en büyüğünde 1,4 MB, ağdan sıkıştırılmış 0,2 MB geçer.
- **Koşullar (düz okuma, hukukî görüş değil):**
  - [Deezer](https://developers.deezer.com/termsofuse): onaylı başvuru ve özel, ticari olmayan kullanım; kapağı cihazda saklamak ve başka görselle birleştirmek yasak.
  - [iTunes Search](https://performance-partners.apple.com/search-api) (web'de kullanılan): görsel yalnız mağaza içeriğini tanıtmak için.
  - [Cover Art Archive](https://musicbrainz.org/doc/Cover_Art_Archive): saklama ve birleştirme yasağı yok, istek sınırı yok; "kendi sorumluluğunuzda kullanın" diyor, resmin hakkı plak şirketinde kalır.
  - [MusicBrainz API](https://musicbrainz.org/doc/MusicBrainz_API): ticari olmayan kullanım ücretsiz; temel veriler CC0. Ticari uygulama [ücretli](https://metabrainz.org/supporters/account-type).
  - Elenenler: Last.fm (Pro hesap), TheAudioDB (mağaza uygulaması için ücretli), Discogs (görseller başkasına aktarılamaz, 6 saatten eski gösterilemez), ListenBrainz (her istekte kişisel anahtar).
- **Sınır:** Tek akşam, tek bağlantı; MusicBrainz'in başka saatlerdeki doluluğu ölçülmedi. Türkçe liste bilinen şarkılardan. Aynı şarkının başka düzenlemesi (remix) doğru sayıldı.
- **Karar:** Android'de geçildi (ADR-0011). Tür, kaydın etiketinden değil sanatçının türünden alınır: 67 sanatçının 53'ünde etiket var (Türkçe 20 / 20).
