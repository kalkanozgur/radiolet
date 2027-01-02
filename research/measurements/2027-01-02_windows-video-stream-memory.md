# Windows: görüntülü yayından sonra bellek inmiyor (2027-01-02)
- **Soru:** 8 saatlik testte özel bellek 11,5 MB'tan 59,8'e çıktı, sonra 38–41 MB'ta kaldı (sınır 30). Neden?
- **Düzenek:** Sürüm derlemesinin ayrı veri klasörlü kopyaları yan yana, ses %0, pencere ve bildirim kapalı. MP3 (ROCK FM) → ara istasyon → MP3; 5 sn'de bir okuma, her adım 8–35 sn. Geliştirme bilgisayarı, Windows 11. Değerler aynı adlı `.csv`'de.
- **Sonuç:** Sebep görüntü taşıyan HLS yayını (CGTN English). Adresi Windows kendisi açınca görüntüyü de çözüyor (+40 MB) ve oynatıcı, MP3'e dönüldükten sonra da yaklaşık 20 MB'ını tutuyor. Yalnız ses taşıyan HLS'te (Radyo Eksen) böyle bir artış yok.
- **İşe yaramayanlar:** görüntü izini seçmemek (`E_INVALIDARG`), kare sunucusu, kaynağı `Close` etmek.
- **Karar:** Windows'un açtığı bir adresten çıkılınca oynatıcı kapatılıp yenisi açılır (`main.rs`). Sonra 16–18 MB; iki gidiş gelişte birikmedi.
- **Sınırlar:** Görüntülü yayın **çalarken** hâlâ 50–55 MB, 30 MB sınırının üstünde. 8 saatlik testteki saatte ~1 MB artış, kapak başına bilinen artışla (`2026-12-28_windows-cover-memory.md`) uyumlu; ayrıca kanıtlanmadı. `e2e.ps1` düzeltilmiş derlemeyle 97/97, ama içinde görüntülü yayından dönüş yok: yenilenen oynatıcıyla medya tuşu ayrıca denenmedi.
