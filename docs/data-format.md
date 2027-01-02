# Ortak veri biçimi (0.3.2)

Windows, Android ve web aynı kuralları uygular; ortak örnekler `testdata/` içinde ve üç platformun testleri onları okur. Gruplarınki `testdata/stations-edit.txt`, şarkı listelerininki `testdata/song-lists.txt`. Hepsi düz metin, UTF-8, satır başına bir kayıt. Dışarıdan gelen her ad ve adres bugünkü temizlikten geçer.

## 1. İstasyon grupları: `stations.txt`
```text
Radyo Eksen | https://…
# @group: Gece
SomaFM Left Coast 70s | https://…
```
- Grup satırı: boşluk olabilir, `#`, boşluk olabilir, `@group:`, ad. Ad temizlenir (kontrol karakteri boşluk olur, kırpılır, en çok 40 karakter); boşsa satır sıradan yorumdur.
- Grup sırası ilk görünüşe göredir. Bir grup yukarı taşınınca bütün parçaları, kendi sıralarıyla, önceki grubun ilk parçasının önüne geçer; aşağı taşımak sonrakini yukarı taşımaktır. Parça, grup satırından sonraki grup satırına kadardır (yorumlar ve boş satırlar içinde). Ana liste taşınmaz.
- Bir istasyon, üstündeki en yakın grup satırına aittir. İlk grup satırından öncekiler **ana listedir**; ana liste hep en üsttedir.
- Aynı adlı iki grup (büyük/küçük harf ve boşluk farkı sayılmaz) tek grup gösterilir, sırası ilkininkidir.
- Bir adres dosyada bir kez bulunur, yani istasyon tek gruptadır.
- **Ekleme:** ana listenin son istasyonundan sonra (dosyada grup yoksa dosyanın sonuna); grup seçiliyse o grubun sonuna.
- **Yukarı/aşağı taşıma** grubun içinde kalır. Başka gruba taşınan satır yazıldığı gibi o grubun sonuna gider; grup yoksa dosyanın sonuna açılır.
- **Grup silme:** grup satırı gider, istasyonları ana listenin sonuna taşınır. Yoksa üstteki gruba karışırlardı.
- **Eski sürüm:** grup satırını yorum sayar, bütün istasyonları tek listede gösterir. Yeni istasyonu dosyanın sonuna, yani son gruba ekler.

## 2. Şarkı listeleri: `lists.txt`
```text
@list	3f9a0c51d2e87b46	Yolculuk
2026-12-25 15:04	Radyo Eksen	Sanatçı - Şarkı	rock, 1994
```
- `@list` satırı: kimlik (16 onaltılık hane, rastgele) ve ad (40 karakter). Altındaki satırlar `favorites.txt` ile aynı biçimdedir.
- `favorites.txt` değişmez. Bir şarkı Favoriler'de olmadan da bir listede olabilir. En çok 12 liste; sınır yalnız yeni liste açarken geçerlidir, eşitlemeyle gelen fazlası gösterilir.
- Okurken kimliği 16 küçük onaltılık hane olmayan veya adı boş olan liste, şarkılarıyla birlikte atlanır; aynı kimlikli ikinci bölüm ilkine katılır, ad ilkininkidir. İlk `@list` satırından önceki şarkılar atlanır.
- Şarkı bir listede bir kez bulunur, yeni şarkı sona yazılır. Aynısı eklenirse eski kayıt kalır. Aynı şarkı: NFC, `İ` → `i`, küçük harf, boşluklar teke iner (`same_as` / `normalize`; örnekler `testdata/same-song.txt`).

## 3. Eşitleme dosyası
Kullanıcının Drive'ında, `RadioLet` klasöründe cihaz başına bir dosya: `radiolet-<kimlik>.txt`. Uygulama yalnız kendi açtığı dosyaları görür (`drive.file`); dosya adıyla aranır, klasör yalnız düzen içindir. Her cihaz yalnız kendi dosyasını yazar, hepsini okur, birleştirir ve **birleşmiş hâli** kendi dosyasına yazar. Uygulaması `web/app/sync.js`, örnekleri `testdata/sync-merge.txt`.

```text
radiolet-sync	1	<cihaz kimliği>	<platform>[	<cihazın adı>	<açık anahtar>]
<zaman>	<yazan cihaz>	<+ ya da ->	<tür>	<anahtar>	<alanlar…>
```

Köşeli ayraçtaki iki alan Windows ve Android'de yazılır: cihaz yönetiminde imza denetimi için (ADR-0018; 128 onaltılık harf, çıkışta boşalır). Okuyan, başlıkta fazla alanı hata saymaz.

