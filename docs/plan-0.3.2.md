# Radiolet 0.3.2 yol haritası

**Durum:** 2027-01-01, dört ana karar kullanıcıdan alındı (aşağıda). Aşama 1 bitti; Aşama 0'dan yalnız Drive denemesi kaldı.
**Kural:** Windows, Android telefon, Android TV ve web ayrı geliştirilir, özellikler aynı olur. Yapılamayan yer burada ve `docs/parity.md`'de açıkça yazar. iOS bu sürümde yok.

## Kullanıcının istediği
1. Google ile giriş; geçmiş ve beğenilenler eşitlensin.
2. Aynı ağdaki, giriş yapılmış diğer cihazlar görülsün ve yönetilsin.
3. Birden çok favori listesi.
4. Daha çeşitli öneriler.
5. TV arayüzü (2027-01-01'de 0.3.2'den sonraya alındı).
6. İstasyonlar arası ses farkına makul bir çözüm.

## Konsey
Aynı metin, üyeler birbirini görmedi, kimse dosya değiştirmedi. Denetleyen: Claude Opus 5.6.

| Üye | Hesap ve kumanda | Listeler ve öneriler | TV | Ses |
|---|---|---|---|---|
| Claude Sonnet (kod ve kaynak taraması) | ✓ | ✓ | ✓ | ✓ |
| ChatGPT (Codex) | ✓ | ✓ depoyu okuyamadı | ✓ | ✓ |
| Gemini Helium | ✓ | ✓ | ✓ | ✓ |
| Gemini Hydrogen | ✓ | ✓ | ✓ | ✓ |
| DeepSeek (OpenCode) | ✓ | ✓ | ✓ | bu taslağı görmüş, oyu sayılmadı |
| Nemotron (OpenCode) | ✓ | ✓ | ✓ | cevap yok |

DeepSeek'in liste ve TV, Nemotron'un TV cevabı kullanıcının kararlarından sonra okundu.

## Kararlar (öneri)

### 1. Giriş ve eşitleme: kullanıcının kendi Google Drive'ındaki gizli uygulama klasörü
- **Oy:** Drive 4 (Sonnet, Helium, DeepSeek, Nemotron), Cloudflare sunucusu 2 (Codex, Hydrogen).
- **Neden Drive:** Sunucu işletilmez, dinleme verisi bizde durmaz, uygulama yalnız kendi klasörünü görür.
- **Hydrogen'in itirazı doğru çıktı** ([deneme](../research/experiments/2027-01-01_drive-two-clients/README.md)): "TV'de kodla giriş bu klasöre izin vermez" demişti. Google'ın sunucusu TV'de bu izni reddediyor, `drive.file`'ı kabul ediyor; sıradaki deneme o. Oysa Google'ın listesinde `drive.appdata` [açıkça var](https://developers.google.com/identity/protocols/oauth2/limited-input-device) ve [hassas olmayan](https://developers.google.com/workspace/drive/api/guides/api-specific-auth) kapsam sayılıyor.
- **Açık risk:** Google "klasöre yalnız [oluşturan uygulama](https://developers.google.com/workspace/drive/api/guides/appdata) erişir" diyor; aynı projedeki Windows, TV ve web istemcilerinin tek uygulama sayılıp sayılmadığı yazmıyor. **Aşama 0'da denenir. Olmazsa karar sunucuya döner.**

| Platform | Giriş |
|---|---|
| Windows | Tarayıcı açılır, `127.0.0.1`'e döner (PKCE) |
| Android telefon | TV gibi kodla: uygulama kodu kopyalar, Google'ın sayfasını açar. Google Play hizmetleri eklenmez; Google Android'de uygulamaya geri dönen adresi artık önermiyor |
| Android TV | Ekranda QR ve kısa kod, telefonda onay. Google'sız TV'lerde de çalışması beklenir (denenmedi) |
| Web | Google sayfasıyla; yenileme anahtarı verilmez, yaklaşık saatte bir yeniden izin gerekebilir |

