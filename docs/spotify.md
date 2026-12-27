# Favorilerden Spotify listesi

## Yerel kurulum

1. [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) içinde Radiolet için bir Web API uygulaması seç veya oluştur. [Erişim koşullarını](https://developer.spotify.com/business/documentation/web-api/concepts/access-tiers) kontrol et.
2. Redirect URI alanına web uygulamasındaki adresi birebir kaydet. Yerel örnek `http://127.0.0.1:18741/spotify-callback.html`. [Spotify dönüş kuralları](https://developer.spotify.com/personal/documentation/web-api/concepts/redirect_uri) gereği localhost kullanma. Yayında HTTPS gerekir. Sunucu erişim günlüklerinde sorgu parametrelerini kaydetme.
3. Aynı kökenden Radiolet’i aç. Geçmiş → Favoriler → Spotify yolundan yalnızca Client ID gir. Başarılı bağlantıdan sonra tarayıcıda saklanır. Client Secret kullanılmaz.

## Android telefon ve Windows

Geçmiş → Favoriler → Spotify, `https://kalkanozgur.github.io/radiolet/?web=1#favorites=…` adresini tarayıcıda açar; bağlanma, eşleştirme ve onay yukarıdaki web sayfasındadır. Bunun için Redirect URI olarak `https://kalkanozgur.github.io/radiolet/spotify-callback.html` da kayıtlı olmalı.

- Favori adları adresin # bölümündedir, sunucuya gitmez. Web uygulaması onları okuyunca adresten siler, kendi favorilerine eklemez. Tarayıcı geçmişinde kalabilirler.
- Satır başına bir şarkı, en yeni başta (`sharedFavorites`). Windows bağlantıyı 29.000 karakterde keser, yaklaşık 500 şarkı.

## Veri ve onay

- Bağlan ve eşleştir ayrı pencerede [PKCE](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow) ile yalnızca playlist-modify-private ister. Erişim belirteci bellektedir. Pencereyi kapatınca sonraki aktarımda tekrar bağlan.
- Aramaya sadece benzersiz favori şarkı metinleri gider. İlk beş sonuçta sanatçı ve başlıkla tam eşleşen tek kayıt varsa seçilir. Diğerlerinde seçenekleri kontrol et. Atla seçimi listeye girmez.
- Özel liste oluştur [yeni liste](https://developer.spotify.com/personal/documentation/web-api/reference/create-playlist) açar. Aynı URI bir defa, en yeni favoriden başlayarak [en fazla 100 parçalık gruplarla](https://developer.spotify.com/personal/documentation/web-api/reference/add-items-to-playlist) eklenir. Spotify liste açmayı reddederse aynı pencereden yeniden denenir. Kesintide yazma otomatik tekrarlanmaz. Spotify’da oluşan listeyi kontrol et.

## Canlı kontrol

| # | Ne yap | Beklenen |
|---|---|---|
| 1 | Birkaç şarkıyı favorile ve bağlan | Önizleme açılır, henüz liste oluşmaz |
| 2 | Birini atla, kalanları doğrula ve oluştur | Bağlantı özel listeyi açar, yalnız seçilenler gelir |
| 3 | Tekrar açıp eşleştirme sırasında kapat | Yeni liste oluşmaz, yerel favoriler korunur |
