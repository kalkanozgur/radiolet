# ADR-0014 — İstasyon grupları `stations.txt` içinde, şarkı listeleri ayrı dosyada

- **Durum** Kabul (0.3.2 yol haritası, kullanıcı, 2027-01-01). Kod Aşama 4'te.
- **Karar** Grup, `stations.txt`'te `# @group: Ad` yorum satırıdır. Şarkı listeleri `lists.txt`'tedir; `favorites.txt` değişmez. Kurallar: [veri biçimi](../data-format.md) §1 ve §2.
- **Neden** Dosya elle düzenlenmeye devam eder. Eski sürüm grup satırını yorum sayar: bir istasyon bile kaybolmaz, yalnız tek liste görünür.
- **Koşulu** Hiçbir platform yorumları silmemeli. Android siliyordu, düzeltildi (`Stations.merged`). iOS hâlâ siler; 0.3.2'de yok, gruplardan önce orada da düzeltilmeli.
- **Elenen** JSON (elle düzenlemeyi ve eski sürümü bozar); `favorites.txt`'e beşinci sütun (eski sürüm onu tür bilgisine katar).
