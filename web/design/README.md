# Web arayüzü projesi: Android ekranlarının aynısı

> **Durum (2026-12-26):** uygulandı (radiolet#36); görünüm sonra Android'in yeni arayüzüne göre değişti (kart altta, renkler, kalp): güncel hâli `web/app` ve `docs/parity.md`. Aşağıdaki başlangıç istemi ve aşamalar kayıt için duruyor.

## Başlangıç istemi (yeni oturuma yapıştır)
> Önce radiolet PR 34 açıksa CI yeşilse squash-merge et ve güncel `main`den başla (değilse dal: `claude/relaxed-ptolemy-ce0d07`). `web/design/README.md` ve `HANDOFF.md`yi oku. Web arayüzünü Android telefon ve TV ekranlarının aynısı hâline getir; aşamaları sırayla uygula, her aşamayı kendin tarayıcıda doğrula. Benden elle test isteme; "Açık sorular"ı başta tek kartta sor.

## Hedef (kullanıcı, 2026-12-26)
Web uygulaması Android mobil ve Android TV ile **aynı arayüz, aynı işlevler**. Şimdiki arayüz geçici (işlev iskeleti). `core.js` kalır; `player.js` ve `logic.js` **değişecek** (aşağıda); `index.html`, `style.css`, `app.js` yeniden yazılabilir. Konsey (2 Sonnet + Gemini Helium) bu belgeyi inceledi.

## Kaynaklar (gerçek olan bunlar; bu belge özet)
`android/app/src/main/` altında:
| Ne | Dosya |
|---|---|
| Ana ekran | `res/layout/main.xml`, `row.xml`, `MainActivity.kt` |
| Arama | `search.xml`, `SearchActivity.kt`, `Suggest.kt` (Önerilen, `DEFAULT_INFO`), `Net.kt` (sorgular, logo) |
| Geçmiş / favoriler | `history.xml`, `row_song.xml`, `HistoryActivity.kt`, `History.kt` |
| Ekle / düzenle | `edit.xml` |
| Çalma davranışı | `RadioService.kt` (uyku, yeniden bağlanma, dinleme süresi), `Art.kt` (logo) |
| Renk, ölçü, stil, metin | `res/values*/` |
| Simge ve zeminler | `res/drawable/*.xml`, `res/color/station.xml` (vektör `pathData` = SVG `d`) |

Referans görüntü: yalnız CI'ın TV kareleri (`android-tv` artifact'ı, `android/smoke.sh`; indirmeden önce sor). Telefon ve geçmiş ekranı görüntüsü yok: ölçüt XML'dir.

## Ekranlar
**Ana:** üst çubuk (duruma göre renkli anten · "RadioLet" · TV ipucu · uyku [yalnız çalarken] · ara · ekle · ⋮) → kart → liste → alt çubuk (önceki · 56 dp çal/durdur · sonraki · geçmiş).
- Kart: 64 dp **istasyon logosu** (yoksa ülke kodu/baş harf; şarkı kapağı kartta değil, yalnız medya kartı ve bildirimde) · başlık şarkı ya da istasyon · sanatçı · "istasyon · durum · uyku SS:DD" (durumlar `strings.xml`: Durdu, Bekliyor, Bağlanıyor…, Yayın yanıt vermiyor…, Çalıyor) · favori +/✓ [şarkı varken] · şarkıyı ara · servis ▾.
- Liste satırı: 32 dp rozet, ad; çalan kalın ve vurgulu; ⋮: Düzenle, Yukarı, Aşağı, Sil (ilk/son satırda taşıma gizli).
- **Çalan satıra dokunmak durdurur** (web şimdi yeniden başlatıyor). Silme onay ister; çalan silinirse durur, adresi değişirse yeniden bağlanır.
- Karta dokunmak şarkı adını kopyalar ("Şarkı adı kopyalandı"), yalnız şarkı varken ve TV dışında.

**Ara:** Önerilen ile açılır · sekmeler Önerilen | Popüler (kutu boşken) · arama yalnız Enter ile · durum metni · iki satırlı sonuç ("ülke · tür · kbps · listede"). Seçmek **ekler, çalar, ana ekrana döner**; ülke/tür `Info`'ya kaydedilir. Sonuç gelince odak listeye geçer.

**Geçmiş:** Tümü | Favoriler sekmeleri + **Sil eylemi** (onaysız, favorilere dokunmaz, Favoriler'de gizli) · satır: şarkı, "istasyon · tarz · AA-GG SS:DD", +/✓ · satıra dokunmak şarkıyı arar (TV'de favoriye ekler/çıkarır) · üç ayrı boş metni · açıkken güncellenir.

**Diğer:** ekle/düzenle (iki ayrı hata: `invalid`, `exists`; `core.add` ikisinde de null döner, ayırmak gerek) · ⋮ menüsü (kapak, şarkı geçmişi, dinleme süresi; kapatmak o veriyi siler) · uyku (15/30/60/Kapalı).

## Tema ve ölçü
| | Koyu | Açık |
|---|---|---|
| accent | #6FD08C | #1B7F3B |
| background | #202020 | #F3F3F3 |
| bar | #2B2B2B | #FFFFFF |
| focus (ARGB) | #406FD08C | #401B7F3B |