| Tür | Anahtar | Alanlar (`+` satırında) |
|---|---|---|
| `fav` | şarkı (normal hâli) | ekleme zamanı, istasyon, şarkı, bilgi |
| `list` | liste kimliği | ad |
| `in` | liste kimliği, boşluk, şarkı (normal hâli) | ekleme zamanı, istasyon, şarkı, bilgi |
| `heard` | şarkı (normal hâli) | istasyon, şarkı, bilgi; satırın zamanı dinleme zamanıdır |
| `forget` | `heard` | yok; bu zamana kadarki bütün `heard` satırları silinmiştir |
| `loud` | adres | LUFS, ölçülen saniye |

**Birleştirme**
- Aynı tür ve anahtarda zamanı büyük olan kalır; eşitse büyük cihaz kimliği, o da eşitse kod noktası sırasında büyük satır. Sonuç, dosyaların sırasına ve kaç kez birleştirildiğine bağlı değildir.
- Silme `-` satırıdır ve **süresiz** kalır. Aylarca kapalı kalan cihaz da silineni geri getiremez.
- `in`, listesi görünmese de saklanır; yalnız gösterilmez. Silinen listenin kimliği yeniden kullanılmaz.
- En yeni 200 `heard` ve 500 `loud` kalır; silme satırları sayılmaz ve atılmaz. `forget` geri alınmaz, `-` ile yazılanı okunmaz.

**Zaman**
- 1970'ten beri milisaniye (UTC). Cihazın saati değil, eşitlemede sunucunun bildirdiği saat esas alınır; aradaki fark saklanır ve yeni kayda eklenir.
- Yeni kayıt `max(şimdi, aynı anahtarın eski zamanı + 1)` alır.
- Sunucu saatinden 24 saatten fazla ilerideki satır okunmaz: saati bozuk bir cihaz ötekileri bozamaz.
- Yerel dosyalardaki tarih yerel saattir. Yalnız *ekleme zamanı* alanına ve ilk kez gönderilen `heard` satırının zamanına çevrilir (şimdiden ileri olamaz); öteki satırların zamanı hep şimdidir.

**Güvenilmez girdi:** başlığı veya sürümü tanınmayan dosya okunmaz. Biçimi, alan sayısı, adresi (`http`/`https`), sayısı veya anahtarı tutmayan ya da kontrol karakteri taşıyan satır atlanır.

**İlk giriş:** önce Drive'daki dosyalar okunup satırlara alınır, yerel fark (§4) ancak ondan sonra çıkarılır. Cihazda olup Drive'da olmayan **veya silinmiş** kayıt şimdiki zamanla eklenir: ilk girişte kimsenin kaydı kaybolmaz. Çıkışta son birleşmiş hâl cihazda kalır; aynı hesapla yeniden giriş ilk giriş sayılmaz, yoksa silinenler geri gelirdi.

**Sınırlar:** dosya 1 MB'ı aşarsa kesilmez, yazma durur ve kullanıcıya söylenir. Cihaz kimliği kurulumda rastgele üretilir ve yedeğe girmez; kopyalanan iki cihaz aynı dosyaya yazardı.

**Eşitlenmeyen:** istasyon listesi ve grupları, ayarlar, ses düzeyi, dinleme süreleri, kapaklar. Cihazlar arası imza anahtarı bu dosyada değildir (ADR-0016).

## 4. Cihazda eşitleme
Cihaz iki şeyi **tek yazmada** saklar: **satırlar** (son birleşmiş hâl) ve **görülen** (yerel listelerin son hesaplandığı andaki kopyası). Listeleri değiştiren kodun eşitlemeden haberi olmaz; fark, kopyayla karşılaştırılarak bulunur. Ortak örnekler `testdata/sync-device.txt`.

1. **Fark** (`changes`): yerel liste değişince ve eşitlemeden hemen önce, ağsız. Görülende olmayan kayıt `+`, görülende olup yerelde olmayan `-`, adı değişen liste ve yeniden duyulan ya da bilgisi gelen şarkı yeni `+` satırı olur. Görülen her farkta satırlarla birlikte yenilenir. Satırlarda zaten `+` varsa yazılmaz. Silinen listenin şarkılarına ayrıca `-` yazılmaz.
2. **Al:** Drive'daki dosyalar listelenir; özeti (`md5Checksum`) değişmeyen yeniden indirilmez. Geçmiş izni verilince özetler unutulur.
3. **Birleştir** (`merge`): satırlar + inenler.
4. **Uygula** (`apply`): favoriler ve liste şarkıları ekleme zamanı sırasında, listeler yerel sırada (yeniler sona), geçmiş dinleme zamanı sırasında yeniden kurulur. Yerelde kapak gibi fazladan bilgi varsa korunur. Görülen = uygulanan hâl.
5. **Yaz:** satırlar son yüklenenden farklıysa veya kendi dosyamız silinmiş ya da değiştirilmişse yüklenir.

