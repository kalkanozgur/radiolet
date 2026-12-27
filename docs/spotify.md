# Favorilerden Spotify listesi

## Yerel kurulum

1. [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) içinde Radiolet için bir Web API uygulaması seç veya oluştur. [Erişim koşullarını](https://developer.spotify.com/business/documentation/web-api/concepts/access-tiers) kontrol et.
2. Redirect URI alanına web uygulamasındaki adresi birebir kaydet. Yerel örnek `http://127.0.0.1:18741/spotify-callback.html`. [Spotify dönüş kuralları](https://developer.spotify.com/personal/documentation/web-api/concepts/redirect_uri) gereği localhost kullanma. Yayında HTTPS gerekir. Sunucu erişim günlüklerinde sorgu parametrelerini kaydetme.
3. Aynı kökenden Radiolet’i aç. Geçmiş → Favoriler → Spotify yolundan yalnızca Client ID gir. Başarılı bağlantıdan sonra tarayıcıda saklanır. Client Secret kullanılmaz.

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
