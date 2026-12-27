# Paylaşma tasarımı: "Frekans bırak"
**Durum:** Fikir. Kullanıcı kararı (2026-12-27): kaydedilsin, araştırmaya alınabilir; uygulanmadı. Bugünkü paylaşım [ADR-0007](../../docs/decisions/ADR-0007-share-links-on-devices.md) ile sürer.

**Sorun:** Bağlantı sohbette kupkuru görünür, web'deki kutu form gibi durur, paylaşmak için neden vermez.

## Fikir
- Paylaş, eski bir radyo kadranı açar. Yeşil ibrenin yeri adın özetinden (FNV-1a) hesaplanır; gönderen ve alan aynı işareti görür. Rakam yazılmaz: yer gerçek bir FM frekansı değildir.
- Sohbete giden: "📻 Sana bir frekans bıraktım. / Radyo Eksen / bağlantı". Şarkıda ilk satır "Bu şarkıyı duymalıydın."
- Alan: "Sana bir frekans bırakılmış.", aynı kadran, "Yayına gir" ve "Şimdi değil". Basmadan ses çıkmaz.
- Bağlantı biçimi değişmez; sunucu ve yeni bağımlılık gerekmez.
- Taslak: [çalışan HTML](share-design/drop-a-frequency.html), [görüntü](share-design/drop-a-frequency.png). Paylaşma düğmesi gerçek cihazda denenmedi.

## Konsey (aynı metin, birbirini görmeden; denetleyen Claude Opus 5.6)
| Üye | Seçimi | Değerlendirme |
|---|---|---|
| ChatGPT (codex) | Frekans bırak | Öne çıkan |
| Gemini Helium | Yayın fişi: istemcide çizilen PNG + bağlantı | İkinci adım olabilir; sohbette en görünür olanı |
| OpenCode Nemotron Super | Kapaklı kart | Bildik; üçüncü taraf kapakta lisans ve CORS riski |
| OpenCode Nemotron Lightning | QR kod | Sohbette işe yaramaz, kütüphane ister |

## Araştırılacaklar
1. Hipotez: davet metni düz bağlantıdan daha çok açılır. Takip yok; ancak birkaç kişiye sorarak ölçülür.
2. Resim eklenince WhatsApp, Telegram ve Signal bağlantı metnini koruyor mu? Gerçek telefonda denenmeli.
3. Android'de resim paylaşmak yeni bağımlılık olmadan nasıl yapılır (kendi `ContentProvider`'ı)?
4. Kadran "gerçek frekans" sanılıyor mu?
