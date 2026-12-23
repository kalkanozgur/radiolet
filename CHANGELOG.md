# Changelog
Format: Keep a Changelog. Sürümleme: docs/rules/common.md > Git ve sürüm.

## [Unreleased]
### Eklendi
- Proje iskeleti
- MIT lisansı
- CI: GitHub Actions ile biçim, clippy, test ve derleme
- Windows tepsi uygulaması: çal/durdur, istasyon listesi, ses, son istasyonu hatırlama, yeniden bağlanma
- radio-browser.info araması ve listeye ekleme
- Çalan şarkı adı
- Tepsi paneli: istasyon listesi, çalan şarkı, ses çubuğu; Windows teması ve vurgu rengi
- Bağlanırken simge yeşil-turuncu yanıp söner
- Ayarlar sayfası: Windows ile başlat, açılınca çal, simge tıklamaları, tampon, hakkında
- Şarkı değişince kısa bildirim; çalan şarkıyı seçilen müzik servisinde arama
- Her istasyonun kendi ses düzeyi

### Düzeltildi
- İstasyon değişince ses çubuğunda eski yuvarlağın izi kalıyordu
- Fare tekerleğiyle ayarlanan ses kaydedilmiyor, istasyon eski sesine dönüyordu
- Çalmanın ilk yarım dakikasındaki kesintiler: yayın uygulamanın kendi tamponundan çalınır
- Oynatıcı meşgulken gelen bir tıklama uygulamayı kapatabiliyordu
- Ses çubuğu Windows'unki gibi: tıklanan yere gider, tekerlek panelin her yerinde çalışır (liste hariç)
- Fare tekerleği ve yukarı/aşağı tuşları ses çubuğunda ters çalışıyordu

### Değişti
- Şarkı arama: Spotify, Apple Music veya Qobuz seçiliyken şarkı katalogda yoksa kendiliğinden YouTube'da arar
- Şarkı arama: aynı şarkıda büyütece tekrar basınca sıradaki serviste arar; "(Official Video)" gibi ekler aramaya gitmez
- Şarkı adı sesle aynı bağlantıdan gelir; ikinci bağlantı yalnız HLS gibi yayınlarda açılır
- Liste düzenleme Not Defteri yerine panelde: ekle, ad/adres değiştir, sırala, sil
- İstasyon arama tepsi paneliyle aynı yerde ve aynı görünümde açılır
- Sol tık paneli açar, sağ tık son istasyonu çalar veya durdurur
