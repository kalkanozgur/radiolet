# Telefon, Windows ve web için düzeltme planı

**Durum:** taslak, 2026-12-27. Kullanıcının vereceği md ile eleştirilecek; ondan önce kod yazılmaz.
**Kapsam dışı:** TV 0.3.1 (`HANDOFF.md` > Sıradaki adımlar), iOS. Her adım ayrı PR; adım bitmeden sıradaki başlamaz.

| # | Adım | Platform | Kullanıcıdan gereken |
|---|---|---|---|
| 1 | ✓ Özel yayın adresi dışarı gitmesin | hepsi, TV dahil | yok |
| 2 | Windows testini sağlamlaştır, tamamını koştur, uzun çalmayı ölç | Windows | "hazırım", ölçüm için izin |
| 3 | Telefonda denenmeyenleri emülatör testine al | Android | sonunda bir kez Bluetooth kulaklık |
| 4 | Web'i gerçek telefonda dene | web | Android telefon bağlantısı; iPhone'u olan biri |
| 5 | Spotify aktarımı: kalsın mı | web, Android, Windows | karar |
| 6 | ✓ "Sevdiğin tarzlar" ve "Beğenmedim" | Android telefon, web, Windows | yok |
| 7 | İlk ayrı sürümler | Windows, telefon | güncelleme yolu kararı, yayın onayı |

## 1. Özel yayın adresi
- **Sorun:** Tür ve logo aranırken istasyonun tam adresi radio-browser.info'ya gider (`net.rs` `info_of` ve `logo_of`, `Net.kt` `describeStation` ve `logoAddress`, `net.js` `describe` ve `logo`). Logo araması yüzünden yalnız türü bilinmeyen istasyonları değil, logosu saklı olmayan her istasyonu ilgilendirir.
- **Çözüm:** Adreste kullanıcı adı/parola (`@`) veya `?` varsa ya da adres yerel ağdaysa adresle sorulmaz, yalnız adla sorulur. Platform başına tek küçük işlev, üçünde aynı test tablosu.
- **Elenen:** Hep adla sormak. Varsayılan 9 istasyonda denendi (2026-12-27): adresle 7'si, tam adla 5'i bulundu; Rock Antenne Classic ve SomaFM Underground 80s logosuz ve türsüz kalırdı.
- **Kalan sınır:** Anahtar yolun içindeyse (`/canli/ANAHTAR`) tanınmaz. İstasyonun adı yine gider.
- **Yapıldı** (2026-12-27): `may_ask` / `mayAsk`, üç platformda aynı test tablosu.
- **Bitti sayılır:** Üç platformun testi geçer; `?` içeren adres hiçbir istekte görünmez. TV yayınından önce birleşirse 0.3.1'e girer.

## 2. Windows
1. `e2e.ps1` "back returns from search to the panel" 600 ms sabit bekliyor; pencere durumunu 3 sn'ye kadar yoklasın, kalırsa öndeki pencerenin adını yazsın. Sebep kanıtlanmadı: yine kalırsa uygulamada aranır.
   - Yapıldı: 50 ms'de bir bakar, öndeki programın adını yazar.
2. Tam e2e, arka arkaya 2 temiz koşu. ✓ 2026-12-28'de 0.3.1 ile iki kez 87/87.
3. `soak.ps1` ile 8 saat çalma (önceki kayıtta yalnız 1 sa 46 dk ses vardı). Eski `soak.local.csv` silinmez, kenara alınır.
- **Bitti sayılır:** 2/2 temiz koşu; 8 saatte çökme yok, özel bellek ≤ 30 MB ve sürekli artmıyor.

## 3. Android telefon
1. `phone.sh`'a: uyku zamanlayıcısı, büyük yazı (`font_scale`), simge düğmelerinde ekran okuyucu metni, gelen arama (`adb emu gsm call`), kulaklık tuşu ve kulaklığın çıkması. Yapıldı (2026-12-27).
2. Gerçek telefonda: çok tarz seçilince ayar satırı, paylaşım bağlantısının uygulamada açılması.
3. Kullanıcı: Bluetooth kulaklıkta tuşlar ve bağlantı kopunca susma.
- **Bitti sayılır:** CI'daki tur yeni adımlarla geçer, gerçek telefonda çökme yok.

## 4. Web
1. Android Chrome'da (adb ile): ekran kapalı 10 dk çalma, medya kartı, kulaklık tuşu, ana ekrana kurulum.
2. iPhone'da 5 dakikalık liste: çalma, kilit ekranı, istasyon değiştirme, ana ekrana eklenmiş hâli.
3. Çıkan hatalar ayrı PR. iPhone'da arka plan çalışmıyorsa davet mesajına yazılır.
- **Bitti sayılır:** İki telefonun sonucu `research/experiments/2026-12-26_web-background.md`'ye eklenmiş.

## 5. Spotify aktarımı
- Spotify'ın geliştirici kuralları yeniden okunur, üç seçenek sunulur: olduğu gibi kalsın (herkes kendi Client ID'siyle), gizlensin, kalksın. Kalırsa gerçek hesapla deneme ayrı onay ister.
- Spotify/YouTube girişiyle öneri elendi: Spotify politikası profil çıkarmayı yasaklıyor, kişisel uygulama en çok 5 kişi (2026-12-27'de bakıldı).

## 6. "Sevdiğin tarzlar"
- Kullanıcı kararı (2026-12-27): sanatçı yerine tarz seçilir, önce telefonda. Android: 24 tarz, her seçilen tarzdan bir istasyon, Önerilen sekmesinden seçim, dinleme kaydı gerekmez (`docs/discovery.md`).
- **Yapıldı** (2026-12-27): aynı liste, aynı kurallar web'de ve Windows'ta; yanında "Beğendim, ekle" / "Beğenmedim, geç". Kapaklı paylaşım (ADR-0010) da ikisinde.

## 7. Sürümler
- Telefon: `phone-v0.3.1` yayında (2026-12-27, ADR-0009).
- Web: 0.3.1, kendi numarası ve `web/CHANGELOG.md`; ayrıca yayımlanmaz, `main`e giren kendiliğinden çıkar.
- Windows: 0.3.1 hazır, `v0.3.1` etiketini bekliyor. Etiketi `v*` ve "latest" kalır, yanına telefonun APK'sı konur (ADR-0013, öneri). Etiketten önce kalan: 8 saatlik ölçüm (§2.3).