- **Biçim:** Her cihaz yalnız kendi dosyasını yazar, hepsini okuyup birleştirir; aynı dosyaya iki cihaz yazmadığından çakışma olmaz. Kayıt başına en yeni değişiklik kazanır, silinenler işaretle ve süresiz taşınır, zaman sunucudan alınır ([veri biçimi](data-format.md)). İstasyon listesi ilk sürümde eşitlenmez (ADR-0015).
- **İlk giriş:** İki dolu cihazda hepsi birleşir, hiçbir şey silinmez; önce yerel yedek alınır.
- **Gizlilik:** Giriş isteğe bağlı. Geçmiş için **ayrı** izin sorulur: "geçmiş yalnız cihazda" sözü (F15, F16) değişiyor. Çıkışta "Drive'daki kopyayı sil" seçeneği olur. Girişsiz kullanımda Google'a istek gitmez, dinleyen port açılmaz.
- **Anahtarlar:** Windows'ta DPAPI, Android'de Keystore. İstemci sırrı depoya girmez; derlemede eklenir. Programdan yine çıkarılabilir, gerçek gizlilik sayılmaz.
- **Google tarafı:** "Testing" durumunda oturum [7 günde biter](https://developers.google.com/identity/protocols/oauth2); yayından önce "In production" yapılır. Gizlilik politikası sayfası gerekir (Play Store planında da vardı).

### 2. Diğer cihazları yönetme: aynı ağda doğrudan
- Cihazlar birbirini mDNS ile bulur, küçük imzalı HTTP komutlarıyla konuşur: çal, durdur, istasyon, ses. Yalnız aynı hesabın cihazları komut verebilir; imza anahtarının dağıtımı Aşama 7'de kesinleşir (ADR-0016).
- **Sınırlar:**
  - Kimliksiz keşif (Nemotron) reddedildi: ağdaki herkes radyoyu yönetebilirdi.
  - Android yalnız radyo servisi açıkken görünür; kapalı TV uzaktan uyandırılamaz.
  - Windows güvenlik duvarı bir kez izin sorar. Misafir ağında çalışmaz.
  - **Web tam eşit olamaz:** tarayıcı cihazları bulamaz ve yönetilen taraf olamaz. Chrome'da [izinle](https://developer.chrome.com/blog/local-network-access) diğerlerini yönetebilir; Safari ve Firefox belirsiz.
- **Karar (kullanıcı, 2027-01-01):** aynı ağda doğrudan; web'in sınırı kabul edildi.
- **Elenen:** Komutları bir Cloudflare aracısından geçirmek. Web tam eşit olur, güvenlik duvarı sorunu kalkar; karşılığında sunucu işletilir ve "aynı ağ" kesin bilinemez. Veriyi Drive'da tutup yalnız komutları aracıdan geçirmek sonradan eklenebilir.

### 3. Listeler: istasyon grupları ve şarkı listeleri
- **Şarkılar:** "Favoriler" varsayılan kalır, yanına en çok 12 liste. Bir şarkı birden çok listede olabilir. Kalbe tek dokunuş bugünkü gibi; başka liste "Listeye ekle" ile. Telefonda kalbe basılı tutmak paylaşıma ayrılmış, ona dokunulmaz.
- **İstasyonlar:** Gruplar `stations.txt` içinde yorum satırıyla: `# @group: Gece`. Eski sürüm bu satırı atlar ve bütün istasyonları tek listede gösterir. `←` `→` çalan grupta gezer.
- **Dosya:** `favorites.txt` değişmez; üyelik ayrı dosyada. Beşinci sütun eklenmez, eski sürüm onu tür bilgisine karıştırır.
- ✓ **Düzeltildi:** Android listeyi her kaydedişte bütün yorumları siliyordu. iOS hâlâ siliyor.
- **Silme:** Grup silinince istasyonları varsayılana döner, hiçbiri kaybolmaz.

### 4. Öneri çeşitliliği
**Neden tekdüze (kodda görüldü, üç platformda aynı):**
- Yalnız ilk 3 tür soruluyor ve hep en çok tıklanan 40 istasyon geliyor.
- Sonuç 6 saat aynı; Keşfet yaklaşık 7 istasyonun içinde dönüyor.
- Aynı yayın grubunun kanalları (SomaFM gibi) elenmiyor; payı küçük türler baştan düşüyor.
- Başlangıç listesindeki türlü istasyonların hepsi rock; dinledikçe bu pekişiyor.

**Çözüm:**
- Aday havuzu genişler; son günlerde gösterilenler geri plana düşer.
- Sıralamada benzerlik cezası: `0,7 × puan − 0,3 × seçilmişlere en yüksek benzerlik`.
- Yedilide aynı yayın grubundan en çok 1, aynı türden en çok 3, aynı yabancı ülkeden en çok 2. Havuz yetmezse kotalar sırayla gevşer.
- Dört bölüm: **Sana göre** 4, **Benzeri** 1, **Başka ülkeden** 1, **Günün sürprizi** 1.
- Platform farkları kapanır: web sanatçı türünü ve "Rap/Hip Hop" çevirisini kullanmıyor, ülkeyi tarayıcı dilinden tahmin ediyor.
- Saate göre öneri yok: dinleme kaydında saat tutulmuyor.

**Bitti sayılır** (sabit aday havuzunda, üç dilde aynı test dosyası; eşikler ilk ölçümle ayarlanır; **ölçüldü 2027-01-01:** sayılar değişti, pop zevkinde bazı günler 2 ülke, kalanı tuttu): 7 öneride en az 6 yayın grubu ve 3 ülke; dünkü listeyle örtüşme ≤ %40; 20 Keşfet basışında en az 15 farklı istasyon; ortalama puan kaybı ≤ %15.

### 5. TV arayüzü: 0.3.2'den sonra
> Kullanıcı 2027-01-01'de 0.3.2'den çıkardı. Aşağıdaki tasarım ve denemesi sonrası için duruyor.

- **Oy birliği:** Tek tuş düzeni kalır (`←` `→` istasyon, OK dur/çal, `↑` menü, `↓` istasyonlar). Leanback ve Compose eklenmez.
- **Oy ayrılığı:** `↓` ekranı. Raflar 5 (Codex, Helium, Hydrogen, DeepSeek, Nemotron; karar sorulurken 3'ü biliniyordu), iki bölme 1 (Sonnet: daha hafif, ekrana daha çok istasyon sığar).
- **Karar (kullanıcı, 2027-01-01): iki bölme.** Çalan ekran bugünkü gibi kalır; `↓` solda liste adlarını, sağda seçili listenin istasyonlarını açar.

```text
ÇALAN EKRAN (açılış, bugünkü)         ↓ LİSTELER
┌───────────────────────────────┐     ┌────────────┬──────────────────────┐
│ ┌────────┐ Rock FM · Çalıyor  │     │ Listem   ● │ [Eksen ] [Rock FM]   │
│ │ KAPAK  │ Şarkı adı          │     │ Gece       │ [Türk R] [Paradise]  │
│ │        │ Sanatçı            │     │ Sana göre  │ [SomaFM] [ ...    ]  │
│ └────────┘                    │  ↓  │ Sürpriz    │                      │
│ ↑ Menü                        │ ──► │ Son çalınan│ önerilerde ikinci    │
│  ← Önceki    (■)   Sonraki →  │     │ Cihazlar   │ satırda nedeni       │
│        ↓ Listeler             │     │            │                      │
└───────────────────────────────┘     └────────────┴──────────────────────┘
```

- `↓` çalan istasyonda açılır. İlk sütunda `←` liste adlarına, orada `→` istasyonlara geçer; ad üzerinde gezdikçe sağ taraf değişir. OK çalar ve çalan ekrana döner, Geri tek basışta döner.
- Her liste yerini hatırlar.
- En küçük yazı 16 sp (bugün bazı satırlar 12 sp); ikincil ekranlar da büyür. Kapak arka planda çözülür (bugün arayüzü bekletiyor).
- Aramada listeye ekleme görünür düğme olur; uzun basma yalnız kısayol.
- **Karartma modu:** 5 dk tuşa basılmazsa siyah zemin, yavaş kayan kapak ve şarkı adı; ilk tuş yalnız uyandırır. Beş üye istedi; 2026-12-27 konseyi "özel ekran koruyucu yok" demişti. Öneri: ayarlarda, başta kapalı.
- **Google'sız TV'ler (Axen gibi):** TV yerleşimi yalnız cihaz kendini Android'e "televizyon" diye tanıtırsa açılıyor. Tanıtmayan TV'de telefon ekranı gelebilir (gerçek cihazda görülmedi). Ayarlara "TV görünümü: otomatik / açık" eklenir; Axen'de denenir.
- Web'in TV görünümü (`?tv=1`) aynı düzeni izler.

### 6. Ses dengesi
- **Oy birliği:** Her istasyonun algılanan ses düzeyi ölçülür (LUFS, yayıncılık standardı BS.1770) ve istasyona sabit bir düzeltme uygulanır. Sürekli değişen otomatik ses ve sıkıştırma yok: müziği "pompalatır".
- **Yalnız kısma:** Yüksek istasyonlar hedefe iner; çok sessiz olan sessiz kalır. Bozulma riski olmaz.
- **Hedef:** −18 LUFS (3 üye), −16 (Hydrogen). **Ölçüldü (2027-01-01, 24 istasyon):** −5,9 ile −22,7 arası, yani 17 LU fark; 22'si −18'in üstünde. Hedef −18 kalır ([ölçüm](../research/measurements/2027-01-01_station-loudness.md)).
- **İlk dinleyiş:** yaklaşık 10 sn'de yumuşakça ayarlanır, 45 sn'de kesinleşir, sonra hatırlanır. 24 istasyonun 4'ünde ilk 10 sn 3 LU kadar yanılttı.

| Platform | Ölçüm |
|---|---|
| Android telefon ve TV | Çalarken, kendi ses yolunda |
| Windows | Sıkıştırılmış sesin kopyası Windows'un kendi çözücüsüyle (Media Foundation) çözülür. Denendi: ffmpeg ile fark en çok 0,1 LU, yeni bağımlılık yok. HLS'te parçalar bir kez ayrıca indirilir |
| Web | Yalnız izin veren yayınlarda; diğerlerinde kullanıcının başka cihazının ölçümü (girişle). iPhone'da yok |

- Ayar: "Ses düzeyini dengele", açık gelir. Yanında istasyon başına ince ayar. Windows ve web'deki eski istasyon sesi silinmez, denge açıkken uygulanmaz; yoksa düzeltme iki kez biner.
- Gece modu bu sürümde yok.
- **Bitti sayılır:** `ffmpeg` ile fark ≤ 0,5 LU; hedefin üstündeki istasyonlar arası fark ≤ 3 LU; Windows ≤ %3 işlemci ve ≤ 30 MB.

## Aşamalar

| # | İş | Platform | Boy | Bağlı olduğu |
|---|---|---|---|---|
| TV | **TV 0.3.1:** iki TV'de kısa deneme, etiket için ayrı onay, yayın | TV | S | TV'lere bağlantı |
| 0 | **Denemeler** (ürün kodu yok): ✓ Windows'ta ses ölçümü; ✓ istasyon düzeyleri; ✓ TV'nin iki bölmeli ekranı 1 GB'lık emülatörde ([ölçüm](../research/measurements/2027-01-01_tv-two-panes.md)); kalan: Drive klasörü iki istemciyle | hepsi | S | Google projesi, `ffmpeg` |
| 1 | ✓ **Temel:** Android yorum düzeltmesi, liste ve eşitleme veri biçimi, ortak test dosyaları, ADR'ler | hepsi | M | 0 |
| 2 | ✓ **Öneri çeşitliliği** ([ölçüm](../research/measurements/2027-01-01_suggestion-variety.md), [kurallar](discovery.md#çeşitlilik)) | hepsi | M | 1 |
| 3 | ✓ **Ses dengesi** ([ölçüm](../research/measurements/2027-01-01_loudness-evened.md); uygulama içi işlemci ve bellek ölçümü kaldı) | hepsi | L | 0 |
| 4 | ✓ **Gruplar ve şarkı listeleri** | hepsi | L | 1 |
| 6 | **Google girişi ve eşitleme** | hepsi | L | 0, 1, 4 |
| 7 | **Cihazları yönetme** | hepsi, web sınırlı | L | 6 |
| ek | ✓ **Küçük istekler:** Android'de tampon ayarı ([ölçüm](../research/measurements/2027-01-01_android-buffer.md)), Akıllı Next düğmesi | hepsi | S | — |
| ek | ✓ **Radyonun çaldığı şarkıların listesi** ([araştırma ve karar](../research/notes/2027-01-01_station-song-lists.md)) | hepsi | M | — |
| 8 | **Yayın:** tam test, gerçek cihazlar, notlar, sürümler | hepsi | M | hepsi |
| Sonra | **TV arayüzü** ve web'in TV görünümü (0.3.2'den sonra) | TV, web | L | 2, 4 |

- Her aşama platform başına ayrı PR; aynı dosyaya aynı anda iki ajan yazmaz. 2 ve 3 yan yana yürüyebilir.
- **Kapsam (kullanıcı, 2027-01-01): TV arayüzü dışında hepsi 0.3.2'de.** Giriş ve cihaz yönetimi bitmeden 0.3.2 yayımlanmaz. Bu yüzden Aşama 0'daki Drive denemesi ilk iştir: olumsuz çıkarsa bütün sürüm gecikir, karar hemen yeniden sorulur.
- Web `main`den kendiliğinden yayımlanıyor: yarım özellik web'de görünmesin diye bitmeyen işler ortak bir 0.3.2 dalında birikir, `main`e birlikte girer.

## Kim ne yapar

| İş | Yapan | Denetleyen |
|---|---|---|
| Mimari, birleştirme, son karar | Claude Opus (orkestratör) | kullanıcı |
| Windows (Rust) | Codex | Sonnet |
| Android telefon ve TV | Sonnet | Gemini Hydrogen |
| Web | Gemini Helium | Codex |
| Ortak test verisi, çeviri metinleri, log tarama | OpenCode | Sonnet |

Her aşama: kısa konsey → alt ajan kodu → başka modelden inceleme → test → PR. Takılınca konsey yeniden toplanır.

## Yerelde bekleyen işler
| İş | Yeri |
|---|---|
| TV 0.3.1: kod `main`de, yayımlanmadı | Karar: 0.3.2'den önce yayımlanır (kullanıcı, 2027-01-01) |
| Mobil veri uyarısı (onaylı, başlanmadı) | 0.3.2'ye küçük iş olarak önerilir |
| Hesapsız geri bildirim, Cloudflare (onaylı, önce ADR) | 0.3.2'den ayrı |
| Play Store sürümü (onaylı) | Bütün 0.3.1'lerden sonra; gizlilik politikası ortak |
| Radyonun yaklaşık 2 saat sonra durması (Windows) | Yerel nota göre en olası neden medya tuşu; Aşama 8'deki uzun ölçümde izlenir |
| `xenodochial-edison` kopyasında commit edilmemiş 4 doküman | ✓ Güncel kalan kısmı bu dala alındı |

`tinyurl.com/radiolet` telefonun APK'sını indirir. TV ekranları aynıdır, yalnız güncellemeler telefon kanalından gelir. İlk ayrı TV sürümü çıkınca TV'ler için ayrı link gerekir.

## Kullanıcıdan gereken
1. Google Cloud projesi ve giriş ekranının açılması (Aşama 0 ve 6).
2. ✓ `ffmpeg` kuruldu (yalnız ölçüm için, `E:\dev\portable`).
3. Gerçek cihaz denemeleri: iki Mi TV, telefon, arkadaşın Axen'i.

## Kararlar (kullanıcı, 2027-01-01)
1. Altı istek de 0.3.2'de; sürüm bölünmez.
2. Cihaz yönetimi aynı ağda doğrudan, sunucusuz.
3. TV'nin `↓` ekranı iki bölme.
4. Önce TV 0.3.1 yayımlanır.

## Doğrulanmayanlar
- Drive klasörünün istemciler arasında ortak olması.
- Axen TV'nin Android sürümü ve hızı.
- Benzerlik ağırlıkları, kotalar ve −18 LUFS hedefi başlangıç değeridir, ölçümle ayarlanır.