Anten: durdu #8A8A8A · bağlanıyor #E8821E (animasyonlu) · çalıyor #2E9E4F · yanıt yok #D13438. Kırmızı **20 sn bağlanamayınca** yanar; `player.js`'in ilk hatada verdiği `lost` doğrudan kırmızıya bağlanmaz.
Android `#AARRGGBB` → CSS `#RRGGBBAA`. Yazı renkleri Material temasından (XML'de yok): koyu/açık için seçip kontrastı ≥ 4.5:1 tut. Yazı boyları 20/16/14/12; köşe ve odak çerçevesi `drawable/card.xml`, `focus.xml`, `badge*.xml`'den. dp = CSS px; dokunma hedefleri Android'deki gibi (kartta 40 ve 32 dp).

## TV / kumanda
- **Ölçek:** 1080p Android TV 960 × 540 dp'dir. 1920×1080'de dp = px yazmak her şeyi yarı boy yapar: TV düzeni 960×540, DPR 2 ile doğrulanır. Kenar payı 48 × 27.
- TV düzeni yalnız `?tv=1` ile açılır ve `localStorage`'a yazılır (kurulu uygulama sorguyu düşürebilir). Ok tuşu TV düzenini **açmaz**, yalnız odak gezdirir.
- Yön tuşuyla gezinme tarayıcıda yok, elle yazılır: listeden yukarı → ara düğmesi; kutudan ↑↓ ile çıkılır; `replaceChildren` odağı düşürür, satırları yerinde güncelle.
- Satır ⋮ gizli; OK'e uzun basma (`keydown.repeat`, Enter'ın `click`'ini engelle) ya da `ContextMenu` tuşu. Kanal tuşları tarayıcıya gelmeyebilir (doğrulanmadı).
- Şarkıyı ara ve servis ▾ gizli. İlk odak son çalınan istasyonda; ekrandan dönünce listeye.

## Davranış katmanında yapılacaklar (arayüzden önce)
| İş | Not |
|---|---|
| `pause` olayı | sistem/kulaklık sesi durdurunca arayüz "Çalıyor" kalıyor; canlıya yeniden bağlanmalı ya da durmalı (`RadioService.kt`'ye bak) |
| Durdurunca | şarkı adı silinir, uyku sıfırlanır |
| 20 sn "yanıt yok", 30 dk ses gelmezse durma | süreler `Date.now()` ile; `timeupdate` + `visibilitychange`'te de denetle |
| Uyku zamanlayıcısı | aynı kural |
| Dinleme süresi + `Suggest` portu | saf mantık `logic.js`'e, `node --test`; Android'de `Suggest` testi yok, puanlama testi yaz; `DEFAULT_INFO` sırası `core.defaults()` ile eşleşmeli |
| `Info` (ülke, tür) | rozet ve Önerilen için; açılışta eksik ülkeler sorulur |
| Logo | `byurl`, olmazsa tam adla (web yalnız `byurl`) |

## `app.js` yeniden yazılırken korunacaklar
SW `message` (bildirimden favori), `storage` olayı, şarkı bildirimi, içe aktarma boyut ve UTF-8 denetimi, `storage.persist()`, Boşluk/`m` tuşları, iTunes kapak/tarz, `radiolet.*` anahtarlarının biçimi. `settings.service` **web dizisinin** sırasıdır (0 = Spotify): Android dizisini kopyalama.

## Web'e özgü (Android'de yok)
`stations.txt` içe/dışa aktarma, şarkı bildirimi, tam ekran (yoksa gizli), tema, arama servisi → ⋮ menüsüne. "Güncellemeyi denetle" yok. `covers` metninde "Deezer" yerine "iTunes" (Deezer tarayıcıya CORS vermiyor).

## Aşamalar (her biri 375×812 ve TV ölçüsünde, klavyeyle doğrulanıp biter)
1. Davranış ve veri katmanı + testler.
2. Tema, simgeler, iskelet, odak ve ekran yığını (tarayıcının geri tuşu üstteki ekranı/pencereyi kapatır, açan öğeye odak döner).
3. Ana ekran (telefon ve TV).
4. Arama, geçmiş, ekle/düzenle, menüler.
5. Son tur: koyu/açık, yalnız klavyeyle tüm akışlar.

Canlı yayına bağlı kalmamak için `localStorage`'a tohum veri (liste, geçmiş, favori, Info) yaz; otomatik oynatma reddedilebilir.

## Kabul ölçütleri
- Yukarıdaki her öğe ve eylem web'de var; fazlası yalnız "Web'e özgü".
- Fare olmadan her iş yapılır; boş, yükleniyor ve hata durumları Android metinleriyle.
- Bağımlılık yok; `node --test web/app/*.test.mjs` geçer; konsol hatası 0; `web/app` toplamı ≤ 200 KB (bugün WASM 61 KB).

## Kısıtlar
- CSP: satır içi betik ve stil yok; ağdan gelen metin yalnız `textContent`.
- Yeni dosya `web/app/sw.js` içindeki `SHELL`'e eklenir.
- Hedef Chrome. iPhone'da öğe tam ekranı ve `audio.volume` yok.

## Açık sorular (kullanıcıya)
1. Ses çubuğu Android'de yok, Windows'ta var. (öneri: alt çubuğun üstünde ince satır; TV ve iPhone'da gizli)
2. Geniş masaüstü penceresi: ortada telefon sütunu mu, TV gibi tam genişlik mi? (öneri: sütun, en çok 720 px)
3. Web'in TV düzeni hangi cihazda kullanılacak? TV'de zaten APK var; Android TV'de resmî Chrome yok diye biliniyor (doğrulanmadı).
4. GitHub Pages yayını ne zaman? (telefonda denemek https ister)

## Durum (arayüz dışı)
`web/app` çalışıyor: WASM liste kodu, Triton/ICY şarkı adı, AAC-HLS okuyucu, medya kartı. Arka planda ses masaüstünde 25 dk (`research/experiments/2026-12-26_web-background.md`). Doğrulanmadı: arkada kart güncellemesi, medya tuşları, bildirim düğmeleri, kurulum, telefonlar.