- 4'ten hemen önce 1 yeniden yapılır, ikisi aynı kilit altındadır: arada eklenen kaybolmaz.
- **Çökme:** önce satırlar ve görülen "uygulanmadı" işaretiyle yazılır, sonra yerel listeler, sonra işaret kalkar. Açılışta işaret duruyorsa fark alınmadan 4 yinelenir; yoksa inen şarkılar silinmiş sayılırdı. Web'de listeler yazılamazsa (depo dolu) önceki satırlara dönülür.
- **Geçmiş:** eksilen şarkı silme sayılmaz (200 sınırı). Ayarlardaki "Şarkı geçmişini sil", yalnız giriş açık ve geçmiş izni varken `forget` yazar; çıkış yapılmışsa bu cihazla sınırlıdır. zamanı şimdiden ve bilinen bütün `heard` zamanlarından büyüktür, sonraki dinleme ondan da büyük yazılır. Geçmişi kapatmak hiçbir şey silmez: yeni kayıt ve geçmiş eşitlemesi durur.
- **Geçmiş izni** ayrıdır. İzin yoksa veya geçmiş kapalıysa cihaz `heard` ne yazar, ne taşır, ne gösterir.
- **Hesap** `about.user.permissionId` ile tanınır. Başka hesapla girişte satırlar, görülen ve geçmiş izni sıfırlanır; cihazdaki şarkılar yeni hesaba ancak sorularak eklenir. Bir eşitleme baştan sona tek hesabın anahtarıyla yapılır; bu sırada hesap değişirse yarıda bırakılır.
- **Saat:** Windows ve Android yanıtın `Date` başlığını kullanır. Web onu okuyamaz: o anda yaptığı yazmanın `modifiedTime` değerinden farkı bulur, eski bir dosyanın tarihini saat saymaz; ilk eşitlemede önce kendi dosyasını yazar.
- **Ne zaman:** açılışta, liste değişince 30 saniye sonra, açıkken 15 dakikada bir, "Şimdi eşitle" ile.
- **`loud`:** satır yoksa veya cihazın ölçümü ondan uzun sürdüyse yazılır; eşit sürede yazılsaydı iki cihaz birbirininkini sonsuza dek değiştirirdi. 500 sınırıyla düşen ölçüm, uzamadıkça yeniden yazılmaz. Gelen değer, cihaz o istasyonu kendisi daha uzun ölçmediyse kullanılır.
- **Hata:** listeler ve satırlar olduğu gibi kalır, sonraki zamanda yeniden denenir. 401/`invalid_grant` girişi düşürür, veriyi silmez.

**Bilinen sınırlar**
- Bir cihazda silinen listeye öteki cihaz çevrimdışıyken şarkı eklediyse şarkı satırlarda kalır ama görünmez.
- Silme kaydının bulunduğu son dosya da Drive'dan elle silinirse, aylarca kapalı kalmış bir cihaz silineni geri getirebilir.

## Konsey (2027-01-01)
Codex, Gemini Helium, Gemini Hydrogen ve DeepSeek ilk taslağı birbirini görmeden inceledi.
| Bulgu | Kim | Karar |
|---|---|---|
| Silmeler 180 günde atılınca silinen kayıt dirilir | dördü | Silme süresiz |
| "İlk yazan kazanır" imza anahtarı ele geçirilebilir | dördü | Anahtar dosyadan çıktı |
| Saati ileri cihaz herkesi bozar | Codex, Helium, Hydrogen | Sunucu saati, 24 saat sınırı, sayaç anahtar başına |
| İstasyon sırası için ondalık sayı sağlam değil | dördü | İstasyonlar ilk sürümde eşitlenmez (3 oy; Helium liste ve grup girsin dedi) |
| 12 liste ve 1 MB aşımı tanımsız | dördü | Yukarıdaki kurallar |
| "Aynı şarkı" kuralı üç dilde ayrışabilir | Helium, Hydrogen, Codex | Gerçekten ayrışıyordu; düzeltildi, ortak örnekle sınanıyor |

§4'ün ilk taslağını Codex ve DeepSeek inceledi (Hydrogen izin hatasıyla cevap veremedi).
| Bulgu | Kim | Karar |
|---|---|---|
| Hesap değişince eski hesabın şarkıları yenisine gider | ikisi | Sorulur; geçmiş izni sıfırlanır |
| Uygulama sırasında çökme toplu silme veya diriltme üretir | ikisi | "Uygulanmadı" işareti |
| Kendi dosyamızın eski tarihi saat sayılırsa yeni kayıtlar reddedilir | ikisi | Yalnız o anki yazmanın tarihi |
| Saati ileri cihazın şarkısı "Sil"den sonra geri gelir | ikisi | `forget` bilinen bütün dinlemelerden büyük |
| Geçmiş izni sonradan verilince eski geçmiş gelmez | DeepSeek | Özetler unutulur |
| İlk giriş silineni diriltir | ikisi | Bilerek: ilk girişte kimsenin kaydı kaybolmaz |
| Silinen listeye çevrimdışı ekleme görünmez | ikisi | Bilinen sınır |
