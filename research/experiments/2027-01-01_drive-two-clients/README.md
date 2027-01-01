# Deneme: iki istemci aynı gizli Drive klasörünü görüyor mu?
Hipotez: aynı Google Cloud projesindeki masaüstü ve TV istemcileri tek uygulama sayılır, `appDataFolder` ortaktır. Google'ın [belgesi](https://developers.google.com/workspace/drive/api/guides/appdata) bunu açıkça söylemiyor. ADR-0015'in kabulü buna bağlı.

## Kurulum (proje sahibinin hesabıyla, bir kez)
1. [console.cloud.google.com/projectcreate](https://console.cloud.google.com/projectcreate): ad `radiolet`. Ödeme hesabı bağlanmaz.
2. [Drive API](https://console.cloud.google.com/apis/library/drive.googleapis.com) > Enable.
3. [Google Auth Platform](https://console.cloud.google.com/auth/overview) > Get started: ad `RadioLet`, destek e-postası, Audience **External**, iletişim e-postası, koşullar.
   "Personal" seçilmez: sonradan External'a çevrilemez.
4. Audience > Test users: kendi hesabın.
5. Data Access > Add scopes: `https://www.googleapis.com/auth/drive.appdata`
6. Clients > Create client: bir **Desktop app**, bir **TVs and Limited Input devices**.
7. Her istemci açılınca çıkan pencerede **Download JSON**: sır yalnız o anda görünür. Dosyalar bu klasöre `desktop.local.json` ve `tv.local.json` adıyla konur (git dışı).

## Koşma
`node try.mjs desktop.local.json tv.local.json`: önce tarayıcıda masaüstü girişi, sonra ekrandaki kodla TV girişi, ikisi de aynı hesapla. Sona `hidden` eklenirse gizli klasör denenir. Anahtarlar yalnız bellekte durur, deneme dosyası sonda silinir.

## Sonuç
**1. Gizli klasör (`drive.appdata`): TV'de olmuyor** (2027-01-01, 20:02). Masaüstü girdi ve dosyayı yazdı. TV istemcisinin kod isteği `400 invalid_scope: Invalid device flow scope` ile reddedildi; iki istemcinin ortaklığına sıra gelmedi.

| TV istemcisinin istediği izin | Google'ın cevabı |
|---|---|
| `email`, `openid email profile`, `youtube.readonly` | kabul |
| `drive.file` (yalnız uygulamanın kendi dosyaları, Drive'da görünür) | **kabul** |
| `drive.appdata`, `drive.appfolder` | ret |
| `drive.readonly` | ret |

Google'ın belgesi `drive.appdata`'yı kodla girişte izinli sayıyor; sunucusu saymıyor. `drive.file` giriş ekranında tanımlı olmadığı hâlde kabul edildi, yani neden büyük olasılıkla eksik ayar değil.

**2. Uygulamanın görünür dosyası (`drive.file`): ortak** (2027-01-01). Masaüstü istemcisinin yazdığı dosyayı TV istemcisi aynı hesapla listeledi ve içeriğini (`merhaba`) okudu. İkisi de yenileme anahtarı aldı, deneme dosyası silindi. Ters yön (TV yazar, masaüstü okur), başka istemcinin dosyasını değiştirme ve web istemcisi denenmedi.

## Belgeden öğrenilenler (2027-01-01)
- `drive.appdata` ve `drive.file` kodla girişte (TV) izinli ve hassas olmayan kapsam yazıyor; ilki gerçekte reddediliyor (yukarıda).
- "Testing" durumunda oturum 7 günde biter, en çok 100 deneme kullanıcısı olur; yayından önce "In production" yapılır.
- Android'de uygulamaya özel adres artık desteklenmiyor, `127.0.0.1`'e dönüş de önerilmiyor ([belge](https://developers.google.com/identity/protocols/oauth2/native-app)). Play hizmetleri eklenmeyeceği için **telefon da TV gibi kodla girer**: uygulama kodu kopyalar ve Google'ın sayfasını açar.
