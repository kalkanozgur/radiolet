# Android'de tampon

**Soru:** telefon ve TV'de tampon var mı, ayar işe yarıyor mu?

**Düzenek:** sessiz Android 9 TV emülatörü (`rl-tv`), geçici günlük satırı olan deneme derlemesi, her ayar için bir koşu. Günlük, çalmaya başlama kararındaki hazır ses süresini yazdı. Radyo Eksen'de ilk sesten sonraki bekleme güvenilir okunamadı, boş bırakıldı.

**Önce:** tampon vardı ama ayarı yoktu. Media3 1 sn ses birikince başlıyor, kesintiden sonra 2 sn bekliyordu; en çok 50 sn biriktirir. Canlı yayın kesildikten sonra yetişmediği için birikim açılıştakinden fazla olmaz.

**Sonuç:** başlarken hazır olan ses (sn)

| Ayar | ROCK FM | Radyo Eksen (HLS) | Radio Paradise |
|---|---|---|---|
| 1 sn (eski) | 4,7 | 2,3 | ölçülmedi |
| 3 sn (yeni varsayılan) | 4,8 | 4,8 | 8,4 |
| 8 sn | 8,0 (3,7 sn geç başlar) | 9,0 | ölçülmedi |

**Karar:** Windows'taki seçenekler ve varsayılan 3 sn. Hızlı bağlantıda ROCK FM'de fark yok: sunucu zaten bağlanınca birkaç saniyelik sesi bir kerede gönderiyor. 3 sn'nin kazancı HLS yayınlarda ve yavaş bağlantıda; takılan yayın için 5 veya 8 sn seçilir.

**Ölçülmedi:** gerçek TV ve telefon, zayıf Wi-Fi, kesinti anı.
