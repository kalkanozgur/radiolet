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
`node try.mjs desktop.local.json tv.local.json`: önce tarayıcıda masaüstü girişi, sonra ekrandaki kodla TV girişi, ikisi de aynı hesapla. Anahtarlar yalnız bellekte durur, deneme dosyası sonda silinir.

## Sonuç
{{koşulmadı}}

## Belgeden öğrenilenler (2027-01-01)
- `drive.appdata` kodla girişte (TV) izinli ve hassas olmayan kapsam.
- "Testing" durumunda oturum 7 günde biter, en çok 100 deneme kullanıcısı olur; yayından önce "In production" yapılır.
- Android'de uygulamaya özel adres artık desteklenmiyor, `127.0.0.1`'e dönüş de önerilmiyor ([belge](https://developers.google.com/identity/protocols/oauth2/native-app)). Play hizmetleri eklenmeyeceği için **telefon da TV gibi kodla girer**: uygulama kodu kopyalar ve Google'ın sayfasını açar.
