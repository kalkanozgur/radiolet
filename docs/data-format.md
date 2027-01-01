# Ortak veri biçimi (0.3.2)

Windows, Android ve web aynı kuralları uygular; ortak örnekler `testdata/` içinde ve üç platformun testleri onları okur. Gruplarınki `testdata/stations-edit.txt`, şarkı listelerininki `testdata/song-lists.txt`. Hepsi düz metin, UTF-8, satır başına bir kayıt. Dışarıdan gelen her ad ve adres bugünkü temizlikten geçer.

## 1. İstasyon grupları: `stations.txt`
```text
Radyo Eksen | https://…
# @group: Gece
SomaFM Left Coast 70s | https://…
```
- Grup satırı: boşluk olabilir, `#`, boşluk olabilir, `@group:`, ad. Ad temizlenir (kontrol karakteri boşluk olur, kırpılır, en çok 40 karakter); boşsa satır sıradan yorumdur.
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
Hesabın gizli klasöründe cihaz başına bir dosya: `device-<kimlik>.txt`. Her cihaz yalnız kendi dosyasını yazar, hepsini okur, birleştirir ve **birleşmiş hâli** kendi dosyasına yazar. Uygulaması `web/app/sync.js`, örnekleri `testdata/sync-merge.txt`.

```text
radiolet-sync	1	<cihaz kimliği>	<cihaz adı>
<zaman>	<yazan cihaz>	<+ ya da ->	<tür>	<anahtar>	<alanlar…>
```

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
- Yerel dosyalardaki tarih yerel saattir ve yalnız gösterilir; geri çevrilip eşitlemeye yazılmaz.

**Güvenilmez girdi:** başlığı veya sürümü tanınmayan dosya okunmaz. Biçimi, alan sayısı, adresi (`http`/`https`), sayısı veya anahtarı tutmayan ya da kontrol karakteri taşıyan satır atlanır.

**İlk giriş:** önce klasör okunur. Cihazda olup klasörde olmayan **veya silinmiş** kayıt şimdiki zamanla eklenir: ilk girişte kimsenin kaydı kaybolmaz. Çıkışta son birleşmiş hâl cihazda kalır; aynı hesapla yeniden giriş ilk giriş sayılmaz, yoksa silinenler geri gelirdi.

**Sınırlar:** dosya 1 MB'ı aşarsa kesilmez, yazma durur ve kullanıcıya söylenir. Cihaz kimliği kurulumda rastgele üretilir ve yedeğe girmez; kopyalanan iki cihaz aynı dosyaya yazardı.

**Eşitlenmeyen:** istasyon listesi ve grupları, ayarlar, ses düzeyi, dinleme süreleri, kapaklar. Cihazlar arası imza anahtarı bu dosyada değildir (ADR-0016).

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
